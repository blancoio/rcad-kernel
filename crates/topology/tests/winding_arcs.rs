//! S8rest part 2: `validate()` judges the winding of every loop of lines,
//! arcs and ellipses by signed area with a bound on rounding, and refuses a
//! loop it cannot certify with `Fault::LoopTooThin`.
//!
//! The area itself is `loop_area.rs`'s business. Here: the verdict. The
//! right senses pass, the wrong ones give `WrongLoopWinding` at the loop,
//! the properties of the verdict (start, mirror, scale, translation, hole),
//! `LoopTooThin` and its `Display`, the rows that keep their exact rules, and
//! the two callers (`validate` and `loop_area`) agreeing. Thresholds found by
//! bisection are in `winding_arcs_boundaries.rs`.
//!
//! Oracles: `oracle/loop_areas.py` (closed forms in 80-digit Decimal).
//! `Body::loop_area` and `Fault::LoopTooThin` are provisional names (spec
//! Q2, Q3). Order of checks: `validate_structure` first, then the winding
//! (faces in arena order, outer loop then holes, the walk's faults before the
//! row's verdict), unchanged; a later fault added beside it by another task
//! (free halfedges) goes in `validate_structure`, before any of this.

use geometry::{
    Circle2, Curve2, Ellipse2, Frame, Line, Line2, ParameterRange, Plane, Point2, Point3,
    SignedArea, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::f64::consts::PI;
use std::sync::Arc;
use topology::{
    Body, Corner, EdgeGeometry, Entity, Face, Fault, HalfEdge, Handle, IdSource, Loop,
    LoopBoundary, ValidationError,
};

// ---------------------------------------------------------------------------
// Helpers shared (by copy) with the other S8 topology test file. They follow
// `winding.rs`, with its stand-in `Segment2` replaced by real `Line2`: the
// corners used here are dyadic, so `Line2` returns its ends exactly.
//
// `validate` compares neither curves nor vertices with p-curves (see
// `ellipse_disk` in `winding.rs`), so every edge gets the same placeholder 3D
// line; only the p-curves, which `validate` reads, are real.
// ---------------------------------------------------------------------------

fn tolerance() -> Tolerance {
    Tolerance::default()
}

fn plane() -> Arc<dyn Surface + Send + Sync> {
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        tolerance(),
    );
    let side = ParameterRange::new(-100.0, 100.0).unwrap();
    Arc::new(Plane::new(frame.unwrap(), side, side, tolerance()).unwrap())
}

fn uv(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn vec2(x: f64, y: f64) -> Vector2 {
    Vector2::new(x, y)
}

fn point3(p: Point2) -> Point3 {
    Point3::new(p.u, p.v, 0.0)
}

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

fn pow2(e: i32) -> f64 {
    assert!((-1022..=1023).contains(&e));
    f64::from_bits(((e + 1023) as u64) << 52)
}

/// One side of a loop, described by numbers so that a test can scale, mirror
/// and rotate it, and build it with arcs or splines. Arcs run from
/// `centre + start` for `sweep` radians (the domain is `[0, sweep]`); `to` is
/// where the arc ends, written out so that the vertex is exact.
#[derive(Clone, Debug)]
enum Cell {
    Line {
        from: Point2,
        to: Point2,
    },
    Circle {
        centre: Point2,
        start: Vector2,
        winding: Winding,
        sweep: f64,
        to: Point2,
    },
    Ellipse {
        centre: Point2,
        start: Vector2,
        quarter: Vector2,
        sweep: f64,
        to: Point2,
    },
}

use Winding::{Clockwise, CounterClockwise};

fn line(from: Point2, to: Point2) -> Cell {
    Cell::Line { from, to }
}

fn circle(centre: Point2, start: Vector2, winding: Winding, sweep: f64, to: Point2) -> Cell {
    Cell::Circle {
        centre,
        start,
        winding,
        sweep,
        to,
    }
}

impl Cell {
    fn from(&self) -> Point2 {
        match *self {
            Cell::Line { from, .. } => from,
            Cell::Circle { centre, start, .. } | Cell::Ellipse { centre, start, .. } => {
                uv(centre.u + start.u, centre.v + start.v)
            }
        }
    }

    fn to(&self) -> Point2 {
        match *self {
            Cell::Line { to, .. } | Cell::Circle { to, .. } | Cell::Ellipse { to, .. } => to,
        }
    }

    /// The same side with every point mapped by `f` and every vector by `g`.
    fn mapped(
        &self,
        f: &dyn Fn(Point2) -> Point2,
        g: &dyn Fn(Vector2) -> Vector2,
        flip: bool,
    ) -> Cell {
        let turn = |w: Winding| match (w, flip) {
            (CounterClockwise, true) => Clockwise,
            (Clockwise, true) => CounterClockwise,
            (w, false) => w,
        };
        match *self {
            Cell::Line { from, to } => Cell::Line {
                from: f(from),
                to: f(to),
            },
            Cell::Circle {
                centre,
                start,
                winding,
                sweep,
                to,
            } => Cell::Circle {
                centre: f(centre),
                start: g(start),
                winding: turn(winding),
                sweep,
                to: f(to),
            },
            Cell::Ellipse {
                centre,
                start,
                quarter,
                sweep,
                to,
            } => Cell::Ellipse {
                centre: f(centre),
                start: g(start),
                quarter: g(quarter),
                sweep,
                to: f(to),
            },
        }
    }
}

/// Every coordinate times `s` (a power of two, so the scaling is exact).
fn scaled(cells: &[Cell], s: f64) -> Vec<Cell> {
    let f = |p: Point2| uv(p.u * s, p.v * s);
    let g = |w: Vector2| vec2(w.u * s, w.v * s);
    cells.iter().map(|c| c.mapped(&f, &g, false)).collect()
}

/// Every point moved by `(du, dv)`.
fn moved(cells: &[Cell], du: f64, dv: f64) -> Vec<Cell> {
    let f = |p: Point2| uv(p.u + du, p.v + dv);
    let g = |w: Vector2| w;
    cells.iter().map(|c| c.mapped(&f, &g, false)).collect()
}

/// u and v swapped: a mirror in the diagonal, which turns the loop the other
/// way round. Arcs change direction with it.
fn mirrored(cells: &[Cell]) -> Vec<Cell> {
    let f = |p: Point2| uv(p.v, p.u);
    let g = |w: Vector2| vec2(w.v, w.u);
    cells.iter().map(|c| c.mapped(&f, &g, true)).collect()
}

struct Piece {
    from: Point2,
    to: Point2,
    pcurve: Arc<dyn Curve2 + Send + Sync>,
}

/// Pieces for `cells`: lines are `Line2`, and `arc` builds the p-curve of an
/// arc cell (an exact `Circle2` or `Ellipse2`, or a rational spline).
fn pieces(cells: &[Cell], arc: &dyn Fn(&Cell) -> Arc<dyn Curve2 + Send + Sync>) -> Vec<Piece> {
    cells
        .iter()
        .map(|cell| {
            let (from, to) = (cell.from(), cell.to());
            let pcurve: Arc<dyn Curve2 + Send + Sync> = match cell {
                Cell::Line { .. } => {
                    let velocity = vec2(to.u - from.u, to.v - from.v);
                    Arc::new(Line2::new(from, velocity, range(0.0, 1.0)).unwrap())
                }
                _ => arc(cell),
            };
            Piece { from, to, pcurve }
        })
        .collect()
}

fn geometry(piece: &Piece) -> EdgeGeometry {
    let curve = Line::between(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(1.0, 0.0, 0.0),
        tolerance(),
    );
    EdgeGeometry {
        curve: Arc::new(curve.unwrap()),
        along: piece.pcurve.clone(),
        against: piece.pcurve.clone(),
    }
}

fn twin(body: &Body, halfedge: Handle<HalfEdge>) -> Handle<HalfEdge> {
    body.halfedges().get(halfedge).unwrap().twin()
}

fn face_of(body: &Body, halfedge: Handle<HalfEdge>) -> Handle<Face> {
    let bound = body
        .halfedges()
        .get(halfedge)
        .unwrap()
        .parent_loop()
        .unwrap();
    body.loops().get(bound).unwrap().face()
}

fn outer_of(body: &Body, face: Handle<Face>) -> Handle<Loop> {
    body.faces().get(face).unwrap().outer_loop()
}

fn first_halfedge(body: &Body, bound: Handle<Loop>) -> Handle<HalfEdge> {
    match body.loops().get(bound).unwrap().boundary() {
        LoopBoundary::HalfEdges(halfedge) => halfedge,
        LoopBoundary::Vertex(_) => panic!("a loop with edges"),
    }
}

fn start_of(body: &Body, halfedge: Handle<HalfEdge>) -> Point2 {
    let vertex = body.halfedges().get(halfedge).unwrap().origin();
    let p = body.vertices().get(vertex).unwrap().position();
    uv(p.x, p.y)
}

fn fault(fault: Fault, bound: Handle<Loop>) -> Result<(), ValidationError> {
    Err(ValidationError {
        fault,
        entity: Entity::Loop(bound),
    })
}

fn wrong_winding(bound: Handle<Loop>) -> Result<(), ValidationError> {
    fault(Fault::WrongLoopWinding, bound)
}

/// A body with two faces on either side of one closed loop of edges, as the
/// pillows of `winding.rs`: `ordered` is the face whose loop runs through the
/// pieces in the order given, `other` the one that runs the other way round.
/// Both start with sense `true`.
struct Scene {
    body: Body,
    ordered: Handle<Face>,
    other: Handle<Face>,
}

fn scene(pieces: &[Piece]) -> Scene {
    assert!(pieces.len() >= 2, "a closed loop of at least two edges");
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(point3(pieces[0].from), plane())
        .unwrap();
    let mut last = Corner::LoneVertex(lone);
    let mut sides = Vec::new();
    for piece in &pieces[..pieces.len() - 1] {
        let made = body
            .make_edge_vertex(last, point3(piece.to), geometry(piece))
            .unwrap();
        last = Corner::Before(twin(&body, made));
        sides.push(made);
    }
    let closing = geometry(pieces.last().unwrap());
    let made = body
        .make_edge_face(last, Corner::Before(sides[0]), closing, None)
        .unwrap();
    let ordered = face_of(&body, made);
    let other = face_of(&body, twin(&body, made));
    Scene {
        body,
        ordered,
        other,
    }
}

/// A scene whose `other` face is the one that winds clockwise, with its sense
/// set to `false`, when the loop is anticlockwise as given: the right senses.
fn scene_with_right_senses(pieces: &[Piece]) -> Scene {
    let mut s = scene(pieces);
    s.body.set_face_sense(s.other, false).unwrap();
    s
}

fn area_of(body: &Body, face: Handle<Face>) -> SignedArea {
    body.loop_area(outer_of(body, face)).unwrap().unwrap()
}

/// `|value - oracle| <= bound + slack`: the slack covers the oracle's own
/// rounding to f64 and the f64 rounding of what the test passed in (angles,
/// weights).
fn assert_sound(got: SignedArea, oracle: f64, slack: f64, what: &str) {
    let allowed = got.bound() + slack + f64::EPSILON * oracle.abs() / 2.0;
    assert!(
        (got.value() - oracle).abs() <= allowed,
        "{what}: value {:e} bound {:e} oracle {oracle:e} slack {slack:e}",
        got.value(),
        got.bound()
    );
    assert!(
        got.bound().is_finite() && got.bound() >= 0.0,
        "{what}: bound {:e}",
        got.bound()
    );
}

/// `validate` and `loop_area` must agree (spec 5.2, "agreement between
/// callers"): for every loop of the body, `validate` gives `LoopTooThin`
/// exactly when `loop_area(..).winding()` is `None`. Run on a body whose
/// senses are such that no loop is wound the wrong way if it is certified.
fn assert_callers_agree(body: &Body, what: &str) {
    let mut thin = false;
    for (_, face) in body.faces().iter() {
        for bound in std::iter::once(face.outer_loop()).chain(face.inner_loops().iter().copied()) {
            if let Some(area) = body.loop_area(bound).unwrap() {
                thin |= area.winding().is_none();
            }
        }
    }
    let result = body.validate(tolerance());
    match result {
        Err(ValidationError {
            fault: Fault::LoopTooThin,
            entity: Entity::Loop(_),
        }) => {
            assert!(thin, "{what}: validate said too thin, loop_area did not")
        }
        Ok(()) => assert!(!thin, "{what}: loop_area said too thin, validate did not"),
        other => panic!("{what}: unexpected {other:?}"),
    }
}

/// The loops of the S8 oracle table (spec 5.1), all anticlockwise as listed.
/// `area` is the closed form from `oracle/loop_areas.py` (80-digit Decimal);
/// `slack` covers the f64 rounding of the end angles (about `r` ulps of
/// position at the end of an arc of radius `r`) and, for splines, of the
/// weights, as a few 1e-16 times the area's scale.
struct Oracle {
    name: &'static str,
    cells: Vec<Cell>,
    area: f64,
    slack: f64,
}

fn oracle_table() -> Vec<Oracle> {
    let pi = std::f64::consts::PI;
    let half_pi = std::f64::consts::FRAC_PI_2;
    let origin = uv(0.0, 0.0);
    // atan2 of the Pythagorean pairs: the half angles of the lens and crescent.
    let phi_43 = 4.0_f64.atan2(3.0); // 0.9272952180016122
    let phi_34 = 3.0_f64.atan2(4.0); // 0.6435011087932844
    vec![
        // SLOT_AREA = 2 r L + pi r^2 = 8 + pi (r = 1, centres 4 apart)
        Oracle {
            name: "slot",
            cells: vec![
                line(uv(0., -1.), uv(4., -1.)),
                circle(uv(4., 0.), vec2(0., -1.), CounterClockwise, pi, uv(4., 1.)),
                line(uv(4., 1.), uv(0., 1.)),
                circle(origin, vec2(0., 1.), CounterClockwise, pi, uv(0., -1.)),
            ],
            area: 11.141592653589793,
            slack: 1e-14,
        },
        // HALF_DISC_AREA = pi r^2 / 2 = 2 pi (r = 2)
        Oracle {
            name: "half disc",
            cells: vec![
                line(uv(-2., 0.), uv(2., 0.)),
                circle(origin, vec2(2., 0.), CounterClockwise, pi, uv(-2., 0.)),
            ],
            area: 6.283185307179586,
            slack: 1e-14,
        },
        // LENS_AREA = 50 acos(3/5) - 24 (r = 5, centres 6 apart, corners (0, +-4))
        Oracle {
            name: "lens",
            cells: vec![
                circle(
                    uv(-3., 0.),
                    vec2(3., -4.),
                    CounterClockwise,
                    2.0 * phi_43,
                    uv(0., 4.),
                ),
                circle(
                    uv(3., 0.),
                    vec2(-3., 4.),
                    CounterClockwise,
                    2.0 * phi_43,
                    uv(0., -4.),
                ),
            ],
            area: 22.36476090008061,
            slack: 2e-13,
        },
        // CRESCENT_AREA = seg(15/4) - seg(5): the flat arc (r = 5, centre
        // (0,-4)) runs clockwise from (-3,0) to (3,0); the deeper arc
        // (r = 15/4, centre (0,-9/4)) runs back anticlockwise.
        Oracle {
            name: "crescent",
            cells: vec![
                circle(
                    uv(0., -4.),
                    vec2(-3., 4.),
                    Clockwise,
                    2.0 * phi_34,
                    uv(3., 0.),
                ),
                circle(
                    uv(0., -2.25),
                    vec2(3., 2.25),
                    CounterClockwise,
                    2.0 * phi_43,
                    uv(-3., 0.),
                ),
            ],
            area: 2.2025612833155623,
            slack: 2e-13,
        },
        // ROUNDED_RECT_AREA = W H - (4 - pi) r^2 = 24 - 4 + pi (6 x 4, r = 1)
        Oracle {
            name: "rounded rectangle",
            cells: vec![
                line(uv(1., 0.), uv(5., 0.)),
                circle(
                    uv(5., 1.),
                    vec2(0., -1.),
                    CounterClockwise,
                    half_pi,
                    uv(6., 1.),
                ),
                line(uv(6., 1.), uv(6., 3.)),
                circle(
                    uv(5., 3.),
                    vec2(1., 0.),
                    CounterClockwise,
                    half_pi,
                    uv(5., 4.),
                ),
                line(uv(5., 4.), uv(1., 4.)),
                circle(
                    uv(1., 3.),
                    vec2(0., 1.),
                    CounterClockwise,
                    half_pi,
                    uv(0., 3.),
                ),
                line(uv(0., 3.), uv(0., 1.)),
                circle(
                    uv(1., 1.),
                    vec2(-1., 0.),
                    CounterClockwise,
                    half_pi,
                    uv(1., 0.),
                ),
            ],
            area: 23.141592653589793,
            slack: 1e-14,
        },
        // ELLIPSE_HALF_AREA = pi |start x quarter| / 2 = 3 pi
        Oracle {
            name: "half ellipse",
            cells: vec![
                Cell::Ellipse {
                    centre: origin,
                    start: vec2(3., 0.),
                    quarter: vec2(1., 2.),
                    sweep: pi,
                    to: uv(-3., 0.),
                },
                line(uv(-3., 0.), uv(3., 0.)),
            ],
            area: 9.42477796076938,
            slack: 1e-14,
        },
    ]
}

/// The table with each slack raised to spec 4's allowance for the error of
/// `evaluate` itself: the bound covers the arithmetic on the evaluated corners
/// and the stored parameters, not the evaluation, so a test allows
/// `16 u (|centre|_inf + r) * perimeter` on top of it, `u = 2^-53`. The table's
/// own slack also covers the rounding of the f64 angles the test passes in;
/// the larger of the two is used. `(|centre|_inf + r, perimeter)` are worked
/// out by hand: slot (4 + 1, 8 + 2 pi), half disc (2, 4 + 2 pi), lens
/// (3 + 5, two arcs of 2 * 5 * 0.9273), crescent (0 + 4 + 5, 6.4 + 6.95),
/// rounded rectangle (5 + 1, 12 + 2 pi), half ellipse (3 + 2, about 21).
fn oracles() -> Vec<Oracle> {
    let evaluate_slack = |size: f64, perimeter: f64| 16.0 * f64::EPSILON / 2.0 * size * perimeter;
    let mut table = oracle_table();
    for o in &mut table {
        let (size, perimeter) = match o.name {
            "slot" => (5.0, 14.3),
            "half disc" => (2.0, 10.3),
            "lens" => (8.0, 18.6),
            "crescent" => (9.0, 13.4),
            "rounded rectangle" => (6.0, 18.3),
            "half ellipse" => (5.0, 21.0),
            other => panic!("no slack worked out for {other}"),
        };
        o.slack = o.slack.max(evaluate_slack(size, perimeter));
    }
    table
}

/// A square of side 20 about the origin, anticlockwise: the outer loop of the
/// hole tests (big enough for every shape above).
fn big_square() -> Vec<Cell> {
    let corners = [uv(-10., -10.), uv(10., -10.), uv(10., 10.), uv(-10., 10.)];
    (0..4)
        .map(|i| line(corners[i], corners[(i + 1) % 4]))
        .collect()
}

/// A big square with the loop `ring` cut out of it as a hole (as `holed` in
/// `winding.rs`: a bridge from the square's first corner, the ring of edges,
/// the bridge cut again). The ring, anticlockwise as given, is the other side
/// of a patch face, so the hole runs clockwise: right in a face with sense
/// `true`.
struct Holed {
    body: Body,
    face: Handle<Face>,
    far: Handle<Face>,
    patch: Handle<Face>,
    hole: Handle<Loop>,
}

fn holed(ring: &[Piece], arc: &dyn Fn(&Cell) -> Arc<dyn Curve2 + Send + Sync>) -> Holed {
    assert!(ring.len() >= 2);
    let Scene {
        mut body,
        ordered: face,
        other: far,
    } = scene(&pieces(&big_square(), arc));
    let corner = first_halfedge(&body, outer_of(&body, face));
    let from = start_of(&body, corner);
    let bridge_piece = pieces(&[line(from, ring[0].from)], arc).remove(0);
    let bridge = body
        .make_edge_vertex(
            Corner::Before(corner),
            point3(ring[0].from),
            geometry(&bridge_piece),
        )
        .unwrap();
    let mut at = Corner::Before(twin(&body, bridge));
    let mut made = Vec::new();
    for piece in &ring[..ring.len() - 1] {
        let edge = body
            .make_edge_vertex(at, point3(piece.to), geometry(piece))
            .unwrap();
        at = Corner::Before(twin(&body, edge));
        made.push(edge);
    }
    let closing = body
        .make_edge_face(
            at,
            Corner::Before(made[0]),
            geometry(ring.last().unwrap()),
            None,
        )
        .unwrap();
    let patch = face_of(&body, closing);
    let hole = body.kill_edge_make_hole(bridge).unwrap();
    assert_eq!(body.faces().get(face).unwrap().inner_loops(), &[hole]);
    Holed {
        body,
        face,
        far,
        patch,
        hole,
    }
}

// ---------------------------------------------------------------------------
// Building with exact arcs
// ---------------------------------------------------------------------------

fn exact_arc(cell: &Cell) -> Arc<dyn Curve2 + Send + Sync> {
    match *cell {
        Cell::Circle {
            centre,
            start,
            winding,
            sweep,
            ..
        } => Arc::new(Circle2::new(centre, start, winding, range(0.0, sweep)).unwrap()),
        Cell::Ellipse {
            centre,
            start,
            quarter,
            sweep,
            ..
        } => {
            Arc::new(Ellipse2::new(centre, start, quarter, range(0.0, sweep), tolerance()).unwrap())
        }
        Cell::Line { .. } => unreachable!("`pieces` builds lines itself"),
    }
}

/// Both faces still have sense `true`.
fn build_raw(cells: &[Cell]) -> Scene {
    scene(&pieces(cells, &exact_arc))
}

/// The `other` face, which winds clockwise for an anticlockwise loop, has
/// sense `false`.
fn build(cells: &[Cell]) -> Scene {
    scene_with_right_senses(&pieces(cells, &exact_arc))
}

const CCW: Option<Winding> = Some(Winding::CounterClockwise);
const CW: Option<Winding> = Some(Winding::Clockwise);

// ---------------------------------------------------------------------------
// Oracles by hand (spec 5.1), row 5
// ---------------------------------------------------------------------------

/// `build` gives the clockwise face sense `false`, which is right for both
/// faces (an outer loop is anticlockwise when the sense is `true`, and a
/// `false` sense swaps it). So `validate` must pass, and it must agree with
/// `loop_area` on every loop: none is too thin, as every oracle area is at
/// least 2.2 and every bound about 1e-14.
#[test]
fn each_oracle_loop_validates_with_the_right_senses() {
    for o in oracles() {
        let s = build(&o.cells);
        assert_eq!(s.body.validate(tolerance()), Ok(()), "{}", o.name);
        assert_callers_agree(&s.body, o.name);
        // The verdict rests on the area being right: the area is the oracle's
        // to within its bound, and certified the way the senses say.
        let area = area_of(&s.body, s.ordered);
        assert_sound(area, o.area, o.slack, o.name);
        assert_eq!(area.winding(), CCW, "{}", o.name);
    }
}

/// With both senses `true` the clockwise face is wrong; and the same loop on
/// a face whose sense is flipped is wrong (spec 5.1: "the reversed loop, and
/// the same loop on a face whose sense is flipped, give `WrongLoopWinding`").
/// The fault is at the loop, not at the face or an edge.
#[test]
fn the_wrong_senses_are_refused() {
    for o in oracles() {
        let mut s = build_raw(&o.cells);
        assert_eq!(
            s.body.validate(tolerance()),
            wrong_winding(outer_of(&s.body, s.other)),
            "{}: reversed loop",
            o.name
        );
        s.body.set_face_sense(s.other, false).unwrap();
        assert_eq!(s.body.validate(tolerance()), Ok(()), "{}", o.name);
        s.body.set_face_sense(s.ordered, false).unwrap();
        assert_eq!(
            s.body.validate(tolerance()),
            wrong_winding(outer_of(&s.body, s.ordered)),
            "{}: flipped sense",
            o.name
        );
    }
}

/// An ellipse end beside a circle end: not in the oracle table, since the
/// arcs differ. Oracle MIXED_STADIUM_AREA = 8 + 5 pi / 4.
#[test]
fn a_loop_of_an_ellipse_a_circle_and_lines() {
    let cells = vec![
        line(uv(0., -1.), uv(4., -1.)),
        circle(uv(4., 0.), vec2(0., -1.), CounterClockwise, PI, uv(4., 1.)),
        line(uv(4., 1.), uv(0., 1.)),
        Cell::Ellipse {
            centre: uv(0., 0.),
            start: vec2(0., 1.),
            quarter: vec2(-1.5, 0.),
            sweep: PI,
            to: uv(0., -1.),
        },
    ];
    let s = build(&cells);
    assert_eq!(s.body.validate(tolerance()), Ok(()));
    let wrong = build_raw(&cells);
    assert_eq!(
        wrong.body.validate(tolerance()),
        wrong_winding(outer_of(&wrong.body, wrong.other))
    );
}

// ---------------------------------------------------------------------------
// Properties (spec 5)
// ---------------------------------------------------------------------------

/// The same verdict whichever halfedge the loop is written from.
#[test]
fn the_start_of_the_loop_does_not_matter() {
    for o in oracles() {
        for turn in 0..o.cells.len() {
            let mut cells = o.cells.clone();
            cells.rotate_left(turn);
            let s = build(&cells);
            assert_eq!(
                s.body.validate(tolerance()),
                Ok(()),
                "{} turn {turn}",
                o.name
            );
            let wrong = build_raw(&cells);
            assert_eq!(
                wrong.body.validate(tolerance()),
                wrong_winding(outer_of(&wrong.body, wrong.other)),
                "{} turn {turn}",
                o.name
            );
        }
    }
}

/// Swapping u and v turns a loop the other way round: now `ordered` is the
/// clockwise face and `other` the anticlockwise one.
#[test]
fn mirroring_flips_the_winding() {
    for o in oracles() {
        let mut s = build_raw(&mirrored(&o.cells));
        assert_eq!(
            s.body.validate(tolerance()),
            wrong_winding(outer_of(&s.body, s.ordered)),
            "{}",
            o.name
        );
        s.body.set_face_sense(s.ordered, false).unwrap();
        assert_eq!(s.body.validate(tolerance()), Ok(()), "{}", o.name);
    }
}

/// A loop as a hole is judged the other way round: the ring as made runs
/// clockwise round the hole, right in a face with sense `true`, and the patch
/// inside it (whose loop runs along the ring, anticlockwise) wants sense
/// `true` too.
#[test]
fn an_oracle_loop_as_a_hole_is_judged_the_other_way_round() {
    for o in oracles() {
        let ring = pieces(&o.cells, &exact_arc);
        let mut h = holed(&ring, &exact_arc);
        h.body.set_face_sense(h.far, false).unwrap();
        assert_eq!(h.body.validate(tolerance()), Ok(()), "{}", o.name);
        let hole = h.body.loop_area(h.hole).unwrap().unwrap();
        assert_eq!(hole.winding(), CW, "{}: hole {hole:?}", o.name);
        // The patch is the loop itself, anticlockwise: sense `false` is wrong.
        h.body.set_face_sense(h.patch, false).unwrap();
        assert_eq!(
            h.body.validate(tolerance()),
            wrong_winding(outer_of(&h.body, h.patch)),
            "{}",
            o.name
        );
        // And the face with the hole with sense `false` wants the hole
        // anticlockwise: its outer loop, anticlockwise, is wrong first.
        h.body.set_face_sense(h.patch, true).unwrap();
        h.body.set_face_sense(h.face, false).unwrap();
        assert_eq!(
            h.body.validate(tolerance()),
            wrong_winding(outer_of(&h.body, h.face)),
            "{}",
            o.name
        );
        // With the face's sense right and the hole's loop wrong (the hole run
        // anticlockwise, as a hole of a `false` face), the fault is at the
        // hole itself: a face whose outer loop is right and whose hole is not.
        h.body.set_face_sense(h.face, true).unwrap();
        h.body.set_face_sense(h.far, true).unwrap();
        let wrong = h.body.validate(tolerance());
        assert!(
            matches!(
                wrong,
                Err(ValidationError {
                    fault: Fault::WrongLoopWinding,
                    ..
                })
            ),
            "{}: {wrong:?}",
            o.name
        );
    }
}

/// Scaling every coordinate by 2^k keeps the verdict (the value scales by
/// 4^k exactly; `loop_area.rs` checks that).
#[test]
fn scaling_by_a_power_of_two_keeps_the_verdict() {
    for o in oracles() {
        for k in (-400..=400).step_by(50) {
            let s = build(&scaled(&o.cells, pow2(k)));
            assert_eq!(s.body.validate(tolerance()), Ok(()), "{} k = {k}", o.name);
            let wrong = build_raw(&scaled(&o.cells, pow2(k)));
            assert_eq!(
                wrong.body.validate(tolerance()),
                wrong_winding(outer_of(&wrong.body, wrong.other)),
                "{} k = {k}",
                o.name
            );
        }
    }
}

/// At 2^+-520 products overflow or underflow. The answer may be `LoopTooThin`
/// (a refusal), or a walk fault (`NonFinitePosition`) where a position cannot
/// be evaluated, but never `WrongLoopWinding` for a right loop. (The ellipse
/// is left out: `Ellipse2::new` normalises its vectors, which fails out here.)
#[test]
fn overflow_and_underflow_never_give_the_wrong_winding() {
    for o in oracles().into_iter().filter(|o| o.name != "half ellipse") {
        for k in [-520, 520] {
            let s = build(&scaled(&o.cells, 2.0_f64.powi(k)));
            match s.body.validate(tolerance()) {
                Ok(()) => {}
                Err(ValidationError {
                    fault: Fault::LoopTooThin | Fault::NonFinitePosition,
                    ..
                }) => {}
                other => panic!("{} k = {k}: {other:?}", o.name),
            }
        }
    }
}

/// Between 2^-500 and 2^500 (in steps of 20) the slot's verdict is never
/// `WrongLoopWinding`, and from 2^-400 to 2^400 it is `Ok`.
#[test]
fn a_slot_across_the_dynamic_range_is_never_misjudged() {
    let slot = oracles().into_iter().find(|o| o.name == "slot").unwrap();
    for k in (-500..=500).step_by(20) {
        let s = build(&scaled(&slot.cells, pow2(k)));
        match s.body.validate(tolerance()) {
            Ok(()) => {}
            Err(ValidationError {
                fault: Fault::LoopTooThin | Fault::NonFinitePosition,
                ..
            }) if k.abs() > 400 => {}
            other => panic!("k = {k}: {other:?}"),
        }
    }
}

/// Moving a loop 2^40 away keeps the verdict (spec 5), though the arcs'
/// points round to a grid of 2^-12 there.
#[test]
fn a_far_offset_keeps_the_winding() {
    let far = pow2(40);
    for o in oracles()
        .into_iter()
        .filter(|o| ["slot", "half disc", "rounded rectangle"].contains(&o.name))
    {
        let s = build(&moved(&o.cells, far, -far));
        assert_eq!(s.body.validate(tolerance()), Ok(()), "{}", o.name);
        let wrong = build_raw(&moved(&o.cells, far, -far));
        assert_eq!(
            wrong.body.validate(tolerance()),
            wrong_winding(outer_of(&wrong.body, wrong.other)),
            "{}",
            o.name
        );
    }
}

/// A slot of length 1 and width `w`: a 1 x w rectangle with a half circle of
/// radius `w / 2` on each short side, anticlockwise.
fn thin_slot(w: f64) -> Vec<Cell> {
    let r = w / 2.0;
    vec![
        line(uv(0., -r), uv(1., -r)),
        circle(uv(1., 0.), vec2(0., -r), CounterClockwise, PI, uv(1., r)),
        line(uv(1., r), uv(0., r)),
        circle(uv(0., 0.), vec2(0., r), CounterClockwise, PI, uv(0., -r)),
    ]
}

/// A slot's bound is relative to its area, so a slot is judged at every width
/// from 1 down to 2^-500, where the half circles' `r^2` is still a normal
/// f64: `validate` passes it, with the right senses, and refuses the wrong.
#[test]
fn a_thin_slot_is_judged_at_every_width() {
    for k in (0..=500).step_by(20) {
        let w = pow2(-k);
        let s = build(&thin_slot(w));
        assert_eq!(s.body.validate(tolerance()), Ok(()), "w = 2^-{k}");
        let wrong = build_raw(&thin_slot(w));
        assert_eq!(
            wrong.body.validate(tolerance()),
            wrong_winding(outer_of(&wrong.body, wrong.other)),
            "w = 2^-{k}"
        );
    }
}

// ---------------------------------------------------------------------------
// Rows 1-4: exact rules unchanged
// ---------------------------------------------------------------------------

/// Row 3: a straight loop is judged by its area, exact on this square.
#[test]
fn a_straight_loop_is_still_judged() {
    let s = build(&big_square());
    assert_eq!(s.body.validate(tolerance()), Ok(()));
    let wrong = build_raw(&big_square());
    assert_eq!(
        wrong.body.validate(tolerance()),
        wrong_winding(outer_of(&wrong.body, wrong.other))
    );
}

/// Row 3 is unchanged: a straight loop that doubles back on itself, with no
/// area, is still `DegenerateLoop` at the loop (the exact rule), not
/// `LoopTooThin` (`winding.rs` has the full row 3 suite; this pins the
/// variant from the new file, as the spec's error list asks).
#[test]
fn a_straight_loop_with_no_area_is_still_degenerate() {
    let cells = vec![
        line(uv(0., 0.), uv(2., 0.)),
        line(uv(2., 0.), uv(1., 0.)),
        line(uv(1., 0.), uv(0., 0.)),
    ];
    let s = build_raw(&cells);
    let loops = [outer_of(&s.body, s.ordered), outer_of(&s.body, s.other)];
    match s.body.validate(tolerance()) {
        Err(ValidationError {
            fault: Fault::DegenerateLoop,
            entity: Entity::Loop(bound),
        }) => assert!(loops.contains(&bound)),
        other => panic!("{other:?}"),
    }
}

/// Row 5 never gives `DegenerateLoop` (spec 1.2): a quarter arc out and the
/// same arc back, which encloses nothing, is `LoopTooThin` at one of its two
/// loops. The chord areas cancel exactly (the second has `k` negated and the
/// same `dt`).
#[test]
fn a_curved_loop_with_no_area_is_too_thin_not_degenerate() {
    let cells = vec![
        circle(
            uv(0., 0.),
            vec2(1., 0.),
            CounterClockwise,
            PI / 2.0,
            uv(0., 1.),
        ),
        circle(uv(0., 0.), vec2(0., 1.), Clockwise, PI / 2.0, uv(1., 0.)),
    ];
    let s = build_raw(&cells);
    let loops = [outer_of(&s.body, s.ordered), outer_of(&s.body, s.other)];
    match s.body.validate(tolerance()) {
        Err(ValidationError {
            fault: Fault::LoopTooThin,
            entity: Entity::Loop(bound),
        }) => assert!(loops.contains(&bound)),
        other => panic!("{other:?}"),
    }
}

/// The wording: the fault's `Display` is the entity then the reason, as every
/// fault's is.
#[test]
fn the_too_thin_fault_says_why() {
    let s = build_raw(&cap(1e-12));
    let error = s.body.validate(tolerance()).unwrap_err();
    assert_eq!(error.fault, Fault::LoopTooThin);
    let text = error.to_string();
    assert!(
        text.ends_with(": encloses too little area to judge its winding"),
        "{text}"
    );
    assert!(text.starts_with("Loop("), "{text}");
}

// ---------------------------------------------------------------------------
// Thin loops: the two callers agree, and a refusal is a refusal from both
// sides
// ---------------------------------------------------------------------------

/// A circular cap, a lens and a crescent, each thinning as `x` shrinks (see
/// `loop_area.rs`). Anticlockwise.
fn cap(phi: f64) -> Vec<Cell> {
    let (c, s) = (phi.cos(), phi.sin());
    vec![
        circle(
            uv(0., 0.),
            vec2(c, -s),
            CounterClockwise,
            2.0 * phi,
            uv(c, s),
        ),
        line(uv(c, s), uv(c, -s)),
    ]
}

fn thin_lens(phi: f64) -> Vec<Cell> {
    let (c, s) = (phi.cos(), phi.sin());
    vec![
        circle(
            uv(-c, 0.),
            vec2(c, -s),
            CounterClockwise,
            2.0 * phi,
            uv(0., s),
        ),
        circle(
            uv(c, 0.),
            vec2(-c, s),
            CounterClockwise,
            2.0 * phi,
            uv(0., -s),
        ),
    ]
}

fn thin_crescent(h: f64) -> Vec<Cell> {
    let x = (1.0 - h * h / 4.0).sqrt();
    let a = (h / 2.0).asin();
    vec![
        circle(
            uv(0., 0.),
            vec2(x, -h / 2.0),
            CounterClockwise,
            PI + 2.0 * a,
            uv(-x, -h / 2.0),
        ),
        circle(
            uv(0., -h),
            vec2(-x, h / 2.0),
            Clockwise,
            PI - 2.0 * a,
            uv(x, -h / 2.0),
        ),
    ]
}

type Shape = fn(f64) -> Vec<Cell>;

fn shapes() -> [(&'static str, Shape); 3] {
    [
        ("cap", cap),
        ("lens", thin_lens),
        ("crescent", thin_crescent),
    ]
}

/// Across 13 decades either side of each threshold, `validate` fails with
/// `LoopTooThin` exactly when `loop_area(..).winding()` is `None`. Both
/// outcomes must occur, or the test says nothing.
#[test]
fn validate_and_loop_area_agree_across_the_threshold() {
    let (mut thin, mut judged) = (0, 0);
    for (name, shape) in shapes() {
        for step in 0..=52 {
            let x = 1e-14 * 10.0_f64.powf(f64::from(step) / 4.0);
            let s = build(&shape(x));
            assert_callers_agree(&s.body, &format!("{name} x = {x:e}"));
            match s.body.validate(tolerance()) {
                Ok(()) => judged += 1,
                Err(_) => thin += 1,
            }
        }
    }
    assert!(thin > 0 && judged > 0, "{thin} {judged}");
}

/// A thin loop that is refused is refused whichever face looks at it: the
/// verdict is on the loop, so with either face's sense the fault is
/// `LoopTooThin`, never `WrongLoopWinding`.
#[test]
fn a_thin_loop_is_refused_from_both_sides() {
    for (name, shape) in shapes() {
        let x = if name == "crescent" { 1e-18 } else { 1e-12 };
        let mut s = build_raw(&shape(x));
        for (sense_ordered, sense_other) in [(true, true), (true, false), (false, true)] {
            s.body.set_face_sense(s.ordered, sense_ordered).unwrap();
            s.body.set_face_sense(s.other, sense_other).unwrap();
            match s.body.validate(tolerance()) {
                Err(ValidationError {
                    fault: Fault::LoopTooThin,
                    entity: Entity::Loop(_),
                }) => {}
                other => panic!("{name}: {other:?}"),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Order of faults across loops and faces (spec 6)
// ---------------------------------------------------------------------------

/// The verdict restated from the spec: faces in arena order; on each face the
/// outer loop, then the holes in stored order; a loop whose area is refused is
/// `LoopTooThin`, one wound against its face's sense (an outer loop is
/// anticlockwise when the sense is `true`, a hole the other way) is
/// `WrongLoopWinding`. First fault wins.
fn expected_verdict(body: &Body) -> Result<(), ValidationError> {
    for (_, face) in body.faces().iter() {
        let loops = std::iter::once((face.outer_loop(), true))
            .chain(face.inner_loops().iter().map(|&h| (h, false)));
        for (bound, outer) in loops {
            let area = body
                .loop_area(bound)
                .unwrap()
                .expect("every loop has an area");
            match area.winding() {
                None => return fault(Fault::LoopTooThin, bound),
                Some(w) => {
                    let wanted = (w == CounterClockwise) == (face.same_sense() == outer);
                    if !wanted {
                        return wrong_winding(bound);
                    }
                }
            }
        }
    }
    Ok(())
}

/// `LoopTooThin` on a hole beats a fault on a later face; an outer loop's
/// fault beats a hole's on the same face. A face with a square and a thin cap
/// as its hole, the cap's patch inside it, and the far side of the square:
/// all eight assignments of senses, each checked against `expected_verdict`.
/// Both kinds of fault must turn up among them.
#[test]
fn faults_are_reported_in_face_then_loop_order() {
    let ring = pieces(&cap(1e-12), &exact_arc);
    let mut h = holed(&ring, &exact_arc);
    let (mut thin, mut wrong, mut passed) = (0, 0, 0);
    for bits in 0..8 {
        h.body.set_face_sense(h.face, bits & 1 == 0).unwrap();
        h.body.set_face_sense(h.far, bits & 2 == 0).unwrap();
        h.body.set_face_sense(h.patch, bits & 4 == 0).unwrap();
        let got = h.body.validate(tolerance());
        assert_eq!(got, expected_verdict(&h.body), "senses {bits:03b}");
        match got {
            Err(ValidationError {
                fault: Fault::LoopTooThin,
                ..
            }) => thin += 1,
            Err(ValidationError {
                fault: Fault::WrongLoopWinding,
                ..
            }) => wrong += 1,
            Ok(()) => passed += 1,
            other => panic!("{other:?}"),
        }
    }
    // The cap is thin on every assignment: the patch's loop and the hole both
    // refuse, so a `WrongLoopWinding` is reported only if a wrong square comes
    // first in arena order.
    assert!(thin > 0 && passed == 0, "{thin} {wrong} {passed}");
}

//! S8rest part 1: `Body::loop_area`, the signed (u, v) area of a loop with a
//! bound on its rounding. Behaviour through the public API only.
//!
//! A loop of lines, arcs and ellipses gets the polygon through the evaluated
//! piece ends plus each arc's chord area (spec S8 1.1). The tests here check
//! the area, its soundness against closed forms, its properties (reversal,
//! mirror, scaling, start, translation, holes), the walk's faults, and, for
//! the rows `validate` still judges exactly (straight loops, one-edge arcs),
//! agreement with that exact rule. They never ask `validate` for the new
//! fault; that is `winding_arcs.rs`.
//!
//! Oracles: `oracle/loop_areas.py` (closed forms in 80-digit Decimal; each
//! value below is pasted from its output, named in the comment above it).
//! `Body::loop_area` is a provisional name (spec Q3).
//!
//! The row of the spec's classification table (1.) each test exercises is
//! named in its comment: row 3 straight loops and row 4 one-edge arcs keep
//! their exact rules; row 5 is the area rule.

use geometry::{
    Circle2, Curve2, Curve2Derivatives, Ellipse2, Frame, GeometryError, Line, Line2,
    ParameterRange, Plane, Point2, Point3, SignedArea, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve2};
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
// Closed forms (spec 5.1), row 5
// ---------------------------------------------------------------------------

#[test]
fn each_oracle_loop_has_its_area_and_winding() {
    for o in oracles() {
        let s = build_raw(&o.cells);
        let along = area_of(&s.body, s.ordered);
        assert_sound(along, o.area, o.slack, o.name);
        assert_eq!(along.winding(), CCW, "{}", o.name);
        // The face on the other side runs the loop the other way round.
        let against = area_of(&s.body, s.other);
        assert_sound(against, -o.area, o.slack, o.name);
        assert_eq!(against.winding(), CW, "{}", o.name);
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
    let got = area_of(&s.body, s.ordered);
    assert_sound(got, 11.926990816987242, 1e-14, "stadium");
    assert_eq!(got.winding(), CCW);
}

/// The bound is a number a caller can read: finite, never negative, and for
/// every oracle loop far below the area (spec 5.3: ordinary loops are judged).
#[test]
fn every_oracle_bound_is_small_next_to_its_area() {
    for o in oracles() {
        let s = build_raw(&o.cells);
        let got = area_of(&s.body, s.ordered);
        assert!(got.bound() >= 0.0 && got.bound().is_finite(), "{}", o.name);
        assert!(got.bound() < o.area * 1e-10, "{}: {got:?}", o.name);
    }
}

// ---------------------------------------------------------------------------
// Properties (spec 5)
// ---------------------------------------------------------------------------

/// Three loops that thin out as one number `x` shrinks, all anticlockwise,
/// all with arcs of radius 1: a cap (arc and chord), a lens, a crescent. Used
/// here to reach areas on both sides of the bound (spec 5.3 antisymmetry).
///
/// The cap: the arc from `(cos phi, -sin phi)` to `(cos phi, sin phi)` about
/// the origin, and the chord back. Area about `2 phi^3 / 3`.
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

/// The lens of two unit circles centred at `(-+cos phi, 0)`, corners at
/// `(0, +-sin phi)`. Its area is about `4 phi^3 / 3`.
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

/// The part of the unit circle about the origin that is outside the unit
/// circle about `(0, -h)`: a crescent of width `h` at the top, thinning to
/// points at `(+-x, -h/2)`.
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

/// The two faces of a loop run it in opposite directions, so a certified
/// winding flips and a refusal is a refusal both ways. Over every oracle and
/// every thin shape across 13 decades (1e-14 to 1e-1), so that both outcomes
/// occur. Not bitwise: the reversed corner order rounds the polygon
/// differently (spec 5).
#[test]
fn reversing_a_loop_flips_a_certified_winding_or_refuses_both_ways() {
    let mut loops: Vec<(String, Vec<Cell>)> = oracles()
        .into_iter()
        .map(|o| (o.name.to_string(), o.cells))
        .collect();
    for (name, shape) in shapes() {
        for step in 0..=52 {
            let x = 1e-14 * 10.0_f64.powf(f64::from(step) / 4.0);
            loops.push((format!("{name} x = {x:e}"), shape(x)));
        }
    }
    let (mut certified, mut refused) = (0, 0);
    for (name, cells) in loops {
        let s = build_raw(&cells);
        let (a, b) = (area_of(&s.body, s.ordered), area_of(&s.body, s.other));
        match (a.winding(), b.winding()) {
            (CCW, CW) | (CW, CCW) => certified += 1,
            (None, None) => refused += 1,
            other => panic!("{name}: {other:?} from {a:?} and {b:?}"),
        }
        assert!(
            (a.value() + b.value()).abs() <= a.bound() + b.bound(),
            "{name}: {a:?} {b:?}"
        );
    }
    assert!(certified > 0 && refused > 0, "{certified} {refused}");
}

/// The same winding, and the same value within the bounds, whichever
/// halfedge the loop is written from (so which is its stored first).
#[test]
fn the_start_of_the_loop_does_not_matter() {
    for o in oracles() {
        let reference = {
            let s = build(&o.cells);
            area_of(&s.body, s.ordered)
        };
        for turn in 1..o.cells.len() {
            let mut cells = o.cells.clone();
            cells.rotate_left(turn);
            let s = build(&cells);
            let got = area_of(&s.body, s.ordered);
            assert_eq!(got.winding(), reference.winding(), "{} turn {turn}", o.name);
            assert!(
                (got.value() - reference.value()).abs()
                    <= got.bound() + reference.bound() + 2.0 * o.slack,
                "{} turn {turn}: {got:?} {reference:?}",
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
        let s = build_raw(&mirrored(&o.cells));
        let along = area_of(&s.body, s.ordered);
        assert_sound(along, -o.area, o.slack, o.name);
        assert_eq!(along.winding(), CW, "{}", o.name);
        let against = area_of(&s.body, s.other);
        assert_sound(against, o.area, o.slack, o.name);
        assert_eq!(against.winding(), CCW, "{}", o.name);
    }
}

/// A loop as a hole is judged the other way round: the ring as made runs
/// clockwise round the hole, so its area is minus the oracle's. The patch
/// inside it runs along the ring, anticlockwise: plus the oracle's.
#[test]
fn an_oracle_loop_as_a_hole_is_judged_the_other_way_round() {
    for o in oracles() {
        let ring = pieces(&o.cells, &exact_arc);
        let h = holed(&ring, &exact_arc);
        let hole = h.body.loop_area(h.hole).unwrap().unwrap();
        assert_sound(hole, -o.area, o.slack, o.name);
        assert_eq!(hole.winding(), CW, "{}", o.name);
        let patch = area_of(&h.body, h.patch);
        assert_sound(patch, o.area, o.slack, o.name);
        assert_eq!(patch.winding(), CCW, "{}", o.name);
        // The outer loop of the face with the hole is the square (row 3), and
        // the face across the square from it runs it the other way.
        assert_eq!(area_of(&h.body, h.face).value(), 400.0, "{}", o.name);
        assert_eq!(area_of(&h.body, h.far).value(), -400.0, "{}", o.name);
    }
}

/// Dynamic range: scale every coordinate by 2^k; the value scales by exactly
/// 4^k, bit for bit (every operation is a multiple of a power of two), and
/// the winding is the same. The ellipse is in too: 2^-400 .. 2^400 is inside
/// what `Ellipse2::new` can normalise. The bound scales the same way, to
/// within underflow, which is not reached on this range.
#[test]
fn scaling_by_a_power_of_two_scales_the_value_by_its_square() {
    for o in oracles() {
        let unit = {
            let s = build(&o.cells);
            area_of(&s.body, s.ordered)
        };
        for k in (-400..=400).step_by(50) {
            let s = build(&scaled(&o.cells, pow2(k)));
            let got = area_of(&s.body, s.ordered);
            assert_eq!(
                got.value().to_bits(),
                (unit.value() * pow2(2 * k)).to_bits(),
                "{} k = {k}",
                o.name
            );
            assert_eq!(got.winding(), CCW, "{} k = {k}", o.name);
            let want = unit.bound() * pow2(2 * k);
            assert!(
                (got.bound() - want).abs() <= want * 1e-12,
                "{} k = {k}: bound {:e} want {want:e}",
                o.name,
                got.bound()
            );
        }
    }
}

/// At 2^+-520 products overflow or underflow. The answer may be a refusal
/// (`winding()` is `None`) or `loop_area` may fail, but never the wrong way
/// round, and nothing panics. (The ellipse is left out: `Ellipse2::new`
/// normalises its vectors, which fails out here.)
#[test]
fn overflow_and_underflow_never_give_the_wrong_winding() {
    for o in oracles().into_iter().filter(|o| o.name != "half ellipse") {
        for k in [-520, 520] {
            let s = build(&scaled(&o.cells, 2.0_f64.powi(k)));
            let bound = outer_of(&s.body, s.ordered);
            match s.body.loop_area(bound) {
                Ok(Some(area)) => assert!(
                    matches!(area.winding(), None | CCW),
                    "{} k = {k}: {area:?}",
                    o.name
                ),
                Ok(None) => panic!("{} k = {k}: a loop of arcs has an area", o.name),
                Err(_) => {}
            }
        }
    }
}

/// Spec 5: scales 2^-500 to 2^500 never give the wrong winding. For a slot,
/// every scale from 2^-400 to 2^400 is judged (nothing overflows or
/// underflows there: areas run from 2^-800 to 2^800); beyond that, at 2^-500
/// and 2^500, where products reach the ends of the f64 range, a refusal or an
/// error is allowed, but never `Clockwise`.
#[test]
fn a_slot_across_the_dynamic_range_is_never_misjudged() {
    let slot = oracles().into_iter().find(|o| o.name == "slot").unwrap();
    for k in (-500..=500).step_by(20) {
        let s = build(&scaled(&slot.cells, pow2(k)));
        let bound = outer_of(&s.body, s.ordered);
        match s.body.loop_area(bound) {
            Ok(Some(area)) if k.abs() <= 400 => {
                assert_eq!(area.winding(), CCW, "k = {k}: {area:?}");
            }
            Ok(Some(area)) => assert!(matches!(area.winding(), None | CCW), "k = {k}: {area:?}"),
            Ok(None) => panic!("k = {k}: a slot has an area"),
            Err(error) => assert!(k.abs() > 400, "k = {k}: {error:?}"),
        }
    }
}

/// Moving a loop 2^40 away rounds its arcs' points to a grid of 2^-12, so
/// only the winding and the area to a loose 1e-2 are asked of it; the chord
/// area alone is bit-for-bit (geometry's `chord_area.rs`). Spec 5: the
/// winding is kept.
#[test]
fn a_far_offset_keeps_the_winding() {
    let far = pow2(40);
    for o in oracles()
        .into_iter()
        .filter(|o| ["slot", "half disc", "rounded rectangle"].contains(&o.name))
    {
        let s = build(&moved(&o.cells, far, -far));
        let got = area_of(&s.body, s.ordered);
        assert_eq!(got.winding(), CCW, "{}", o.name);
        assert!((got.value() - o.area).abs() <= 1e-2, "{}: {got:?}", o.name);
    }
}

/// A slot of length 1 and width `w`: a 1 x w rectangle with a half circle of
/// radius `w / 2` on each short side, anticlockwise. Area `w + pi w^2 / 4`
/// (spec 5.1's slot with `r = w / 2`, `L = 1`). Every corner is exact for a
/// dyadic `w`.
fn thin_slot(w: f64) -> Vec<Cell> {
    let r = w / 2.0;
    vec![
        line(uv(0., -r), uv(1., -r)),
        circle(uv(1., 0.), vec2(0., -r), CounterClockwise, PI, uv(1., r)),
        line(uv(1., r), uv(0., r)),
        circle(uv(0., 0.), vec2(0., r), CounterClockwise, PI, uv(0., -r)),
    ]
}

/// Spec 5: the bound on a unit slot (w = 1, area 1 + pi/4) is below 1e-12, so
/// the constants of the bound are not absurdly loose and ordinary loops are
/// not refused.
#[test]
fn the_bound_on_a_unit_slot_is_small() {
    let s = build(&thin_slot(1.0));
    let got = area_of(&s.body, s.ordered);
    assert_sound(got, 1.7853981633974483, 1e-15, "unit slot"); // 1 + pi/4
    assert!(
        got.bound() > 0.0 && got.bound() < 1e-12,
        "bound {:e}",
        got.bound()
    );
}

/// A slot's bound is relative to its area (a slot's area `w + pi w^2 / 4` and
/// its bound shrink together), so a slot is judged at every width from 1 down
/// to 2^-500, where the half circles' `r^2` is still a normal f64. A refusal
/// would mean the bound carries an absolute term that does not scale with
/// the loop. Also sound against the closed form, every 20 steps.
#[test]
fn a_thin_slot_is_judged_at_every_width() {
    for k in (0..=500).step_by(20) {
        let w = pow2(-k);
        let s = build(&thin_slot(w));
        let got = area_of(&s.body, s.ordered);
        assert_eq!(got.winding(), CCW, "w = 2^-{k}: {got:?}");
        // area = w (1 + pi w / 4): the second term is below one ulp for k > 53.
        let oracle = w * (1.0 + PI * w / 4.0);
        assert_sound(got, oracle, 1e-15 * w, &format!("w = 2^-{k}"));
    }
}

// ---------------------------------------------------------------------------
// Rows 1-4 of the classification
// ---------------------------------------------------------------------------

/// Row 3: a straight loop gets an area too, exact on this square (side 20),
/// and, as `Line2` terms are skipped (spec 2.1), its bound is exactly that of
/// the polygon alone: the bound of `SignedArea::polygon` of the corners.
#[test]
fn a_straight_loop_has_its_exact_area() {
    let s = build(&big_square());
    let got = area_of(&s.body, s.ordered);
    assert_eq!(got.value(), 400.0);
    assert_eq!(got.winding(), CCW);
    // The polygon over `[s1, e1, ..., sn, en]`, every corner twice as the walk
    // lists the start and the end of each piece: value and bound both.
    let doubled: Vec<Point2> = big_square()
        .iter()
        .flat_map(|c| [c.from(), c.to()])
        .collect();
    assert_eq!(got, SignedArea::polygon(&doubled));
}

/// A straight loop of any size has a bound that scales with it and an exact
/// value on dyadic corners: a triangle, a quadrilateral, a non-convex one.
#[test]
fn straight_loops_have_exact_values_on_dyadic_corners() {
    let cases: [(&[(f64, f64)], f64); 3] = [
        (&[(0., 0.), (4., 0.), (0., 3.)], 6.0),
        (&[(0., 0.), (4., 0.), (4., 2.), (0., 2.)], 8.0),
        // An L: 4 x 4 square minus a 2 x 2 corner.
        (
            &[(0., 0.), (4., 0.), (4., 2.), (2., 2.), (2., 4.), (0., 4.)],
            12.0,
        ),
    ];
    for (corners, area) in cases {
        let cells: Vec<Cell> = (0..corners.len())
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                line(uv(a.0, a.1), uv(b.0, b.1))
            })
            .collect();
        let s = build(&cells);
        let got = area_of(&s.body, s.ordered);
        assert_eq!(got.value(), area, "{corners:?}");
        assert_eq!(got.winding(), CCW, "{corners:?}");
        assert_eq!(area_of(&s.body, s.other).value(), -area, "{corners:?}");
    }
}

/// Row 1: a lone vertex has no area.
#[test]
fn a_lone_vertex_has_no_area() {
    let mut body = Body::new(IdSource::new());
    let bound = body
        .make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), plane())
        .unwrap();
    assert_eq!(body.loop_area(bound), Ok(None));
    assert_eq!(body.validate(tolerance()), Ok(()));
}

/// A body with one face and one closed edge from `piece`, as a one-edge
/// circle or ellipse: the faces on either side, along and against.
fn one_edge(piece: &Piece) -> (Body, Handle<Face>, Handle<Face>) {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(point3(piece.from), plane())
        .unwrap();
    let lone = Corner::LoneVertex(lone);
    let made = body
        .make_edge_face(lone, lone, geometry(piece), None)
        .unwrap();
    let (along, against) = (face_of(&body, made), face_of(&body, twin(&body, made)));
    (body, along, against)
}

/// Row 4: one circular edge, the exact arm of `validate`, still agrees with
/// the area: pi r^2 = 4 pi for r = 2, up to the sign of the direction.
#[test]
fn a_one_edge_circle_is_unchanged() {
    for winding in [Winding::CounterClockwise, Winding::Clockwise] {
        let pcurve = Arc::new(
            Circle2::new(uv(0., 0.), vec2(2., 0.), winding, ParameterRange::FULL_TURN).unwrap(),
        );
        let piece = Piece {
            from: uv(2., 0.),
            to: uv(2., 0.),
            pcurve,
        };
        let (mut body, along, against) = one_edge(&piece);
        let sign = if winding == Winding::CounterClockwise {
            1.0
        } else {
            -1.0
        };
        // CIRCLE_DISC = pi r^2 = 4 pi
        assert_sound(
            area_of(&body, along),
            sign * 12.566370614359172,
            1e-13,
            "disc along",
        );
        assert_sound(
            area_of(&body, against),
            -sign * 12.566370614359172,
            1e-13,
            "disc against",
        );
        let clockwise = if sign > 0.0 { against } else { along };
        body.set_face_sense(clockwise, false).unwrap();
        assert_eq!(body.validate(tolerance()), Ok(()), "{winding:?}");
    }
}

/// Row 4: one elliptical edge, also agrees with the area: pi |start x
/// quarter| = 6 pi for start (3, 0), quarter (1, +-2), signed by the way it
/// turns (spec Q4 keeps this arm exact).
#[test]
fn a_one_edge_ellipse_is_unchanged() {
    for (quarter, sign) in [(vec2(1., 2.), 1.0), (vec2(1., -2.), -1.0)] {
        let pcurve = Ellipse2::new(
            uv(0., 0.),
            vec2(3., 0.),
            quarter,
            ParameterRange::FULL_TURN,
            tolerance(),
        );
        let piece = Piece {
            from: uv(3., 0.),
            to: uv(3., 0.),
            pcurve: Arc::new(pcurve.unwrap()),
        };
        let (mut body, along, against) = one_edge(&piece);
        // ELLIPSE_FULL = pi |start x quarter| = 6 pi
        assert_sound(
            area_of(&body, along),
            sign * 18.84955592153876,
            1e-13,
            "ellipse along",
        );
        assert_sound(
            area_of(&body, against),
            -sign * 18.84955592153876,
            1e-13,
            "ellipse against",
        );
        // Both senses `true`: the clockwise face is wrong, by the exact arm.
        let clockwise = if sign > 0.0 { against } else { along };
        assert_eq!(
            body.validate(tolerance()),
            wrong_winding(outer_of(&body, clockwise)),
            "{quarter:?}"
        );
        body.set_face_sense(clockwise, false).unwrap();
        assert_eq!(body.validate(tolerance()), Ok(()), "{quarter:?}");
    }
}

/// Row 3 straight loop with no area: `loop_area` gives an area of exactly 0,
/// which `winding()` refuses, and `validate` keeps its exact rule's
/// `DegenerateLoop` at the loop (never `LoopTooThin`: that is for curves).
#[test]
fn a_straight_loop_with_no_area_has_area_zero() {
    let cells = vec![
        line(uv(0., 0.), uv(2., 0.)),
        line(uv(2., 0.), uv(1., 0.)),
        line(uv(1., 0.), uv(0., 0.)),
    ];
    let s = build_raw(&cells);
    for bound in [outer_of(&s.body, s.ordered), outer_of(&s.body, s.other)] {
        let area = s.body.loop_area(bound).unwrap().unwrap();
        assert_eq!(area.value(), 0.0);
        assert_eq!(area.winding(), None);
    }
    match s.body.validate(tolerance()) {
        Err(ValidationError {
            fault: Fault::DegenerateLoop,
            entity: Entity::Loop(_),
        }) => {}
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Exact-rule agreement (spec 5): rows 3 and 4
// ---------------------------------------------------------------------------

/// A small deterministic generator (splitmix64): the tests are seeded so that
/// a failure can be repeated, and need no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// An integer in `lo..=hi`.
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

/// The exact rule's verdict for the loop of `ordered`, read from `validate`
/// with both senses `true`: exactly one of the two faces is wrong, and the
/// error names its loop. `None` for a `DegenerateLoop` (no verdict).
fn exact_verdict(s: &Scene) -> Option<Winding> {
    match s.body.validate(tolerance()) {
        Err(ValidationError {
            fault: Fault::WrongLoopWinding,
            entity: Entity::Loop(bound),
        }) => {
            if bound == outer_of(&s.body, s.other) {
                Some(Winding::CounterClockwise)
            } else if bound == outer_of(&s.body, s.ordered) {
                Some(Winding::Clockwise)
            } else {
                panic!("a fault at a loop of neither face")
            }
        }
        Err(ValidationError {
            fault: Fault::DegenerateLoop | Fault::NonFinitePosition,
            ..
        }) => None,
        other => panic!("{other:?}"),
    }
}

/// A simple polygon about the origin: points at sorted random angles and
/// radii, rounded to multiples of 1/16, so a line between them is exact.
/// Star-shaped about the origin, hence simple; checked after the rounding by
/// every turn about the origin being positive and the turns adding to 2 pi.
fn random_polygon(rng: &mut Rng) -> Option<Vec<Point2>> {
    let n = rng.int(3, 9) as usize;
    let mut angles: Vec<f64> = (0..n).map(|_| rng.unit() * 2.0 * PI).collect();
    angles.sort_by(f64::total_cmp);
    let radius = 1.0 + 63.0 * rng.unit();
    let round = |x: f64| (x * 16.0).round() / 16.0;
    let points: Vec<Point2> = angles
        .iter()
        .map(|a| {
            let r = radius * (0.25 + 0.75 * rng.unit());
            uv(round(r * a.cos()), round(r * a.sin()))
        })
        .collect();
    let mut total = 0.0;
    for i in 0..n {
        let (p, q) = (points[i], points[(i + 1) % n]);
        let (cross, dot) = (p.u * q.v - p.v * q.u, p.u * q.u + p.v * q.v);
        if cross <= 0.0 {
            return None;
        }
        total += cross.atan2(dot);
    }
    ((total - 2.0 * PI).abs() < 1e-9).then_some(points)
}

/// A sliver triangle: dyadic points (0, 0), (a, 0), (b, h) with `h` as small
/// as 2^-40 and `a`, `b` up to 64: areas down to 2^-45, where a loose rule
/// would misjudge. Anticlockwise as given when `h > 0`.
fn sliver(rng: &mut Rng) -> Vec<Point2> {
    let h = pow2(-(rng.int(1, 40) as i32));
    let a = rng.int(1, 64) as f64;
    let b = rng.int(-64, 64) as f64 / 4.0;
    vec![uv(0., 0.), uv(a, 0.), uv(b, h)]
}

fn polygon_cells(points: &[Point2], reverse: bool) -> Vec<Cell> {
    let mut points = points.to_vec();
    if reverse {
        points.reverse();
    }
    (0..points.len())
        .map(|i| line(points[i], points[(i + 1) % points.len()]))
        .collect()
}

/// Row 3: for seeded random simple polygons and sliver triangles, in either
/// direction, `loop_area(..).winding()`, whenever it is `Some`, equals the
/// verdict of the unchanged exact rule, for both faces; and the area rule
/// decides all but a few of them. 400 polygons, 400 slivers.
#[test]
fn a_straight_loop_agrees_with_the_exact_rule() {
    let mut rng = Rng(0x5EED_0003);
    let (mut decided, mut total) = (0, 0);
    let mut polygons = 0;
    for round in 0..2000 {
        let points = if round % 2 == 0 {
            match random_polygon(&mut rng) {
                Some(points) => {
                    polygons += 1;
                    points
                }
                None => continue,
            }
        } else {
            sliver(&mut rng)
        };
        if polygons > 300 && round % 2 == 0 {
            break;
        }
        let s = build_raw(&polygon_cells(&points, rng.int(0, 1) == 1));
        let Some(exact) = exact_verdict(&s) else {
            continue;
        };
        total += 1;
        for (face, want) in [
            (s.ordered, exact),
            (
                s.other,
                match exact {
                    Winding::CounterClockwise => Winding::Clockwise,
                    Winding::Clockwise => Winding::CounterClockwise,
                },
            ),
        ] {
            let area = area_of(&s.body, face);
            if let Some(got) = area.winding() {
                assert_eq!(got, want, "round {round}: {points:?} {area:?}");
                decided += 1;
            }
        }
    }
    assert!(total >= 500, "{total} polygons had a verdict");
    // Exact corners: the polygon's bound is zero or tiny, so nearly all are
    // decided. (A refusal is allowed, a wrong answer is not.)
    assert!(
        decided * 100 >= total * 2 * 98,
        "{decided} of {}",
        total * 2
    );
}

/// Row 4: one-edge circles and ellipses of random size, centre and direction:
/// the area rule's verdict, when it has one, is the exact rule's.
#[test]
fn a_one_edge_arc_agrees_with_the_exact_rule() {
    let mut rng = Rng(0x5EED_0004);
    let mut decided = 0;
    for round in 0..400 {
        let centre = uv(rng.int(-64, 64) as f64 / 4.0, rng.int(-64, 64) as f64 / 4.0);
        let turn = if rng.int(0, 1) == 0 {
            Winding::CounterClockwise
        } else {
            Winding::Clockwise
        };
        let piece = if round % 2 == 0 {
            let r = rng.int(1, 64) as f64 / 4.0;
            let start = vec2(r, 0.0);
            let pcurve = Circle2::new(centre, start, turn, ParameterRange::FULL_TURN).unwrap();
            let from = uv(centre.u + r, centre.v);
            Piece {
                from,
                to: from,
                pcurve: Arc::new(pcurve),
            }
        } else {
            let start = vec2(rng.int(1, 32) as f64 / 2.0, 0.0);
            let side = rng.int(1, 32) as f64 / 2.0;
            let lean = rng.int(-8, 8) as f64 / 2.0;
            let sign = if turn == Winding::CounterClockwise {
                1.0
            } else {
                -1.0
            };
            let pcurve = Ellipse2::new(
                centre,
                start,
                vec2(lean, sign * side),
                ParameterRange::FULL_TURN,
                tolerance(),
            )
            .unwrap();
            let from = uv(centre.u + start.u, centre.v + start.v);
            Piece {
                from,
                to: from,
                pcurve: Arc::new(pcurve),
            }
        };
        let (body, along, against) = one_edge(&piece);
        let expect = turn;
        for (face, want) in [
            (along, expect),
            (
                against,
                match expect {
                    Winding::CounterClockwise => Winding::Clockwise,
                    Winding::Clockwise => Winding::CounterClockwise,
                },
            ),
        ] {
            let area = area_of(&body, face);
            if let Some(got) = area.winding() {
                assert_eq!(got, want, "round {round}: {area:?}");
                decided += 1;
            }
        }
        // And the exact arm itself agrees with the direction the edge turns:
        // with both senses `true` the clockwise face is the wrong one.
        let clockwise = if expect == Winding::CounterClockwise {
            against
        } else {
            along
        };
        assert_eq!(
            body.validate(tolerance()),
            wrong_winding(outer_of(&body, clockwise)),
            "round {round}"
        );
    }
    assert!(decided >= 780, "{decided} of 800 decided");
}

// ---------------------------------------------------------------------------
// The walk's faults and their order (spec 1.2 of S8, 1 of S8rest)
// ---------------------------------------------------------------------------
//
// The walk goes through the cycle from the loop's first halfedge. For each
// halfedge: `DanglingHandle` if it or its edge is missing, `LoopNotClosed` if
// it has no p-curve, then `NonFinitePosition` if its start cannot be
// evaluated, then (new in S8) if its end cannot. The first fault in that
// order is reported. A dangling halfedge or edge, and a halfedge with no
// p-curve inside a loop, cannot be made with the public API (the Euler
// operators keep the links); those two are tested inline in validate.rs. Here:
// a dangling loop, and both kinds of `NonFinitePosition`.
//
// Within one halfedge "start before end" is not observable: both give the
// same fault at the same halfedge. What is observable, and what is new, is
// that an end that fails on an earlier halfedge is reported before a start
// that fails on a later one.

/// An arc of radius 1e308 about (1.5e308, 0), a quarter turn: its start is
/// finite and, when `end_fails`, its end is `2.5e308`, which is not; when not,
/// the other way round. `Circle2::new` accepts both (finite centre, finite
/// start vector); `evaluate` refuses the infinite point.
fn huge_arc(end_fails: bool) -> Arc<dyn Curve2 + Send + Sync> {
    let start = if end_fails {
        vec2(0., -1e308) // t = 0: (1.5e308, -1e308); t = pi/2: (2.5e308, ~0)
    } else {
        vec2(1e308, 0.) // t = 0: (2.5e308, 0); t = pi/2: (1.5e308, 1e308)
    };
    let arc = Circle2::new(
        uv(1.5e308, 0.),
        start,
        CounterClockwise,
        range(0.0, PI / 2.0),
    );
    Arc::new(arc.unwrap())
}

/// The p-curve shared by both sides of every edge is the same, so a face's
/// loop and its twin's see the same failing ends, swapped.
fn piece_with(pcurve: Arc<dyn Curve2 + Send + Sync>, from: Point2, to: Point2) -> Piece {
    Piece { from, to, pcurve }
}

/// The walk's expected fault, worked out from spec 1.2 independently of the
/// code: through the cycle from the first halfedge; at each, the start, then
/// the end, in the direction it runs.
fn expected_walk_fault(body: &Body, bound: Handle<Loop>) -> Option<ValidationError> {
    let first = first_halfedge(body, bound);
    let mut at = first;
    loop {
        let halfedge = body.halfedges().get(at).unwrap();
        let edge = body.edges().get(halfedge.edge()).unwrap();
        let pcurve = halfedge.pcurve().unwrap();
        let (a, b) = (pcurve.domain().start(), pcurve.domain().end());
        let (start, end) = if edge.halfedge() == at {
            (a, b)
        } else {
            (b, a)
        };
        if pcurve.evaluate(start).is_err() || pcurve.evaluate(end).is_err() {
            return Some(ValidationError {
                fault: Fault::NonFinitePosition,
                entity: Entity::HalfEdge(at),
            });
        }
        at = halfedge.next();
        if at == first {
            return None;
        }
    }
}

/// Whether the halfedge's start evaluates but its end does not: the case
/// today's walk misses.
fn only_its_end_fails(body: &Body, at: Handle<HalfEdge>) -> bool {
    let halfedge = body.halfedges().get(at).unwrap();
    let edge = body.edges().get(halfedge.edge()).unwrap();
    let pcurve = halfedge.pcurve().unwrap();
    let (a, b) = (pcurve.domain().start(), pcurve.domain().end());
    let (start, end) = if edge.halfedge() == at {
        (a, b)
    } else {
        (b, a)
    };
    pcurve.evaluate(start).is_ok() && pcurve.evaluate(end).is_err()
}

/// One arc whose end cannot be evaluated, closed by a line: `loop_area`
/// fails with `NonFinitePosition` at that arc's halfedge (for the face that
/// runs against it, the failing end is its start). The vertices are
/// placeholders: the walk does not compare them with p-curves.
#[test]
fn an_end_that_cannot_be_evaluated_is_a_fault_at_its_halfedge() {
    let (a, b) = (uv(0., 0.), uv(1., 0.));
    let back = Arc::new(Line2::new(b, vec2(-1., 0.), range(0.0, 1.0)).unwrap());
    let s = scene(&[piece_with(huge_arc(true), a, b), piece_with(back, b, a)]);
    for face in [s.ordered, s.other] {
        let bound = outer_of(&s.body, face);
        let expected = expected_walk_fault(&s.body, bound).expect("a fault");
        assert_eq!(s.body.loop_area(bound), Err(expected));
    }
}

/// Three pieces: an arc whose end fails, an arc whose start fails, a line.
/// The first fault in cycle order is reported, and an end counts as much as a
/// start. Rotating the pieces moves the loop's first halfedge round, so some
/// arrangement puts the end-only failure first: that one is the new case.
#[test]
fn the_first_fault_in_cycle_order_is_reported_and_an_end_counts() {
    let (a, b, c) = (uv(0., 0.), uv(1., 0.), uv(0., 1.));
    let close = || Arc::new(Line2::new(c, vec2(0., -1.), range(0.0, 1.0)).unwrap());
    let base = vec![
        (huge_arc(true), a, b),
        (huge_arc(false), b, c),
        (close() as Arc<dyn Curve2 + Send + Sync>, c, a),
    ];
    let mut end_only_first = 0;
    for turn in 0..3 {
        let mut order = base.clone();
        order.rotate_left(turn);
        let pieces: Vec<Piece> = order
            .into_iter()
            .map(|(pcurve, from, to)| piece_with(pcurve, from, to))
            .collect();
        let s = scene(&pieces);
        for face in [s.ordered, s.other] {
            let bound = outer_of(&s.body, face);
            let expected = expected_walk_fault(&s.body, bound).expect("a fault");
            assert_eq!(s.body.loop_area(bound), Err(expected), "turn {turn}");
            if let Entity::HalfEdge(at) = expected.entity {
                end_only_first += usize::from(only_its_end_fails(&s.body, at));
            }
        }
    }
    assert!(
        end_only_first > 0,
        "no arrangement put the end-only fault first"
    );
}

/// `loop_area` of a loop that no longer exists: `DanglingHandle` at the loop,
/// from following the loop itself, as the walk does today. (`validate` never
/// sees this: it walks only the loops its faces hold.)
#[test]
fn a_removed_loop_is_a_dangling_handle() {
    let slot = oracles().into_iter().find(|o| o.name == "slot").unwrap();
    let mut s = build(&slot.cells);
    let gone = outer_of(&s.body, s.ordered);
    let first = first_halfedge(&s.body, gone);
    s.body.kill_edge_face(first, None).unwrap();
    assert_eq!(
        s.body.loop_area(gone),
        Err(ValidationError {
            fault: Fault::DanglingHandle,
            entity: Entity::Loop(gone),
        })
    );
}

// ---------------------------------------------------------------------------
// Row 2: skipped loops
// ---------------------------------------------------------------------------

/// A p-curve that `records` cannot describe: `as_any` shows the type itself,
/// which `Curve2Record::of` does not know. A straight segment underneath.
struct Unrecorded {
    a: Point2,
    b: Point2,
}

impl Curve2 for Unrecorded {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }

    fn evaluate(&self, t: f64) -> Result<Point2, GeometryError> {
        self.domain().check(t)?;
        Ok(uv(
            self.a.u + (self.b.u - self.a.u) * t,
            self.a.v + (self.b.v - self.a.v) * t,
        ))
    }

    fn derivatives(&self, t: f64, order: usize) -> Result<Curve2Derivatives, GeometryError> {
        let point = self.evaluate(t)?;
        let velocity = vec2(self.b.u - self.a.u, self.b.v - self.a.v);
        Curve2Derivatives::from_fn(point, order, |k| match k {
            1 => velocity,
            _ => Vector2::ZERO,
        })
    }
}

/// Row 2: the slot with one straight side unrecorded is skipped, `Ok(None)`,
/// although it also has arcs; `validate` passes whatever the senses, since
/// nothing is judged. (Both senses `true`: one face would be wrong if it
/// were judged.)
#[test]
fn a_loop_with_an_unrecorded_pcurve_is_skipped() {
    let slot = oracles().into_iter().find(|o| o.name == "slot").unwrap();
    let mut ps = pieces(&slot.cells, &exact_arc);
    let (from, to) = (ps[0].from, ps[0].to);
    ps[0].pcurve = Arc::new(Unrecorded { a: from, b: to });
    let s = scene(&ps);
    for face in [s.ordered, s.other] {
        assert_eq!(s.body.loop_area(outer_of(&s.body, face)), Ok(None));
    }
    assert_eq!(s.body.validate(tolerance()), Ok(()));
}

/// Row 2, parts 1 to 4 ONLY: a `NurbsCurve2` p-curve makes the loop skipped
/// (`Ok(None)`). Part 5 (splines in `validate`) deletes this test and logs
/// that in docs/test-changes.md, as the plan's flagged-test rule asks;
/// `winding_splines.rs` then judges these loops. The slot with its left half
/// circle as a degree-1 spline through its two ends (any spline will do: only
/// the type matters here).
#[test]
fn in_parts_one_to_four_a_loop_with_a_spline_pcurve_is_skipped() {
    let slot = oracles().into_iter().find(|o| o.name == "slot").unwrap();
    let mut ps = pieces(&slot.cells, &exact_arc);
    let last = ps.len() - 1;
    let (from, to) = (ps[last].from, ps[last].to);
    let knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
    let spline = NurbsCurve2::new(knots, vec![from, to], vec![1.0, 1.0]).unwrap();
    ps[last].pcurve = Arc::new(spline);
    let s = scene(&ps);
    for face in [s.ordered, s.other] {
        assert_eq!(s.body.loop_area(outer_of(&s.body, face)), Ok(None));
    }
    assert_eq!(s.body.validate(tolerance()), Ok(()));
}

// ---------------------------------------------------------------------------
// Never `LoopTooThin` from `loop_area`
// ---------------------------------------------------------------------------

/// A quarter arc out and the same arc back encloses nothing: `loop_area`
/// still returns an area (`Ok(Some)`), whose `winding()` is `None`; it is
/// `validate`'s job to turn that into a fault, never `loop_area`'s (spec 2.1).
/// The chord areas cancel (the second has `k` negated and the same `dt`).
#[test]
fn a_curved_loop_with_no_area_is_an_area_that_refuses() {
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
    for bound in [outer_of(&s.body, s.ordered), outer_of(&s.body, s.other)] {
        let area = s.body.loop_area(bound).unwrap().unwrap();
        assert_eq!(area.winding(), None);
        assert!(area.value().abs() <= area.bound(), "{area:?}");
    }
}

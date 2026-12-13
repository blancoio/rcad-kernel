//! S8rest part 5: `validate()` and `Body::loop_area` judge loops with spline
//! p-curves. `Body::loop_area` and `Fault::LoopTooThin` are provisional names
//! (spec Q2, Q3). Needs `NurbsCurve2::chord_area` (parts 3 and 4) and the
//! arcs' rule (parts 1 and 2). Thresholds are in `winding_splines_boundaries.rs`.
//!
//! Each oracle loop of `winding_arcs.rs` is built again with its arcs written
//! as rational quadratic splines, a quarter turn at most per piece, and must
//! give the same sign and the same area to within the bounds. Oracles:
//! `oracle/loop_areas.py` and `oracle/bezier_chord_area.py`.
//!
//! The rational arcs here have weights `cos(delta / 2)` rounded to f64, so
//! each is within about 1e-16 of the ideal arc. The tests allow for that with
//! a slack of 20 times the arcs file's.

use geometry::{
    Circle2, Curve2, Ellipse2, Frame, Line, Line2, ParameterRange, Plane, Point2, Point3,
    SignedArea, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve2};
use std::f64::consts::FRAC_PI_2;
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

fn quarter_of(start: Vector2, winding: Winding) -> Vector2 {
    match winding {
        CounterClockwise => vec2(-start.v, start.u),
        Clockwise => vec2(start.v, -start.u),
    }
}

const CCW: Option<Winding> = Some(Winding::CounterClockwise);
const CW: Option<Winding> = Some(Winding::Clockwise);

// ---------------------------------------------------------------------------
// Building with splines
// ---------------------------------------------------------------------------

/// A rational quadratic spline for an arc cell: pieces of at most a quarter
/// turn, each with the control point where the tangents meet and the weight
/// `cos(delta / 2)`. Two knots at each joint (a corner of the control
/// polygon). The first and last control points are the cell's exact ends.
/// For an ellipse the same recipe holds, since an affine map keeps rational
/// quadratics and their weights.
fn spline_arc(cell: &Cell) -> Arc<dyn Curve2 + Send + Sync> {
    let (centre, start, quarter, sweep, to) = match *cell {
        Cell::Circle {
            centre,
            start,
            winding,
            sweep,
            to,
        } => (centre, start, quarter_of(start, winding), sweep, to),
        Cell::Ellipse {
            centre,
            start,
            quarter,
            sweep,
            to,
        } => (centre, start, quarter, sweep, to),
        Cell::Line { .. } => unreachable!("`pieces` builds lines itself"),
    };
    let n = (sweep / FRAC_PI_2).ceil().max(1.0) as usize;
    let delta = sweep / n as f64;
    let weight = (delta / 2.0).cos();
    let on = |t: f64, scale: f64| {
        let (c, s) = (t.cos(), t.sin());
        uv(
            centre.u + scale * (c * start.u + s * quarter.u),
            centre.v + scale * (c * start.v + s * quarter.v),
        )
    };
    let mut points = vec![cell.from()];
    let mut weights = vec![1.0];
    for i in 0..n {
        points.push(on((i as f64 + 0.5) * delta, 1.0 / weight));
        weights.push(weight);
        points.push(if i + 1 == n {
            to
        } else {
            on((i + 1) as f64 * delta, 1.0)
        });
        weights.push(1.0);
    }
    let mut knots = vec![0.0; 3];
    for i in 1..n {
        knots.extend([i as f64; 2]);
    }
    knots.extend([n as f64; 3]);
    Arc::new(NurbsCurve2::new(KnotVector::new(2, knots).unwrap(), points, weights).unwrap())
}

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

/// Both faces have sense `true`.
fn build_raw(cells: &[Cell]) -> Scene {
    scene(&pieces(cells, &spline_arc))
}

/// The `other` face, clockwise for an anticlockwise loop, has sense `false`.
fn build(cells: &[Cell]) -> Scene {
    scene_with_right_senses(&pieces(cells, &spline_arc))
}

fn slack_of(o: &Oracle) -> f64 {
    20.0 * o.slack
}

/// A spline piece with all weights one, from the given control points.
fn bezier(degree: usize, knots: Vec<f64>, raw: &[(f64, f64)]) -> Piece {
    let points: Vec<Point2> = raw.iter().map(|&(u, v)| uv(u, v)).collect();
    let weights = vec![1.0; points.len()];
    let curve = NurbsCurve2::new(
        KnotVector::new(degree, knots).unwrap(),
        points.clone(),
        weights,
    )
    .unwrap();
    Piece {
        from: points[0],
        to: *points.last().unwrap(),
        pcurve: Arc::new(curve),
    }
}

// ---------------------------------------------------------------------------
// The oracle loops with spline arcs (spec 5.1, S8b)
// ---------------------------------------------------------------------------

/// Spec 5.1 with every arc as a rational quadratic spline (`spline_arc`). The
/// spline is the arc only up to the rounding of its weights and middle
/// control points (about 1e-16 relative per piece), so the slack is 20 times
/// the exact-arc slack (`slack_of`): generous, and still far below every
/// oracle area. Both faces are checked, so this is also the antisymmetry of
/// spec 5.3 at topology level for splines.
#[test]
fn each_oracle_loop_with_spline_arcs_has_its_area_and_winding() {
    for o in oracles() {
        let s = build_raw(&o.cells);
        let along = area_of(&s.body, s.ordered);
        assert_sound(along, o.area, slack_of(&o), o.name);
        assert_eq!(along.winding(), CCW, "{}", o.name);
        let against = area_of(&s.body, s.other);
        assert_sound(against, -o.area, slack_of(&o), o.name);
        assert_eq!(against.winding(), CW, "{}", o.name);
    }
}

/// "The loop with each arc written as a rational spline gives the same sign"
/// (plan), and the same area to within the two bounds and the slack.
#[test]
fn splines_and_arcs_agree() {
    for o in oracles() {
        let spline = build(&o.cells);
        let exact = scene_with_right_senses(&pieces(&o.cells, &exact_arc));
        let (a, b) = (
            area_of(&spline.body, spline.ordered),
            area_of(&exact.body, exact.ordered),
        );
        assert_eq!(a.winding(), b.winding(), "{}", o.name);
        assert!(
            (a.value() - b.value()).abs() <= a.bound() + b.bound() + slack_of(&o),
            "{}: {a:?} {b:?}",
            o.name
        );
    }
}

#[test]
fn spline_loops_validate_with_the_right_senses_and_not_the_wrong_ones() {
    for o in oracles() {
        let mut s = build_raw(&o.cells);
        // Both senses `true`: the clockwise face is wrong. Until S8b this
        // loop was skipped, and validate gave `Ok`.
        assert_eq!(
            s.body.validate(tolerance()),
            wrong_winding(outer_of(&s.body, s.other)),
            "{}: reversed loop",
            o.name
        );
        s.body.set_face_sense(s.other, false).unwrap();
        assert_eq!(s.body.validate(tolerance()), Ok(()), "{}", o.name);
        assert_callers_agree(&s.body, o.name);
        s.body.set_face_sense(s.ordered, false).unwrap();
        assert_eq!(
            s.body.validate(tolerance()),
            wrong_winding(outer_of(&s.body, s.ordered)),
            "{}: flipped sense",
            o.name
        );
    }
}

/// One half circle exact and the other a spline, in one loop: the pieces may
/// be of any type (plan: "the collapsed-side path is one more loop piece, any
/// type"). Oracle SLOT_AREA.
#[test]
fn a_loop_may_mix_circles_and_splines() {
    let slot = oracles().into_iter().find(|o| o.name == "slot").unwrap();
    let mixed = |cell: &Cell| match cell {
        Cell::Circle { centre, .. } if centre.u == 0.0 => spline_arc(cell),
        _ => exact_arc(cell),
    };
    let s = scene_with_right_senses(&pieces(&slot.cells, &mixed));
    assert_sound(
        area_of(&s.body, s.ordered),
        slot.area,
        slack_of(&slot),
        "mixed slot",
    );
    assert_eq!(s.body.validate(tolerance()), Ok(()));
}

/// Spec 5.3 mirror: swapping u and v maps every control point exactly and
/// keeps every weight, so the mirrored spline is exactly the mirror of the
/// spline, and its area is the exact negation of the oracle's up to the same
/// slack. The clockwise `ordered` face then wants sense `false`.
#[test]
fn mirroring_a_spline_loop_flips_the_winding() {
    for o in oracles() {
        let mut s = build_raw(&mirrored(&o.cells));
        let along = area_of(&s.body, s.ordered);
        assert_sound(along, -o.area, slack_of(&o), o.name);
        assert_eq!(along.winding(), CW, "{}", o.name);
        s.body.set_face_sense(s.ordered, false).unwrap();
        assert_eq!(s.body.validate(tolerance()), Ok(()), "{}", o.name);
    }
}

/// Spec 5.1 "the loop as a hole is judged the other way round", with spline
/// arcs: the hole is the ring walked against its edges, so its area is minus
/// the oracle's, and a face with sense `true` wants it clockwise. The patch
/// inside runs along the ring, anticlockwise, so sense `false` on it is the
/// first fault.
#[test]
fn a_spline_loop_as_a_hole_is_judged_the_other_way_round() {
    for o in oracles() {
        let ring = pieces(&o.cells, &spline_arc);
        let mut h = holed(&ring, &spline_arc);
        h.body.set_face_sense(h.far, false).unwrap();
        assert_eq!(h.body.validate(tolerance()), Ok(()), "{}", o.name);
        let hole = h.body.loop_area(h.hole).unwrap().unwrap();
        assert_sound(hole, -o.area, slack_of(&o), o.name);
        assert_eq!(hole.winding(), CW, "{}", o.name);
        // The face the hole is in has the square (row 3) as its outer loop.
        assert_eq!(area_of(&h.body, h.face).value(), 400.0, "{}", o.name);
        h.body.set_face_sense(h.patch, false).unwrap();
        assert_eq!(
            h.body.validate(tolerance()),
            wrong_winding(outer_of(&h.body, h.patch)),
            "{}",
            o.name
        );
    }
}

// ---------------------------------------------------------------------------
// Spline-capped faces: curves that are not arcs at all
// ---------------------------------------------------------------------------

/// A cubic hump with a straight side back: clockwise as given. Oracle
/// HUMP_CAPPED_LOOP = -27/5. With both senses `true` the `ordered` face is
/// wrong: `validate` reads a polynomial spline now.
#[test]
fn a_cubic_cap_is_judged() {
    let hump = bezier(
        3,
        vec![0., 0., 0., 0., 1., 1., 1., 1.],
        &[(0., 0.), (0., 3.), (3., 3.), (3., 0.)],
    );
    let back = pieces(&[line(uv(3., 0.), uv(0., 0.))], &spline_arc).remove(0);
    let mut s = scene(&[hump, back]);
    let got = area_of(&s.body, s.ordered);
    assert_sound(got, -5.4, 0.0, "hump");
    assert_eq!(got.winding(), CW);
    assert_eq!(
        s.body.validate(tolerance()),
        wrong_winding(outer_of(&s.body, s.ordered))
    );
    s.body.set_face_sense(s.ordered, false).unwrap();
    assert_eq!(s.body.validate(tolerance()), Ok(()));
    assert_callers_agree(&s.body, "hump");
}

/// A loop of splines only: two parabolic arches, anticlockwise. Oracle
/// TWO_ARCHES_LOOP = 8/3.
#[test]
fn a_loop_of_two_polynomial_arches() {
    let knots = || vec![0., 0., 0., 1., 1., 1.];
    let upper = bezier(2, knots(), &[(1., 0.), (0., 2.), (-1., 0.)]);
    let lower = bezier(2, knots(), &[(-1., 0.), (0., -2.), (1., 0.)]);
    let s = scene_with_right_senses(&[upper, lower]);
    let got = area_of(&s.body, s.ordered);
    assert_sound(got, 2.6666666666666665, 0.0, "two arches");
    assert_eq!(got.winding(), CCW);
    assert_eq!(s.body.validate(tolerance()), Ok(()));
}

// ---------------------------------------------------------------------------
// Dynamic range, and thin loops
// ---------------------------------------------------------------------------

/// The value scales by 4^k, to within the bounds (rational pieces are
/// integrated numerically, so not bit for bit as for arcs).
#[test]
fn scaling_keeps_the_area_and_the_winding() {
    for o in oracles() {
        for k in (-300..=300).step_by(100) {
            let s = build(&scaled(&o.cells, pow2(k)));
            let got = area_of(&s.body, s.ordered);
            let factor = pow2(2 * k);
            assert_sound(
                got,
                o.area * factor,
                slack_of(&o) * factor,
                &format!("{} k = {k}", o.name),
            );
            assert_eq!(got.winding(), CCW, "{} k = {k}", o.name);
            assert_eq!(s.body.validate(tolerance()), Ok(()), "{} k = {k}", o.name);
        }
    }
}

/// At 2^+-520 products overflow or underflow: a refusal is allowed, the wrong
/// way round is not, and nothing panics. (Ellipse left out: `Ellipse2::new`.)
#[test]
fn overflow_and_underflow_never_give_the_wrong_winding() {
    for o in oracles().into_iter().filter(|o| o.name != "half ellipse") {
        for k in [-520, 520] {
            let s = build(&scaled(&o.cells, 2.0_f64.powi(k)));
            let winding = area_of(&s.body, s.ordered).winding();
            assert!(matches!(winding, None | CCW), "{} k = {k}", o.name);
            match s.body.validate(tolerance()) {
                Ok(()) => {}
                Err(ValidationError {
                    fault: Fault::LoopTooThin,
                    ..
                }) => {}
                other => panic!("{} k = {k}: {other:?}", o.name),
            }
        }
    }
}

/// Spec 5.3 translation by 2^40: the corners round to a grid of 2^-12, so the
/// loop the code sees differs from the oracle loop by about perimeter x 2^-12
/// (about 4e-3 for the slot); hence only the winding and a loose 1e-2 on the
/// value. The spline's own chord areas do not depend on the offset beyond
/// their control points' rounding.
#[test]
fn a_far_offset_keeps_the_winding() {
    let far = pow2(40);
    for o in oracles()
        .into_iter()
        .filter(|o| ["slot", "half disc"].contains(&o.name))
    {
        let s = build(&moved(&o.cells, far, -far));
        let got = area_of(&s.body, s.ordered);
        assert_eq!(got.winding(), CCW, "{}", o.name);
        assert!((got.value() - o.area).abs() <= 1e-2, "{}: {got:?}", o.name);
    }
}

/// A circular cap whose arc is a spline: the cap at phi = 0.1 (area about
/// 6.7e-4) is judged, at phi = 1e-12 it is too thin; refused, never wrong, at
/// every size in between; and `validate` agrees with `loop_area` throughout.
/// The rational bound (spec 4) decides how fine the judged end can go, so only
/// 0.1 is asked to be judged.
#[test]
fn a_thin_spline_cap_is_refused_never_misjudged() {
    let cap = |phi: f64| {
        let (c, s) = (phi.cos(), phi.sin());
        vec![
            circle(
                uv(0., 0.),
                vec2(c, -s),
                Winding::CounterClockwise,
                2.0 * phi,
                uv(c, s),
            ),
            line(uv(c, s), uv(c, -s)),
        ]
    };
    let judged = build(&cap(0.1));
    assert_eq!(area_of(&judged.body, judged.ordered).winding(), CCW);
    assert_eq!(judged.body.validate(tolerance()), Ok(()));

    let thin = build(&cap(1e-12));
    assert_eq!(area_of(&thin.body, thin.ordered).winding(), None);
    assert!(matches!(
        thin.body.validate(tolerance()),
        Err(ValidationError {
            fault: Fault::LoopTooThin,
            ..
        })
    ));

    for step in 0..=52 {
        let phi = 1e-14 * 10.0_f64.powf(f64::from(step) / 4.0);
        let s = build(&cap(phi));
        let winding = area_of(&s.body, s.ordered).winding();
        assert!(matches!(winding, None | CCW), "phi {phi:e}: {winding:?}");
        assert_callers_agree(&s.body, &format!("phi {phi:e}"));
    }
}

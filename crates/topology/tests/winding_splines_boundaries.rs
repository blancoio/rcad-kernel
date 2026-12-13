//! S8rest-5 boundaries: `validate()` and `Body::loop_area` on loops with
//! `NurbsCurve2` p-curves: a closed one-edge spline, a spline whose chord
//! area cannot be had, and mixed loops of lines, arcs and splines at the
//! threshold.
//!
//! Provisional names (spec Q1-Q3): `Body::loop_area`, `Fault::LoopTooThin`,
//! `geometry::SignedArea`, `NurbsCurve2::chord_area`. Needs topology to take
//! `nurbs` as a normal dependency (Q8); it is a dev-dependency already, which
//! is all these tests need.
//!
//! The behaviour (the oracle loops built again with spline arcs) is in
//! `winding_splines.rs`. The exact tie `|value| == bound` is tested on
//! `SignedArea::winding` in
//! `crates/geometry/tests/signed_area_boundaries.rs`; here the threshold is
//! found by bisection through `validate`, as in `winding_arcs_boundaries.rs`
//! (whose helpers are copied, trimmed, below: each test file is a crate).
//!
//! Oracles (exact, from `oracle_boundaries.py` beside the spec, standard
//! library only):
//! - the closed cubic Bezier (0,0), (4,0), (4,4), (0,0): area 12/5, by Green's
//!   theorem on the power-basis polynomials in `Fraction`s; it closes on
//!   itself, so the polygon over the joints adds nothing;
//! - the unit circle as four rational quadratic arcs: area pi (closed form;
//!   weights `cos(pi / 4)` are rounded, so the slack is 1e-13);
//! - the slot with its left half circle replaced by the diameter: area
//!   `2 r L + pi r^2 / 2` = 8 + pi / 2 = 9.570796326794897 (r = 1, L = 4).

use geometry::{
    Circle2, Curve2, Curve2Derivatives, Frame, GeometryError, Line, Line2, ParameterRange, Plane,
    Point2, Point3, SignedArea, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve2, NurbsError};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;
use topology::{
    Body, Corner, EdgeGeometry, Entity, Face, Fault, HalfEdge, Handle, IdSource, Loop,
    ValidationError,
};

use Winding::{Clockwise, CounterClockwise};

const CCW: Option<Winding> = Some(Winding::CounterClockwise);
const CW: Option<Winding> = Some(Winding::Clockwise);

type Pcurve = Arc<dyn Curve2 + Send + Sync>;

// ---------------------------------------------------------------------------
// Helpers (copies, trimmed)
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

/// One side of a loop: a straight line, or an arc of a circle from
/// `centre + start` for `sweep` radians (the domain is `[0, sweep]`), ending
/// at `to`, which is written out so that the vertex is exact. How an arc is
/// built (exact circle, or rational spline) is for the test to say.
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
}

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
            Cell::Circle { centre, start, .. } => uv(centre.u + start.u, centre.v + start.v),
        }
    }

    fn to(&self) -> Point2 {
        match *self {
            Cell::Line { to, .. } | Cell::Circle { to, .. } => to,
        }
    }
}

struct Piece {
    from: Point2,
    to: Point2,
    pcurve: Pcurve,
}

/// The vector a quarter turn on from `start`, in the circle's direction.
fn quarter_of(start: Vector2, winding: Winding) -> Vector2 {
    match winding {
        CounterClockwise => vec2(-start.v, start.u),
        Clockwise => vec2(start.v, -start.u),
    }
}

/// A rational quadratic spline for an arc cell: pieces of at most a quarter
/// turn, each with the control point where the tangents meet and the weight
/// `cos(delta / 2)`. Two knots at each joint. The first and last control
/// points are the cell's exact ends.
fn spline_arc(cell: &Cell) -> Pcurve {
    let Cell::Circle {
        centre,
        start,
        winding,
        sweep,
        to,
    } = *cell
    else {
        unreachable!("lines are built by `pieces_by`");
    };
    let quarter = quarter_of(start, winding);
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

fn exact_arc(cell: &Cell) -> Pcurve {
    let Cell::Circle {
        centre,
        start,
        winding,
        sweep,
        ..
    } = *cell
    else {
        unreachable!("lines are built by `pieces_by`");
    };
    Arc::new(Circle2::new(centre, start, winding, range(0.0, sweep)).unwrap())
}

/// Pieces for `cells`: lines are `Line2`, and `arc` builds the p-curve of
/// each arc cell, given its index in the loop.
fn pieces_by(cells: &[Cell], arc: &dyn Fn(usize, &Cell) -> Pcurve) -> Vec<Piece> {
    cells
        .iter()
        .enumerate()
        .map(|(index, cell)| {
            let (from, to) = (cell.from(), cell.to());
            let pcurve: Pcurve = match cell {
                Cell::Line { .. } => {
                    let velocity = vec2(to.u - from.u, to.v - from.v);
                    Arc::new(Line2::new(from, velocity, range(0.0, 1.0)).unwrap())
                }
                _ => arc(index, cell),
            };
            Piece { from, to, pcurve }
        })
        .collect()
}

fn geometry(piece: &Piece) -> EdgeGeometry {
    // `validate` compares neither curves nor vertices with p-curves, so every
    // edge gets the same placeholder 3D line; only the p-curves are real.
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

fn fault(fault: Fault, bound: Handle<Loop>) -> Result<(), ValidationError> {
    Err(ValidationError {
        fault,
        entity: Entity::Loop(bound),
    })
}

/// A body with two faces on either side of one closed loop of edges:
/// `ordered` is the face whose loop runs through the pieces in the order
/// given, `other` the one that runs the other way round. Both start with
/// sense `true`.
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

/// One closed edge on `pcurve`, from `from` to itself: the body and its two
/// faces, along the edge and against it.
fn one_edge(pcurve: Pcurve, from: Point2) -> (Body, Handle<Face>, Handle<Face>) {
    let piece = Piece {
        from,
        to: from,
        pcurve,
    };
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(point3(piece.from), plane())
        .unwrap();
    let lone = Corner::LoneVertex(lone);
    let made = body
        .make_edge_face(lone, lone, geometry(&piece), None)
        .unwrap();
    let (along, against) = (face_of(&body, made), face_of(&body, twin(&body, made)));
    (body, along, against)
}

fn area_of(body: &Body, face: Handle<Face>) -> SignedArea {
    body.loop_area(outer_of(body, face)).unwrap().unwrap()
}

/// `|value - oracle| <= bound + slack`, with half an ulp of the oracle for
/// rounding it once; and a finite, non-negative bound.
fn assert_sound(got: SignedArea, oracle: f64, slack: f64, what: &str) {
    let allowed = got.bound() + slack + f64::EPSILON * oracle.abs() / 2.0;
    assert!(
        (got.value() - oracle).abs() <= allowed,
        "{what}: value {:e} bound {:e} oracle {oracle:e}",
        got.value(),
        got.bound()
    );
    assert!(
        got.bound().is_finite() && got.bound() >= 0.0,
        "{what}: bound {:e}",
        got.bound()
    );
}

fn too_thin_error(result: Result<(), ValidationError>) -> bool {
    matches!(
        result,
        Err(ValidationError {
            fault: Fault::LoopTooThin,
            entity: Entity::Loop(_),
        })
    )
}

// ---------------------------------------------------------------------------
// A closed one-edge spline
// ---------------------------------------------------------------------------

/// The unit circle as `n` rational quadratic arcs, closed.
fn spline_circle(n: usize) -> Pcurve {
    let delta = 2.0 * PI / n as f64;
    let w = (delta / 2.0).cos();
    let mut points = vec![uv(1.0, 0.0)];
    let mut weights = vec![1.0];
    for i in 0..n {
        let mid = (i as f64 + 0.5) * delta;
        points.push(uv(mid.cos() / w, mid.sin() / w));
        weights.push(w);
        points.push(if i + 1 == n {
            uv(1.0, 0.0)
        } else {
            let a = (i + 1) as f64 * delta;
            uv(a.cos(), a.sin())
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

/// The closed cubic Bezier (0,0), (4,0), (4,4), (0,0).
fn closed_cubic() -> Pcurve {
    let knots = KnotVector::new(3, vec![0., 0., 0., 0., 1., 1., 1., 1.]).unwrap();
    let points = vec![uv(0., 0.), uv(4., 0.), uv(4., 4.), uv(0., 0.)];
    Arc::new(NurbsCurve2::new(knots, points, vec![1.0; 4]).unwrap())
}

/// A closed spline edge, a loop of one: the polygon over its ends is a point
/// (zero area), and the chord area is the whole of it. Along the edge it
/// winds anticlockwise (area +oracle) and against it clockwise. With the
/// right senses it passes; with both `true`, or the senses swapped, the
/// wrong face is named, so it is judged and not skipped.
#[test]
fn a_closed_one_edge_spline_loop_is_judged() {
    let rows: [(&str, Pcurve, f64, f64); 3] = [
        // Oracle PI; slack for the rounded weights and middle points.
        ("circle, 4 arcs", spline_circle(4), PI, 1e-13),
        ("circle, 8 arcs", spline_circle(8), PI, 1e-13),
        // Oracle 12/5, exact in the script, rounded once.
        ("cubic", closed_cubic(), 2.4, 0.0),
    ];
    for (name, pcurve, oracle, slack) in rows {
        let start = if name == "cubic" {
            uv(0., 0.)
        } else {
            uv(1., 0.)
        };
        let (mut body, along, against) = one_edge(pcurve, start);
        let (a, b) = (area_of(&body, along), area_of(&body, against));
        assert_sound(a, oracle, slack, name);
        assert_sound(b, -oracle, slack, name);
        assert_eq!(a.winding(), CCW, "{name}: {a:?}");
        assert_eq!(b.winding(), CW, "{name}: {b:?}");
        // Both senses `true`: the clockwise face is wrong.
        assert_eq!(
            body.validate(tolerance()),
            fault(Fault::WrongLoopWinding, outer_of(&body, against)),
            "{name}"
        );
        body.set_face_sense(against, false).unwrap();
        assert_eq!(body.validate(tolerance()), Ok(()), "{name}");
        body.set_face_sense(along, false).unwrap();
        assert_eq!(
            body.validate(tolerance()),
            fault(Fault::WrongLoopWinding, outer_of(&body, along)),
            "{name}"
        );
    }
}

/// A closed spline that encloses nothing, from all its control points at one
/// place, or out and straight back: the area is 0 exactly, and the verdict is
/// `LoopTooThin`, never `DegenerateLoop` (that is for straight loops); from
/// both entries and both faces.
#[test]
fn a_closed_one_edge_spline_with_no_area_is_too_thin_not_degenerate() {
    let knots = || KnotVector::new(2, vec![0., 0., 0., 1., 1., 1.]).unwrap();
    let still = NurbsCurve2::new(knots(), vec![uv(0.5, 0.5); 3], vec![1.0; 3]).unwrap();
    let there_and_back = NurbsCurve2::new(
        knots(),
        vec![uv(0., 0.), uv(2., 0.), uv(0., 0.)],
        vec![1.0; 3],
    )
    .unwrap();
    for (name, curve, from) in [
        ("still", still, uv(0.5, 0.5)),
        ("there and back", there_and_back, uv(0., 0.)),
    ] {
        let (body, along, against) = one_edge(Arc::new(curve), from);
        for face in [along, against] {
            let area = area_of(&body, face);
            assert_eq!(area.winding(), None, "{name}: {area:?}");
        }
        let loops = [outer_of(&body, along), outer_of(&body, against)];
        match body.validate(tolerance()) {
            Err(ValidationError {
                fault: Fault::LoopTooThin,
                entity: Entity::Loop(bound),
            }) => assert!(loops.contains(&bound), "{name}"),
            other => panic!("{name}: {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// A spline whose chord area fails
// ---------------------------------------------------------------------------

/// A spline whose chord area cannot be had (`Overflow`: its area is 1e400) in
/// a loop with a straight side back. The loop is `LoopTooThin` and no other
/// fault: its positions are finite (not `NonFinitePosition`), it has an area
/// of a kind (not `DegenerateLoop`), and the refusal comes before the
/// senses are looked at (not `WrongLoopWinding`, whatever the sense). From
/// both entries and both faces.
#[test]
fn a_spline_whose_chord_area_fails_is_too_thin_and_nothing_else() {
    for big in [1e200, 1e300] {
        for weights in [[1.0, 1.0, 1.0], [1.0, 3.0, 1.0]] {
            let knots = KnotVector::new(2, vec![0., 0., 0., 1., 1., 1.]).unwrap();
            let points = vec![uv(0., 0.), uv(big, 2.0 * big), uv(2.0 * big, 0.)];
            let curve = NurbsCurve2::new(knots, points, weights.to_vec()).unwrap();
            // The premise: the chord area really fails, with `Overflow`.
            assert!(
                matches!(curve.chord_area(), Err(NurbsError::Overflow)),
                "{big:e} {weights:?}: {:?}",
                curve.chord_area()
            );
            let (a, b) = (uv(0., 0.), uv(2.0 * big, 0.));
            let back = Arc::new(Line2::new(b, vec2(-2.0 * big, 0.), range(0.0, 1.0)).unwrap());
            let s = scene(&[
                Piece {
                    from: a,
                    to: b,
                    pcurve: Arc::new(curve),
                },
                Piece {
                    from: b,
                    to: a,
                    pcurve: back,
                },
            ]);
            for face in [s.ordered, s.other] {
                let area = area_of(&s.body, face);
                assert_eq!(area.winding(), None, "{big:e}: {area:?}");
            }
            let mut body = s.body;
            for flipped in [false, true] {
                body.set_face_sense(s.ordered, flipped).unwrap();
                body.set_face_sense(s.other, flipped).unwrap();
                assert!(
                    too_thin_error(body.validate(tolerance())),
                    "{big:e} {flipped}"
                );
            }
        }
    }
}

/// A far weight ratio: the chord area may be refused (past the subdivision
/// cap) or fail with one of the allowed errors, and the loop then is
/// `LoopTooThin`; or it may be decided, and then it is the right winding. It
/// is never `WrongLoopWinding` for the face that is right, and never another
/// fault. The senses are the right ones (the `other` face is `false`).
#[test]
fn a_far_weight_refuses_the_loop_and_never_misjudges_it() {
    for k in [-1000, -500, -40, 40, 500, 1000] {
        let weight = 2.0_f64.powi(k);
        let knots = KnotVector::new(2, vec![0., 0., 0., 1., 1., 1.]).unwrap();
        let points = vec![uv(-1., 0.), uv(0., 1.), uv(1., 0.)];
        let arch = NurbsCurve2::new(knots, points, vec![1.0, weight, 1.0]).unwrap();
        // The arch runs left to right over the top, then straight back: clockwise.
        let back = Arc::new(Line2::new(uv(1., 0.), vec2(-2., 0.), range(0.0, 1.0)).unwrap());
        let s = scene(&[
            Piece {
                from: uv(-1., 0.),
                to: uv(1., 0.),
                pcurve: Arc::new(arch),
            },
            Piece {
                from: uv(1., 0.),
                to: uv(-1., 0.),
                pcurve: back,
            },
        ]);
        let mut body = s.body;
        body.set_face_sense(s.ordered, false).unwrap();
        match body.validate(tolerance()) {
            Ok(()) => {}
            Err(ValidationError {
                fault: Fault::LoopTooThin,
                entity: Entity::Loop(_),
            }) => {}
            other => panic!("w = 2^{k}: {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------

/// A linear tolerance too small to make any two vertices coincide. The split
/// cap has a vertex at (1, 0) and two a distance `sin phi` from it and
/// `2 sin phi` from each other: at `phi` near 5e-6 the first two pairs are
/// closer than the default linear tolerance (1e-5) and the third is not, and
/// the structure check rightly calls that `CoincidenceNotTransitive`. That is
/// not what these tests are about.
fn fine() -> Tolerance {
    Tolerance::new(1e-300, 1e-11).unwrap()
}

// Mixed loops at the threshold
// ---------------------------------------------------------------------------
//
// Cap and lens of radius 1 as in `winding_arcs_boundaries.rs`, with some of
// their arcs as rational splines and some as exact circles, bisected on the
// size `phi` to the two neighbouring floats: `lo` too thin to judge, `hi`
// judged. At `lo`, `loop_area` shows `|value| <= bound` and `validate` says
// `LoopTooThin`; at `hi`, `|value| > bound` and the winding is judged right.
// The bound of a spline is the nurbs crate's, so where the threshold falls
// differs from the arcs'; only that there is one, and that the two sides
// behave, is asserted.

/// The cap of `phi`: arc, then chord. Which p-curve each arc gets is the
/// builder's.
fn cap_cells(phi: f64) -> Vec<Cell> {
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

/// The cap with its arc split at (1, 0), so that a loop has a line, an exact
/// arc and a spline arc: the first half an exact circle, the second half a
/// rational spline. The midpoint `(1, 0)` is exact (angle 0 of the unit
/// circle), so both halves meet at a vertex that is.
fn split_cap_cells(phi: f64) -> Vec<Cell> {
    let (c, s) = (phi.cos(), phi.sin());
    vec![
        circle(uv(0., 0.), vec2(c, -s), CounterClockwise, phi, uv(1., 0.)),
        circle(uv(0., 0.), vec2(1., 0.), CounterClockwise, phi, uv(c, s)),
        line(uv(c, s), uv(c, -s)),
    ]
}

/// The lens of two unit circles centred at `(-+cos phi, 0)`: one arc exact,
/// one a spline, and no line.
fn lens_cells(phi: f64) -> Vec<Cell> {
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

type Build = fn(usize, &Cell) -> Pcurve;

/// Every arc a spline.
fn all_splines(_: usize, cell: &Cell) -> Pcurve {
    spline_arc(cell)
}

/// The arc at index 0 exact, every other a spline.
fn first_exact(index: usize, cell: &Cell) -> Pcurve {
    if index == 0 {
        exact_arc(cell)
    } else {
        spline_arc(cell)
    }
}

/// `(name, cells, how to build, a size surely too thin, a size surely judged)`.
type Mixed = (&'static str, fn(f64) -> Vec<Cell>, Build, f64, f64);

fn mixed_loops() -> [Mixed; 3] {
    [
        ("cap with a spline arc", cap_cells, all_splines, 1e-12, 0.1),
        (
            "line, circle arc and spline arc",
            split_cap_cells,
            first_exact,
            1e-12,
            0.1,
        ),
        (
            "circle arc and spline arc",
            lens_cells,
            first_exact,
            1e-12,
            0.1,
        ),
    ]
}

fn mixed_scene(cells: &[Cell], build: Build) -> Scene {
    scene(&pieces_by(cells, &build))
}

fn too_thin(cells: fn(f64) -> Vec<Cell>, build: Build, x: f64) -> bool {
    let s = mixed_scene(&cells(x), build);
    area_of(&s.body, s.ordered).winding().is_none()
}

/// Bisects over bit patterns for neighbours `lo < hi`, `lo` too thin and `hi`
/// not. The bisection keeps that invariant whether or not the refusal is
/// monotone in the size.
fn threshold(cells: fn(f64) -> Vec<Cell>, build: Build, mut lo: f64, mut hi: f64) -> (f64, f64) {
    assert!(too_thin(cells, build, lo), "should be too thin at {lo:e}");
    assert!(!too_thin(cells, build, hi), "should be judged at {hi:e}");
    while hi.to_bits() - lo.to_bits() > 1 {
        let mid = f64::from_bits((lo.to_bits() + hi.to_bits()) / 2);
        if too_thin(cells, build, mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo, hi)
}

/// At the last refused size `validate` gives `LoopTooThin` and `loop_area`
/// shows `|value| <= bound` (refusal is `<=`: a value on its bound is
/// refused, as `SignedArea`'s own boundary test shows); at the next size up,
/// `|value| > bound` strictly, the winding is judged right, and the clockwise
/// face with sense `true` is the wrong one.
#[test]
fn a_mixed_loop_has_a_threshold_between_two_neighbouring_sizes() {
    for (name, cells, build, surely_thin, surely_judged) in mixed_loops() {
        let (lo, hi) = threshold(cells, build, surely_thin, surely_judged);
        assert_eq!(hi.to_bits() - lo.to_bits(), 1, "{name}: adjacent floats");

        let thin = mixed_scene(&cells(lo), build);
        for face in [thin.ordered, thin.other] {
            let area = area_of(&thin.body, face);
            assert!(
                area.value().abs() <= area.bound(),
                "{name} lo {lo:e}: {area:?}"
            );
            assert_eq!(area.winding(), None, "{name} lo {lo:e}");
        }
        assert!(
            too_thin_error(thin.body.validate(fine())),
            "{name} lo {lo:e}: {:?}",
            thin.body.validate(fine())
        );

        let judged = mixed_scene(&cells(hi), build);
        let (along, against) = (
            area_of(&judged.body, judged.ordered),
            area_of(&judged.body, judged.other),
        );
        assert!(along.value() > along.bound(), "{name} hi {hi:e}: {along:?}");
        assert!(-against.value() > against.bound(), "{name} hi {hi:e}");
        assert_eq!(along.winding(), CCW, "{name} hi {hi:e}");
        assert_eq!(against.winding(), CW, "{name} hi {hi:e}");
        let mut body = judged.body;
        assert_eq!(
            body.validate(fine()),
            fault(Fault::WrongLoopWinding, outer_of(&body, judged.other)),
            "{name} hi {hi:e}"
        );
        body.set_face_sense(judged.other, false).unwrap();
        assert_eq!(body.validate(fine()), Ok(()), "{name} hi {hi:e}");
    }
}

/// Across the decades either side of the threshold, `validate` says
/// `LoopTooThin` exactly when `loop_area(..).winding()` is `None` for some
/// loop, and every judged size passes with the right senses: so a loop of
/// lines, circles and splines never gets two answers.
#[test]
fn a_mixed_loop_is_refused_by_validate_exactly_when_loop_area_refuses() {
    let (mut thin, mut judged) = (0, 0);
    for (name, cells, build, _, _) in mixed_loops() {
        for step in 0..=52 {
            let x = 1e-14 * 10.0_f64.powf(f64::from(step) / 4.0);
            let mut s = mixed_scene(&cells(x), build);
            s.body.set_face_sense(s.other, false).unwrap();
            let refused = [s.ordered, s.other]
                .into_iter()
                .any(|face| area_of(&s.body, face).winding().is_none());
            match s.body.validate(fine()) {
                Err(ValidationError {
                    fault: Fault::LoopTooThin,
                    entity: Entity::Loop(_),
                }) => {
                    assert!(
                        refused,
                        "{name} x = {x:e}: validate refused, loop_area did not"
                    );
                    thin += 1;
                }
                Ok(()) => {
                    assert!(
                        !refused,
                        "{name} x = {x:e}: loop_area refused, validate did not"
                    );
                    judged += 1;
                }
                other => panic!("{name} x = {x:e}: {other:?}"),
            }
        }
    }
    assert!(thin > 0 && judged > 0, "{thin} {judged}");
}

// ---------------------------------------------------------------------------
// Row 2 against splines
// ---------------------------------------------------------------------------

/// A p-curve that `records` cannot describe: a straight segment underneath.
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

/// An unrecorded p-curve still skips the loop, spline or no spline: row 2 is
/// "any p-curve with no record" and comes before the area. `loop_area` is
/// `Ok(None)` and `validate` passes with both senses `true`, though the
/// loop's spline arc would be judged (and one face found wrong) on its own.
/// A walk fault still comes first (see `winding_arcs_boundaries.rs`).
#[test]
fn an_unrecorded_pcurve_still_skips_a_loop_with_a_spline() {
    let cells = split_cap_cells(0.1);
    let mut ps = pieces_by(&cells, &first_exact);
    let last = ps.len() - 1;
    let (from, to) = (ps[last].from, ps[last].to);
    ps[last].pcurve = Arc::new(Unrecorded { a: from, b: to });
    let s = scene(&ps);
    for face in [s.ordered, s.other] {
        assert_eq!(s.body.loop_area(outer_of(&s.body, face)), Ok(None));
    }
    assert_eq!(s.body.validate(tolerance()), Ok(()));
}

/// Replaces `until_part_5_a_loop_with_a_spline_pcurve_is_skipped` of
/// `winding_arcs_boundaries.rs`, which part 5 deletes (logged in
/// docs/test-changes.md): the slot with its left half circle as a degree-1
/// spline through its two ends, which is the diameter, is judged now. Area
/// 8 + pi / 2 (oracle in this file's header), anticlockwise along.
#[test]
fn a_loop_with_a_spline_pcurve_is_judged_not_skipped() {
    let cells = vec![
        line(uv(0., -1.), uv(4., -1.)),
        circle(uv(4., 0.), vec2(0., -1.), CounterClockwise, PI, uv(4., 1.)),
        line(uv(4., 1.), uv(0., 1.)),
        circle(uv(0., 0.), vec2(0., 1.), CounterClockwise, PI, uv(0., -1.)),
    ];
    let diameter = |index: usize, cell: &Cell| -> Pcurve {
        if index == 3 {
            let knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
            let spline =
                NurbsCurve2::new(knots, vec![uv(0., 1.), uv(0., -1.)], vec![1.0, 1.0]).unwrap();
            Arc::new(spline)
        } else {
            exact_arc(cell)
        }
    };
    let mut s = scene(&pieces_by(&cells, &diameter));
    let got = area_of(&s.body, s.ordered);
    assert_sound(got, 8.0 + PI / 2.0, 1e-13, "slot with a diameter");
    assert_eq!(got.winding(), CCW);
    assert_eq!(
        s.body.validate(tolerance()),
        fault(Fault::WrongLoopWinding, outer_of(&s.body, s.other))
    );
    s.body.set_face_sense(s.other, false).unwrap();
    assert_eq!(s.body.validate(tolerance()), Ok(()));
}

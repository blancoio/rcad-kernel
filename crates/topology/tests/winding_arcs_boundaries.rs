//! S8rest-2 boundaries: `validate()` and `Body::loop_area` on loops of lines
//! and arcs, at the threshold (`<=` refuses, `>` certifies), at zero area, in
//! the order faults are reported, and for the loops that are skipped.
//!
//! Provisional names (spec Q1-Q3): `Body::loop_area`, `Fault::LoopTooThin`,
//! `geometry::SignedArea`.
//!
//! What is here, and where the rest is:
//! - The exact-equality case of the rule, `|value| == bound` refusing, is
//!   not rebuilt: `crates/geometry/tests/signed_area_boundaries.rs` has it at
//!   `SignedArea::winding`, the only place the rule lives. This file finds
//!   the two neighbouring sizes of a loop by bisection, through `validate`,
//!   and checks that `loop_area` shows `|value| <= bound` on the refused one
//!   and `|value| > bound` on the judged one.
//! - The walk's own faults, which need a body no public call can make
//!   (no p-curve, a removed edge), are inline tests in
//!   `crates/topology/src/validate.rs`. Here the part the public API can
//!   reach: p-curves whose start or end cannot be evaluated.
//! - Behaviour (oracles, properties) is in `winding_arcs.rs` and
//!   `loop_area.rs`. Helpers below are copies of theirs, trimmed, since each
//!   test file is its own crate.

use geometry::{
    Circle2, Curve2, Curve2Derivatives, Ellipse2, Frame, GeometryError, Line, Line2,
    ParameterRange, Plane, Point2, Point3, SignedArea, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve2};
use std::cmp::Ordering;
use std::f64::consts::PI;
use std::sync::Arc;
use topology::{
    Body, Corner, EdgeGeometry, Entity, Face, Fault, HalfEdge, Handle, IdSource, Loop,
    LoopBoundary, ValidationError,
};

use Winding::{Clockwise, CounterClockwise};

const CCW: Option<Winding> = Some(Winding::CounterClockwise);
const CW: Option<Winding> = Some(Winding::Clockwise);

// ---------------------------------------------------------------------------
// Helpers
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

/// One side of a loop: a straight line, or an arc of a circle from
/// `centre + start` for `sweep` radians (the domain is `[0, sweep]`), ending
/// at `to`, which is written out so that the vertex is exact.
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
    pcurve: Arc<dyn Curve2 + Send + Sync>,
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
        Cell::Line { .. } => unreachable!("`pieces` builds lines itself"),
    }
}

/// Pieces for `cells`: lines are `Line2`, arcs are `Circle2`.
fn pieces(cells: &[Cell]) -> Vec<Piece> {
    cells
        .iter()
        .map(|cell| {
            let (from, to) = (cell.from(), cell.to());
            let pcurve: Arc<dyn Curve2 + Send + Sync> = match cell {
                Cell::Line { .. } => {
                    let velocity = vec2(to.u - from.u, to.v - from.v);
                    Arc::new(Line2::new(from, velocity, range(0.0, 1.0)).unwrap())
                }
                _ => exact_arc(cell),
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

/// Both faces still have sense `true`: the `other` face, which winds
/// clockwise for an anticlockwise loop, is wrong.
fn build_raw(cells: &[Cell]) -> Scene {
    scene(&pieces(cells))
}

/// The `other` face has sense `false`: both faces are right when the loop
/// winds anticlockwise as given.
fn build(cells: &[Cell]) -> Scene {
    let mut s = build_raw(cells);
    s.body.set_face_sense(s.other, false).unwrap();
    s
}

fn area_of(body: &Body, face: Handle<Face>) -> SignedArea {
    body.loop_area(outer_of(body, face)).unwrap().unwrap()
}

/// The first fault `validate` must find, restated from the order alone:
/// faces in arena order, each with its outer loop and then its holes in
/// stored order; a loop with an area that refuses is `LoopTooThin`, one that
/// certifies the wrong way for its face's sense is `WrongLoopWinding`.
/// `None` when every loop passes (or has no area to judge). Uses `loop_area`
/// for the area, so it checks the order and the sense, not the areas.
fn first_fault(body: &Body) -> Option<ValidationError> {
    for (_, face) in body.faces().iter() {
        let loops = std::iter::once(face.outer_loop()).chain(face.inner_loops().iter().copied());
        for (index, bound) in loops.enumerate() {
            let Some(area) = body.loop_area(bound).unwrap() else {
                continue;
            };
            let entity = Entity::Loop(bound);
            let Some(found) = area.winding() else {
                return Some(ValidationError {
                    fault: Fault::LoopTooThin,
                    entity,
                });
            };
            let anticlockwise = (index == 0) == face.same_sense();
            let wanted = if anticlockwise {
                CounterClockwise
            } else {
                Clockwise
            };
            if found != wanted {
                return Some(ValidationError {
                    fault: Fault::WrongLoopWinding,
                    entity,
                });
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// The threshold: `<=` refuses, `>` certifies
// ---------------------------------------------------------------------------
//
// Three loops that thin out as one number `x` shrinks, all anticlockwise,
// all with arcs of radius 1: a cap (arc and chord), a lens, a crescent. Each
// gets its parameter `x` bisected over the f64 bit patterns until two
// neighbours remain, `lo` too thin to judge and `hi` judged. Then
// `loop_area` must show `|value| <= bound` at `lo` and `|value| > bound` at
// `hi`, and `validate` must agree with it.

/// A circular cap: the arc from `(cos phi, -sin phi)` to `(cos phi, sin phi)`
/// about the origin, and the chord back. Its area is about `2 phi^3 / 3`.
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

fn too_thin(shape: Shape, x: f64) -> bool {
    let s = build_raw(&shape(x));
    area_of(&s.body, s.ordered).winding().is_none()
}

/// Bisects over bit patterns (positive floats sort as their bits do) for
/// neighbours `lo < hi`, `lo` too thin and `hi` not.
fn threshold(shape: Shape, mut lo: f64, mut hi: f64) -> (f64, f64) {
    assert!(too_thin(shape, lo), "the loop should be too thin at {lo:e}");
    assert!(!too_thin(shape, hi), "the loop should be judged at {hi:e}");
    while hi.to_bits() - lo.to_bits() > 1 {
        let mid = f64::from_bits((lo.to_bits() + hi.to_bits()) / 2);
        if too_thin(shape, mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo, hi)
}

// A slot has no threshold to bisect above underflow. A slot of length 1 and
// width `w` has area `w + pi w^2 / 4`, and its bound shrinks with it (the
// polygon's permanent is about `2w`, the half circles' terms about `w^2`), so
// `|value| / bound` stays near 1e15 at every width down to where the bound's
// absolute underflow terms (`(2n + 2) eta`, about 2^-1070) meet the value.
// The plan names a slot as the shape to bisect (S8's boundary line); the cap
// stands in for it, whose chord-area bound is absolute in the angle `dt`
// (spec 3), not in its value, so it does reach a threshold, near phi = 4e-8.
// What a slot shows is the other side of the rule, below.
fn shapes() -> [(&'static str, Shape, f64, f64); 3] {
    // (name, shape, a value that is surely too thin, one that is surely not)
    [
        ("cap", cap, 1e-12, 0.1),
        ("lens", thin_lens, 1e-12, 0.1),
        ("crescent", thin_crescent, 1e-18, 1e-3),
    ]
}

/// At the last refused size `validate` gives `LoopTooThin` and `loop_area`
/// shows `|value| <= bound`; at the next size up the winding is judged right
/// and `|value| > bound`.
///
/// `<` against `<=`: refusal is `|value| <= bound`, so a value that lands
/// exactly on its bound is refused; the assertions below are written as
/// `<=` and as the negation of `>` on purpose. Reaching `value == bound` by
/// bisection is not to be had (the bound is a rounded product, the value a
/// rounded sum); the exact tie is tested on `SignedArea` itself, in geometry.
#[test]
fn just_below_the_bound_is_too_thin_and_just_above_is_judged() {
    for (name, shape, surely_thin, surely_judged) in shapes() {
        let (lo, hi) = threshold(shape, surely_thin, surely_judged);
        assert_eq!(hi.to_bits() - lo.to_bits(), 1, "{name}: adjacent floats");

        // At `lo`: |value| <= bound, from both faces, whichever sense each
        // has, because `LoopTooThin` is found before the sense is looked at.
        let thin = build_raw(&shape(lo));
        for face in [thin.ordered, thin.other] {
            let area = area_of(&thin.body, face);
            assert!(
                area.value().abs() <= area.bound(),
                "{name} lo {lo:e}: {area:?}"
            );
            assert_ne!(
                area.value().partial_cmp(&area.bound()),
                Some(Ordering::Greater),
                "{name} lo {lo:e}"
            );
            assert_ne!(
                (-area.value()).partial_cmp(&area.bound()),
                Some(Ordering::Greater),
                "{name} lo {lo:e}"
            );
            assert_eq!(area.winding(), None, "{name} lo {lo:e}");
        }
        let loops = [
            outer_of(&thin.body, thin.ordered),
            outer_of(&thin.body, thin.other),
        ];
        match thin.body.validate(tolerance()) {
            Err(ValidationError {
                fault: Fault::LoopTooThin,
                entity: Entity::Loop(bound),
            }) => assert!(loops.contains(&bound), "{name}"),
            other => panic!("{name} lo {lo:e}: {other:?}"),
        }
        // With the right senses the answer is the same.
        let mut right = build(&shape(lo));
        assert!(matches!(
            right.body.validate(tolerance()),
            Err(ValidationError {
                fault: Fault::LoopTooThin,
                ..
            })
        ));
        right.body.set_face_sense(right.ordered, false).unwrap();
        assert!(matches!(
            right.body.validate(tolerance()),
            Err(ValidationError {
                fault: Fault::LoopTooThin,
                ..
            })
        ));

        // At `hi`: |value| > bound, strictly, and the winding is judged:
        // anticlockwise along, clockwise against, so the right senses pass
        // and the raw ones find the clockwise face wrong.
        let judged = build_raw(&shape(hi));
        let (along, against) = (
            area_of(&judged.body, judged.ordered),
            area_of(&judged.body, judged.other),
        );
        assert!(along.value() > along.bound(), "{name} hi {hi:e}: {along:?}");
        assert!(-against.value() > against.bound(), "{name} hi {hi:e}");
        assert_eq!(along.winding(), CCW, "{name} hi {hi:e}");
        assert_eq!(against.winding(), CW, "{name} hi {hi:e}");
        assert_eq!(
            judged.body.validate(tolerance()),
            fault(
                Fault::WrongLoopWinding,
                outer_of(&judged.body, judged.other)
            ),
            "{name} hi {hi:e}"
        );
        assert_eq!(
            build(&shape(hi)).body.validate(tolerance()),
            Ok(()),
            "{name} hi {hi:e}"
        );
    }
}

/// Across six decades either side of the threshold, `validate` fails with
/// `LoopTooThin` exactly when `loop_area(..).winding()` is `None`, and
/// otherwise passes with the right senses: the one function decides both.
#[test]
fn validate_and_loop_area_agree_across_the_threshold() {
    let (mut thin, mut judged) = (0, 0);
    for (name, shape, _, _) in shapes() {
        for step in 0..=52 {
            let x = 1e-14 * 10.0_f64.powf(f64::from(step) / 4.0);
            let s = build(&shape(x));
            let refused = [s.ordered, s.other]
                .into_iter()
                .any(|face| area_of(&s.body, face).winding().is_none());
            match s.body.validate(tolerance()) {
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

/// A slot has no threshold above underflow. Its width goes from 1 to 2^-1000
/// and it is judged anticlockwise at every one, `validate` passing with the
/// right senses; at 2^-1020 the bound's absolute terms (about 2^-1070) are
/// still far under the area, and the answer may be a refusal only if it is
/// never the wrong winding. (Widths down to 2^-500 are in `winding_arcs.rs`.)
#[test]
fn a_slot_is_judged_at_every_width_down_to_underflow() {
    let slot = |w: f64| {
        let r = w / 2.0;
        vec![
            line(uv(0., -r), uv(1., -r)),
            circle(uv(1., 0.), vec2(0., -r), CounterClockwise, PI, uv(1., r)),
            line(uv(1., r), uv(0., r)),
            circle(uv(0., 0.), vec2(0., r), CounterClockwise, PI, uv(0., -r)),
        ]
    };
    for k in [0, 1, 10, 100, 300, 500, 700, 900, 1000] {
        let s = build(&slot(pow2(-k)));
        let got = area_of(&s.body, s.ordered);
        assert_eq!(got.winding(), CCW, "w = 2^-{k}: {got:?}");
        assert_eq!(s.body.validate(tolerance()), Ok(()), "w = 2^-{k}");
    }
    let s = build(&slot(pow2(-1020)));
    let winding = area_of(&s.body, s.ordered).winding();
    assert!(matches!(winding, None | CCW), "{winding:?}");
}

// ---------------------------------------------------------------------------
// Zero area
// ---------------------------------------------------------------------------

/// A quarter arc out and the same arc back: no area, not straight. The chord
/// areas cancel exactly (the second has `k` negated and the same `dt`); the
/// polygon through the evaluated ends is about 2.5e-17, under the arcs'
/// bounds of about 2e-15. `LoopTooThin`, never `DegenerateLoop`, from both
/// entries and from both faces; also for half a circle out and back.
#[test]
fn a_curved_loop_with_no_area_is_too_thin_never_degenerate() {
    let quarter = vec![
        circle(
            uv(0., 0.),
            vec2(1., 0.),
            CounterClockwise,
            PI / 2.0,
            uv(0., 1.),
        ),
        circle(uv(0., 0.), vec2(0., 1.), Clockwise, PI / 2.0, uv(1., 0.)),
    ];
    let half = vec![
        circle(uv(0., 0.), vec2(1., 0.), CounterClockwise, PI, uv(-1., 0.)),
        circle(uv(0., 0.), vec2(-1., 0.), Clockwise, PI, uv(1., 0.)),
    ];
    for (name, cells) in [("quarter", quarter), ("half", half)] {
        let s = build_raw(&cells);
        let loops = [outer_of(&s.body, s.ordered), outer_of(&s.body, s.other)];
        match s.body.validate(tolerance()) {
            Err(ValidationError {
                fault: Fault::LoopTooThin,
                entity: Entity::Loop(bound),
            }) => assert!(loops.contains(&bound), "{name}"),
            other => panic!("{name}: {other:?}"),
        }
        for bound in loops {
            let area = s.body.loop_area(bound).unwrap().unwrap();
            assert_eq!(area.winding(), None, "{name}: {area:?}");
        }
        // The structure has no say.
        assert_eq!(s.body.validate_structure(tolerance()), Ok(()), "{name}");
    }
}

/// A straight loop with no area, out and straight back, is still
/// `DegenerateLoop` at the loop (the exact rule), and `loop_area` gives it
/// an area of exactly 0, which `winding()` refuses. The contrast with the
/// curved loop above is the point: exactly zero and certainly nothing, against
/// too little to tell.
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
    for bound in loops {
        let area = s.body.loop_area(bound).unwrap().unwrap();
        assert_eq!(area.value(), 0.0);
        assert_eq!(area.winding(), None);
    }
}

/// Builds one closed edge on `pcurve`, from its start to itself, and returns
/// the body and its two faces (along the edge, against it).
fn one_edge(
    pcurve: Arc<dyn Curve2 + Send + Sync>,
    from: Point2,
) -> (Body, Handle<Face>, Handle<Face>) {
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

/// Row 4 keeps its exact arm: a one-edge circle or ellipse is judged by the
/// way it turns, not by its area. At radius 2^-600 the area's `r^2` underflows
/// to 0, so `loop_area` refuses, while `validate` still knows the turn:
/// anticlockwise along, clockwise against, with the right senses it passes
/// and with the wrong ones it names the wrong face. Never `LoopTooThin`.
#[test]
fn a_one_edge_circle_or_ellipse_keeps_its_exact_verdict() {
    let r = pow2(-600);
    let circles = [CounterClockwise, Clockwise].map(|winding| {
        let pcurve = Circle2::new(uv(0., 0.), vec2(r, 0.), winding, ParameterRange::FULL_TURN);
        (
            winding,
            Arc::new(pcurve.unwrap()) as Arc<dyn Curve2 + Send + Sync>,
        )
    });
    // An ellipse turning anticlockwise (start (r, 0), quarter (0, r / 2)) and
    // one clockwise (quarter (0, -r / 2)).
    let ellipses = [(CounterClockwise, 0.5 * r), (Clockwise, -0.5 * r)].map(|(winding, q)| {
        let pcurve = Ellipse2::new(
            uv(0., 0.),
            vec2(r, 0.),
            vec2(0., q),
            ParameterRange::FULL_TURN,
            tolerance(),
        );
        (
            winding,
            Arc::new(pcurve.unwrap()) as Arc<dyn Curve2 + Send + Sync>,
        )
    });
    for (name, rows) in [("circle", circles), ("ellipse", ellipses)] {
        for (turn, pcurve) in rows {
            let (mut body, along, against) = one_edge(pcurve, uv(r, 0.));
            // The area is below the underflow: refused, so the exact arm is
            // what judges.
            for face in [along, against] {
                let area = area_of(&body, face);
                assert_eq!(area.winding(), None, "{name} {turn:?}: {area:?}");
            }
            let (right_way, wrong_way) = if turn == CounterClockwise {
                (along, against)
            } else {
                (against, along)
            };
            assert_eq!(
                body.validate(tolerance()),
                fault(Fault::WrongLoopWinding, outer_of(&body, wrong_way)),
                "{name} {turn:?}"
            );
            body.set_face_sense(wrong_way, false).unwrap();
            assert_eq!(body.validate(tolerance()), Ok(()), "{name} {turn:?}");
            // And the face that is right fails when its sense is flipped.
            body.set_face_sense(right_way, false).unwrap();
            assert_eq!(
                body.validate(tolerance()),
                fault(Fault::WrongLoopWinding, outer_of(&body, right_way)),
                "{name} {turn:?}"
            );
        }
    }
}

// NOTE (no test): the one-edge ellipse's `DegenerateLoop` arm, for an
// ellipse whose start and quarter are parallel, cannot be reached through the
// public API. `Ellipse2::new` refuses an exactly parallel pair for every
// positive tolerance: such vectors normalise to identical bits, so the angle
// between them is exactly 0, and 0 is below any positive angular tolerance.
// The code comment in `validate.rs` says as much ("Not from an accepted
// `Ellipse2`"); the arm stays as a defence.

// ---------------------------------------------------------------------------
// The walk, through the public API
// ---------------------------------------------------------------------------
//
// The walk goes through the cycle from the loop's first halfedge. For each
// halfedge `DanglingHandle`, `LoopNotClosed`, then `NonFinitePosition` for the
// start and then for the end. A halfedge with no edge or no p-curve inside a
// loop cannot be made with the public API; those two are inline tests in
// `validate.rs`. What is reachable here is p-curves whose start or end cannot
// be evaluated.
//
// Within one halfedge "start before end" is not observable: both give the
// same fault at the same halfedge. What is observable, and new, is that an end
// that fails on an earlier halfedge is reported before a start that fails on a
// later one. A walk that evaluated starts only would report the later one.

/// An arc of radius 1e308 about (1.5e308, 0), a quarter turn: when
/// `end_fails` its start is finite and its end is `2.5e308`, which is not;
/// when not, the other way round. `Circle2::new` accepts both (finite centre,
/// finite start vector); `evaluate` refuses the infinite point.
fn huge_arc(end_fails: bool) -> Arc<dyn Curve2 + Send + Sync> {
    let start = if end_fails {
        vec2(0., -1e308)
    } else {
        vec2(1e308, 0.)
    };
    let arc = Circle2::new(
        uv(1.5e308, 0.),
        start,
        CounterClockwise,
        range(0.0, PI / 2.0),
    );
    Arc::new(arc.unwrap())
}

fn piece_with(pcurve: Arc<dyn Curve2 + Send + Sync>, from: Point2, to: Point2) -> Piece {
    Piece { from, to, pcurve }
}

/// Which end of the p-curve a halfedge meets first: its domain start when
/// it runs along its edge, its domain end against.
fn ends_in_order(body: &Body, at: Handle<HalfEdge>) -> (f64, f64) {
    let halfedge = body.halfedges().get(at).unwrap();
    let edge = body.edges().get(halfedge.edge()).unwrap();
    let domain = halfedge.pcurve().unwrap().domain();
    if edge.halfedge() == at {
        (domain.start(), domain.end())
    } else {
        (domain.end(), domain.start())
    }
}

/// The walk's expected fault, restated from the order and independent of the
/// code: through the cycle from the first halfedge, the first one whose
/// start or whose end cannot be evaluated.
fn expected_walk_fault(body: &Body, bound: Handle<Loop>) -> Option<ValidationError> {
    let first = first_halfedge(body, bound);
    let mut at = first;
    loop {
        let (start, end) = ends_in_order(body, at);
        let pcurve = body.halfedges().get(at).unwrap().pcurve().unwrap();
        if pcurve.evaluate(start).is_err() || pcurve.evaluate(end).is_err() {
            return Some(ValidationError {
                fault: Fault::NonFinitePosition,
                entity: Entity::HalfEdge(at),
            });
        }
        at = body.halfedges().get(at).unwrap().next();
        if at == first {
            return None;
        }
    }
}

/// Whether the halfedge's start evaluates but its end does not.
fn only_its_end_fails(body: &Body, at: Handle<HalfEdge>) -> bool {
    let (start, end) = ends_in_order(body, at);
    let pcurve = body.halfedges().get(at).unwrap().pcurve().unwrap();
    pcurve.evaluate(start).is_ok() && pcurve.evaluate(end).is_err()
}

/// One arc whose end cannot be evaluated, closed by a line. Both entries
/// fail with `NonFinitePosition` at that arc's halfedge (for the face that
/// runs against it, the failing end is its start), and `validate` reports
/// that, not `LoopTooThin`, though the loop's area would be a refusal
/// (the arc's chord area is infinite).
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
    // `validate` stops at the first face in arena order; whichever it is,
    // the fault is that face's.
    let found = s.body.validate(tolerance()).unwrap_err();
    assert_eq!(found.fault, Fault::NonFinitePosition);
    let candidates = [s.ordered, s.other]
        .map(|face| expected_walk_fault(&s.body, outer_of(&s.body, face)).unwrap());
    assert!(candidates.contains(&found), "{found:?}");
}

/// Three pieces: an arc whose end fails, an arc whose start fails, a line.
/// Rotating the pieces moves the loop's first halfedge round, and both faces
/// run the loop in opposite directions, so the failing ends fall in six
/// different orders. In each, the fault reported is the first one in cycle
/// order by an independent restatement, from `loop_area` and from `validate`
/// (never `LoopTooThin`), and the count of cases in which the first fault is
/// an end-only failure, the new one, is not zero: in those an end failure on
/// halfedge 1 beat a start failure on halfedge 2.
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
    let mut cases = 0;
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
            cases += 1;
        }
        // `validate` reports the first face's first fault in arena order.
        let mut first_in_arena = None;
        for (_, face) in s.body.faces().iter() {
            if let Some(found) = expected_walk_fault(&s.body, face.outer_loop()) {
                first_in_arena = Some(found);
                break;
            }
        }
        assert_eq!(
            s.body.validate(tolerance()),
            Err(first_in_arena.unwrap()),
            "turn {turn}"
        );
    }
    assert_eq!(cases, 6);
    assert!(
        end_only_first > 0,
        "no arrangement put the end-only fault first"
    );
}

/// A walk fault on any halfedge beats the verdict on the area: a thin cap
/// (too thin on its own, see the threshold above) whose chord is replaced by
/// two sides, the first an arc whose end cannot be evaluated, is
/// `NonFinitePosition` at that halfedge, not `LoopTooThin`.
#[test]
fn a_walk_fault_beats_too_thin() {
    let mut cells = cap(1e-12);
    // Replace the chord by two sides, the first through a point whose arc
    // cannot be evaluated: the cap's own sides are untouched.
    let last = cells.pop().unwrap();
    let (from, to) = (last.from(), last.to());
    let mid = uv(from.u, 0.0);
    let mut ps = pieces(&cells);
    let down =
        Arc::new(Line2::new(mid, vec2(to.u - mid.u, to.v - mid.v), range(0.0, 1.0)).unwrap());
    ps.push(piece_with(huge_arc(true), from, mid));
    ps.push(piece_with(down, mid, to));
    let s = scene(&ps);
    for face in [s.ordered, s.other] {
        let bound = outer_of(&s.body, face);
        let expected = expected_walk_fault(&s.body, bound).expect("a fault");
        assert_eq!(s.body.loop_area(bound), Err(expected));
    }
    let found = s.body.validate(tolerance()).unwrap_err();
    assert_eq!(found.fault, Fault::NonFinitePosition);
}

/// Row 1: a lone vertex is skipped, whatever else is in the body.
#[test]
fn a_lone_vertex_has_no_area_and_is_not_walked() {
    let mut body = Body::new(IdSource::new());
    let bound = body
        .make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), plane())
        .unwrap();
    assert_eq!(body.loop_area(bound), Ok(None));
    assert_eq!(body.validate(tolerance()), Ok(()));
}

/// `loop_area` of a loop that no longer exists: `DanglingHandle` at the loop,
/// from following the loop itself. (`validate` never sees this: it walks only
/// the loops its faces hold.)
#[test]
fn a_removed_loop_is_a_dangling_handle() {
    let slot = vec![
        line(uv(0., -1.), uv(4., -1.)),
        circle(uv(4., 0.), vec2(0., -1.), CounterClockwise, PI, uv(4., 1.)),
        line(uv(4., 1.), uv(0., 1.)),
        circle(uv(0., 0.), vec2(0., 1.), CounterClockwise, PI, uv(0., -1.)),
    ];
    let mut s = build(&slot);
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
// Order across loops and faces
// ---------------------------------------------------------------------------

/// A body with a face that has a hole: the outer loop `outer` (cut as a pair
/// of faces, `ordered` and `other`) with the loop `ring` cut out of it as a
/// hole, by a bridge from the outer loop's first corner, the ring of edges,
/// and the bridge cut again. The ring, as given, is the other side of a
/// `patch` face, so the hole in `ordered` runs the other way round the ring:
/// an anticlockwise ring makes a clockwise hole, which is right in a face with
/// sense `true`. Faces are created in the order `ordered`/`other` (one then
/// the other), then `patch`.
struct Holed {
    body: Body,
    ordered: Handle<Face>,
    other: Handle<Face>,
    patch: Handle<Face>,
    hole: Handle<Loop>,
}

fn holed(outer: &[Cell], ring: &[Cell]) -> Holed {
    let ring = pieces(ring);
    assert!(ring.len() >= 2);
    let Scene {
        mut body,
        ordered,
        other,
    } = scene(&pieces(outer));
    let corner = first_halfedge(&body, outer_of(&body, ordered));
    let from = start_of(&body, corner);
    let bridge_piece = pieces(&[line(from, ring[0].from)]).remove(0);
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
    assert_eq!(body.faces().get(ordered).unwrap().inner_loops(), &[hole]);
    Holed {
        body,
        ordered,
        other,
        patch,
        hole,
    }
}

/// A ring far from the others that is easy to judge: the slot, anticlockwise.
fn slot_ring() -> Vec<Cell> {
    vec![
        line(uv(0., -1.), uv(4., -1.)),
        circle(uv(4., 0.), vec2(0., -1.), CounterClockwise, PI, uv(4., 1.)),
        line(uv(4., 1.), uv(0., 1.)),
        circle(uv(0., 0.), vec2(0., 1.), CounterClockwise, PI, uv(0., -1.)),
    ]
}

/// The slot walked the other way: clockwise, from the same corner (0, -1):
/// up the left half circle, along the top, down the right half circle, and
/// back along the bottom.
fn slot_ring_clockwise() -> Vec<Cell> {
    vec![
        circle(uv(0., 0.), vec2(0., -1.), Clockwise, PI, uv(0., 1.)),
        line(uv(0., 1.), uv(4., 1.)),
        circle(uv(4., 0.), vec2(0., 1.), Clockwise, PI, uv(4., -1.)),
        line(uv(4., -1.), uv(0., -1.)),
    ]
}

/// A square of side 20 about the origin, anticlockwise.
fn big_square() -> Vec<Cell> {
    let corners = [uv(-10., -10.), uv(10., -10.), uv(10., 10.), uv(-10., 10.)];
    (0..4)
        .map(|i| line(corners[i], corners[(i + 1) % 4]))
        .collect()
}

/// A loop that is too thin to judge, anticlockwise: a lens of area about
/// 1e-36 (its bound is about 1e-15).
fn thin_outer() -> Vec<Cell> {
    thin_lens(1e-12)
}

fn is_before(body: &Body, a: Handle<Face>, b: Handle<Face>) -> bool {
    let position = |face| body.faces().iter().position(|(h, _)| h == face).unwrap();
    position(a) < position(b)
}

/// `LoopTooThin` on an earlier face beats `WrongLoopWinding` on a later one:
/// the patch (the last face made) has the wrong sense, and the faces of the
/// thin outer loop come before it. Faces are checked in arena order and the
/// first fault is returned, so the error is the thin loop's and not the
/// patch's. The control, with an outer loop that is easy to judge and the
/// same wrong sense on the patch, finds the patch's `WrongLoopWinding`.
#[test]
fn too_thin_on_an_earlier_face_beats_wrong_winding_on_a_later_one() {
    // Control: judged outer, wrong patch.
    let mut control = holed(&big_square(), &slot_ring());
    control.body.set_face_sense(control.other, false).unwrap();
    control.body.set_face_sense(control.patch, false).unwrap();
    assert_eq!(
        control.body.validate(tolerance()),
        fault(
            Fault::WrongLoopWinding,
            outer_of(&control.body, control.patch)
        ),
        "control"
    );

    // The same wrong patch, with a thin outer loop on the first faces.
    let mut s = holed(&thin_outer(), &slot_ring());
    s.body.set_face_sense(s.other, false).unwrap();
    s.body.set_face_sense(s.patch, false).unwrap();
    assert!(is_before(&s.body, s.ordered, s.patch) && is_before(&s.body, s.other, s.patch));
    let found = s.body.validate(tolerance()).unwrap_err();
    assert_eq!(found.fault, Fault::LoopTooThin);
    let outers = [outer_of(&s.body, s.ordered), outer_of(&s.body, s.other)];
    assert!(
        matches!(found.entity, Entity::Loop(l) if outers.contains(&l)),
        "{found:?}"
    );
    assert_eq!(Some(found), first_fault(&s.body));
}

/// On one face, a fault on the outer loop beats a fault on a hole, whichever
/// kinds the two faults are, and a hole's fault is found when the outer loop
/// is fine. Four bodies, each against the independent restatement
/// (`first_fault`) and against the exact entity.
#[test]
fn on_one_face_the_outer_loop_comes_before_a_hole() {
    // (a) outer thin, hole wrong: the outer loop's `LoopTooThin`.
    let mut a = holed(&thin_outer(), &slot_ring_clockwise());
    a.body.set_face_sense(a.other, false).unwrap();
    let found = a.body.validate(tolerance()).unwrap_err();
    assert_eq!(found.fault, Fault::LoopTooThin);
    assert_ne!(found.entity, Entity::Loop(a.hole));
    assert_eq!(Some(found), first_fault(&a.body));

    // (b) outer wrong, hole thin: the outer loop's `WrongLoopWinding`. The
    // sense of `ordered` is flipped, so its outer loop (anticlockwise) is
    // wrong and its hole (as the ring's other side) is wrong too; the
    // ring is the thin lens so the hole would be `LoopTooThin`; and
    // `other` is set right so nothing before `ordered` is wrong.
    let mut b = holed(&big_square(), &thin_outer());
    b.body.set_face_sense(b.other, false).unwrap();
    b.body.set_face_sense(b.ordered, false).unwrap();
    assert_eq!(
        b.body.validate(tolerance()),
        fault(Fault::WrongLoopWinding, outer_of(&b.body, b.ordered))
    );
    assert_eq!(b.body.validate(tolerance()).err(), first_fault(&b.body));

    // (c) outer fine, hole thin: the hole's `LoopTooThin`, exactly.
    let mut c = holed(&big_square(), &thin_outer());
    c.body.set_face_sense(c.other, false).unwrap();
    assert_eq!(
        c.body.validate(tolerance()),
        fault(Fault::LoopTooThin, c.hole)
    );
    assert_eq!(c.body.validate(tolerance()).err(), first_fault(&c.body));

    // (d) outer fine, hole wrong: the hole's `WrongLoopWinding`, exactly.
    let mut d = holed(&big_square(), &slot_ring_clockwise());
    d.body.set_face_sense(d.other, false).unwrap();
    assert_eq!(
        d.body.validate(tolerance()),
        fault(Fault::WrongLoopWinding, d.hole)
    );
    assert_eq!(d.body.validate(tolerance()).err(), first_fault(&d.body));
}

/// `LoopTooThin` is `validate`'s verdict on an area, never the structure
/// check's: on every thin body here `validate_structure` passes and
/// `validate` refuses.
#[test]
fn validate_structure_never_returns_too_thin() {
    for (name, shape, surely_thin, _) in shapes() {
        let s = build(&shape(surely_thin));
        assert_eq!(s.body.validate_structure(tolerance()), Ok(()), "{name}");
        assert!(
            matches!(
                s.body.validate(tolerance()),
                Err(ValidationError {
                    fault: Fault::LoopTooThin,
                    ..
                })
            ),
            "{name}"
        );
    }
    let mut s = holed(&big_square(), &thin_outer());
    s.body.set_face_sense(s.other, false).unwrap();
    assert_eq!(s.body.validate_structure(tolerance()), Ok(()));
    assert_eq!(
        s.body.validate(tolerance()),
        fault(Fault::LoopTooThin, s.hole)
    );
}

// ---------------------------------------------------------------------------
// Row 2: loops that are skipped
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

/// Row 2: the slot with one straight side unrecorded is skipped, `Ok(None)`
/// from `loop_area`, although it also has arcs; `validate` passes whatever
/// the senses, since nothing is judged. (Both senses `true`: one face would
/// be wrong if it were judged.) Same for a thin cap with an unrecorded
/// chord: it would be `LoopTooThin` if it were judged.
#[test]
fn a_loop_with_an_unrecorded_pcurve_is_skipped() {
    for cells in [slot_ring(), cap(1e-12)] {
        let mut ps = pieces(&cells);
        let (from, to) = (ps[0].from, ps[0].to);
        ps[0].pcurve = Arc::new(Unrecorded { a: from, b: to });
        let s = scene(&ps);
        for face in [s.ordered, s.other] {
            assert_eq!(s.body.loop_area(outer_of(&s.body, face)), Ok(None));
        }
        assert_eq!(s.body.validate(tolerance()), Ok(()));
    }
}

/// The walk comes before the classification: a loop that would be skipped
/// still reports a p-curve whose end cannot be evaluated.
#[test]
fn a_skipped_loop_is_still_walked() {
    let (a, b) = (uv(0., 0.), uv(1., 0.));
    let unrecorded = Arc::new(Unrecorded { a: b, b: a });
    let s = scene(&[
        piece_with(huge_arc(true), a, b),
        piece_with(unrecorded, b, a),
    ]);
    for face in [s.ordered, s.other] {
        let bound = outer_of(&s.body, face);
        let expected = expected_walk_fault(&s.body, bound).expect("a fault");
        assert_eq!(s.body.loop_area(bound), Err(expected));
    }
    assert_eq!(
        s.body.validate(tolerance()).unwrap_err().fault,
        Fault::NonFinitePosition
    );
}

/// Row 2 in parts 2-4 ONLY: a `NurbsCurve2` p-curve makes the loop skipped.
/// Part 5 deletes this test (splines are judged then: `winding_splines.rs`)
/// and logs the removal in docs/test-changes.md. The slot with its left half
/// circle as a degree-1 spline through its two ends (any spline will do: only
/// the type matters here).
#[test]
fn until_part_5_a_loop_with_a_spline_pcurve_is_skipped() {
    let mut ps = pieces(&slot_ring());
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
// Display
// ---------------------------------------------------------------------------

/// `Fault::LoopTooThin`'s `Display` follows the entity text, as every
/// fault's does: the entity, a colon, then the reason.
#[test]
fn the_too_thin_fault_says_why() {
    let s = build_raw(&cap(1e-12));
    let error = s.body.validate(tolerance()).unwrap_err();
    assert_eq!(error.fault, Fault::LoopTooThin);
    let Entity::Loop(bound) = error.entity else {
        panic!("{error:?}");
    };
    let text = error.to_string();
    assert_eq!(
        text,
        format!(
            "{:?}: encloses too little area to judge its winding",
            Entity::Loop(bound)
        )
    );
    assert!(text.starts_with("Loop("), "{text}");
    // Not the text of the fault for an area of exactly zero.
    let degenerate = ValidationError {
        fault: Fault::DegenerateLoop,
        entity: error.entity,
    };
    assert_ne!(text, degenerate.to_string());
    // It is an error like the others.
    let _: &dyn std::error::Error = &error;
}

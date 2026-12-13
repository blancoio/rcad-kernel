//! The thresholds of rows 7 to 9 (a ruling, a circle and an ellipse on a
//! cone), each at, just under and just over, and the order in which the cone's
//! rows decide.
//!
//! - Rise of a ruling (row 7) and facing of a circle (row 8): exact zero,
//!   `== 0.0`, so `-0.0` is zero and the least float of either sign is not.
//! - Which end of a ruling gives `u`: the end with the larger off-axis
//!   length; `==` takes the start (`end > start` is the test for the end).
//!   Its off-axis vector is turned half a turn where `r(v) < 0` there.
//! - A ruling is on the axis iff `tolerance.is_zero(|w|)`, which is
//!   `|w| < linear` (strict) at both ends; `|w| == linear` is off the axis.
//!
//! The helpers are this file's own.

use geometry::{
    Circle, ClosedFormPcurve, Cone, Curve, Ellipse, Frame, GeometryError, Line, ParameterRange,
    PcurveError, Point2, Point3, Surface, Vector2, Vector3, closed_form_pcurve,
};
use numeric::Tolerance;
use std::f64::consts::PI;

/// The least positive `f64`, 5e-324.
const LEAST: f64 = f64::from_bits(1);

/// 2^-52, the float spacing at 1.
const EPS: f64 = f64::EPSILON;

/// `on_angle_grid(pi / 2)` from exact rationals, and
/// `on_angle_grid(pi)`: the f64 nearest pi is exactly half a step off the grid
/// and rounds away from zero.
const GRID_QUARTER_TURN: f64 = 1.5707963267948983;
const GRID_HALF_TURN: f64 = 3.1415926535897967;

fn tol() -> Tolerance {
    Tolerance::default()
}

/// The default tolerance with another linear one.
fn linear(length: f64) -> Tolerance {
    Tolerance::new(length, tol().angular()).unwrap()
}

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

fn frame(origin: [f64; 3], axis: [f64; 3], x_hint: [f64; 3]) -> Frame {
    let v = |a: [f64; 3]| Vector3::new(a[0], a[1], a[2]);
    Frame::new(
        Point3::new(origin[0], origin[1], origin[2]),
        v(axis),
        v(x_hint),
        tol(),
    )
    .unwrap()
}

fn world() -> Frame {
    frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
}

/// A cone with tan(half angle) = 3/4 whose rulings run along (3, 0, 4) / 5.
/// Its radius and angle are read only for the sign of `r(v)`; its domains
/// are not read.
fn cone(f: Frame, radius: f64) -> Cone {
    Cone::new(
        f,
        radius,
        0.75_f64.atan(),
        ParameterRange::FULL_TURN,
        range(0.0, 8.0),
        tol(),
    )
    .unwrap()
}

fn line(origin: [f64; 3], direction: [f64; 3], domain: ParameterRange) -> Line {
    let (o, d) = (origin, direction);
    let (o, d) = (
        Point3::new(o[0], o[1], o[2]),
        Vector3::new(d[0], d[1], d[2]),
    );
    Line::new(o, d, domain, tol()).unwrap()
}

fn circle(f: Frame) -> Circle {
    Circle::new(f, 2.0, ParameterRange::FULL_TURN, tol()).unwrap()
}

fn ellipse(f: Frame) -> Ellipse {
    Ellipse::new(f, 2.0, 1.0, ParameterRange::FULL_TURN, tol()).unwrap()
}

fn solve(curve: &dyn Curve, surface: &dyn Surface) -> Result<ClosedFormPcurve, PcurveError> {
    closed_form_pcurve(curve, surface, tol())
}

fn solve_at(
    curve: &dyn Curve,
    surface: &dyn Surface,
    tolerance: Tolerance,
) -> Result<ClosedFormPcurve, PcurveError> {
    closed_form_pcurve(curve, surface, tolerance)
}

fn line2(r: Result<ClosedFormPcurve, PcurveError>) -> geometry::Line2 {
    match r {
        Ok(ClosedFormPcurve::Line(l)) => l,
        other => panic!("expected a Line2, got {other:?}"),
    }
}

/// Axes square to the cone's z axis (facing exactly 0), with the signs of zero
/// that make every product `-0.0` in the last two.
const SQUARE_AXES: [([f64; 3], [f64; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]),
    ([1.0, 0.0, -0.0], [0.0, 1.0, 0.0]),
    ([-1.0, -0.0, -0.0], [0.0, 1.0, 0.0]),
];

// --- Row 7: `CannotLie` iff the rise `d . c.z == 0.0` ---------------------------
//
// at: +-0.0; just over: the least float of either sign, reached as a unit
// direction's z component. The least rise keeps the ruling off the axis here
// (its ends are 2 and 3 from it), so the rise is the only thing decided.

#[test]
fn a_line_with_no_rise_cannot_lie_on_the_cone() {
    let k = cone(world(), 2.0);
    for d in [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, -0.0],
        [0.0, -1.0, 0.0],
        [-1.0, -0.0, -0.0],
        [1.0, 1.0, 0.0],
    ] {
        let l = line([2.0, 0.0, 3.0], d, range(0.0, 1.0));
        assert_eq!(solve(&l, &k), Err(PcurveError::CannotLie), "{d:?}");
    }
}

#[test]
fn the_least_rise_of_either_sign_is_accepted_with_its_sign() {
    let k = cone(world(), 2.0);
    for z in [LEAST, -LEAST] {
        let l = line([2.0, 0.0, 0.0], [1.0, 0.0, z], range(0.0, 1.0));
        assert_eq!(l.direction().z, z, "z = {z:e}");
        let found = line2(solve(&l, &k));
        assert_eq!(found.velocity(), Vector2::new(0.0, z), "z = {z:e}");
        // Ends (2, 0, 0) and (3, 0, z): the farther is at angle 0; height 0.
        assert_eq!(found.origin(), Point2::new(0.0, 0.0), "z = {z:e}");
    }
}

#[test]
fn the_rise_is_measured_along_the_cones_own_axis() {
    let k = cone(frame([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]), 2.0);
    let up = line([2.0, 0.0, 0.0], [1.0, 0.0, LEAST], range(0.0, 1.0));
    assert_eq!(line2(solve(&up, &k)).velocity(), Vector2::new(0.0, -LEAST));
}

// Step 4 of the order in `errors.rs`: the rise is tested before the ends are
// evaluated. This line starts at x = 1.7e308 and runs along x for 1e308:
// its end overflows on evaluation, but it has no rise, so the answer is
// `CannotLie`, not `Overflow`.
#[test]
fn the_rise_is_tested_before_the_ends_are_evaluated() {
    let k = cone(world(), 2.0);
    let l = line([1.7e308, 0.0, 0.0], [1.0, 0.0, 0.0], range(0.0, 1e308));
    assert!(l.evaluate(1e308).is_err());
    assert_eq!(solve(&l, &k), Err(PcurveError::CannotLie));
}

// --- Row 7: which end gives `u` ------------------------------------------------
//
// The ruling runs through the apex (the cone's origin, R = 0) along
// (-3, 0, 4) / 5, which is (-0.6, 0, 0.8) in f64. The line's origin is the
// apex, so it has no angle of its own; the angle comes from an end:
//   t = -5 gives (3, 0, -4)    (0.6 * 5 rounds to 3 exactly), on the lower
//          nappe, where r(-4) = -3: the point at angle pi;
//   t = +5 gives (-3, 0, 4), on the upper nappe, r(4) = 3: angle pi.
// A ruling has one `u`, so both ends give pi. The code takes the end farther
// from the axis, the start on a tie (`end > start` is the test for the end),
// and turns its off-axis vector half a turn where `r(v) < 0` there. Each case
// below picks a different end on a different nappe, so each checks that turn:
//   the tie picks the start, on the lower nappe (turned);
//   [-5, 5.next_up()] makes the end one float longer (`0.6 * 5.000000000000001`
//   rounds to 3.0000000000000004): the end, on the upper nappe (not turned);
//   [-(5.next_up()), 5] makes the start the longer: lower nappe (turned).
// The same line run the other way swaps the nappes of start and end. Which
// end is picked cannot change `u` on a ruling that lies on the cone; it
// would only on a line off the cone, which the function does not take.
// Each domain's end points are asserted first, so a different rounding shows
// there.

const REACHED: f64 = 3.0000000000000004;

fn through_the_apex(direction: [f64; 3], domain: ParameterRange) -> Line {
    line([0.0; 3], direction, domain)
}

#[test]
fn on_a_tie_between_the_ends_the_start_gives_the_angle() {
    let k = cone(world(), 0.0);
    let l = through_the_apex([-3.0, 0.0, 4.0], range(-5.0, 5.0));
    assert_eq!(l.evaluate(-5.0).unwrap(), Point3::new(3.0, 0.0, -4.0));
    assert_eq!(l.evaluate(5.0).unwrap(), Point3::new(-3.0, 0.0, 4.0));
    let found = line2(solve(&l, &k));
    // The start, on the lower nappe, turned half a turn.
    assert_eq!(found.origin(), Point2::new(PI, 0.0));
    assert_eq!(found.velocity(), Vector2::new(0.0, 0.8));

    // The same tie run the other way: the start is on the upper nappe.
    let m = through_the_apex([3.0, 0.0, -4.0], range(-5.0, 5.0));
    assert_eq!(m.evaluate(-5.0).unwrap(), Point3::new(-3.0, 0.0, 4.0));
    let found = line2(solve(&m, &k));
    assert_eq!(found.origin(), Point2::new(PI, 0.0));
    assert_eq!(found.velocity(), Vector2::new(0.0, -0.8));
}

#[test]
fn an_end_one_float_longer_than_the_start_gives_the_angle() {
    let k = cone(world(), 0.0);
    let t1 = 5.0_f64.next_up();
    // The end, on the upper nappe, as it is.
    let l = through_the_apex([-3.0, 0.0, 4.0], range(-5.0, t1));
    assert_eq!(l.evaluate(t1).unwrap().x, -REACHED);
    assert_eq!(REACHED, 3.0_f64.next_up());
    assert_eq!(line2(solve(&l, &k)).origin(), Point2::new(PI, 0.0));

    // The end, on the lower nappe, turned half a turn.
    let m = through_the_apex([3.0, 0.0, -4.0], range(-5.0, t1));
    assert_eq!(m.evaluate(t1).unwrap().x, REACHED);
    assert!(m.evaluate(t1).unwrap().z < 0.0);
    assert_eq!(line2(solve(&m, &k)).origin(), Point2::new(PI, 0.0));
}

#[test]
fn a_start_one_float_longer_than_the_end_keeps_the_start() {
    let k = cone(world(), 0.0);
    let t0 = -(5.0_f64.next_up());
    // The start, on the lower nappe, turned half a turn.
    let l = through_the_apex([-3.0, 0.0, 4.0], range(t0, 5.0));
    assert_eq!(l.evaluate(t0).unwrap().x, REACHED);
    assert_eq!(l.evaluate(5.0).unwrap().x, -3.0);
    assert_eq!(line2(solve(&l, &k)).origin(), Point2::new(PI, 0.0));
}

// --- Row 7: on the axis, `|w| < linear` at both ends --------------------------------
//
// The ruling (3, 0, 0) + t * (EPS, 0, 1) for t in [0, 2] has off-axis lengths
// A = 3 at the start and B = 3 + 2^-51 = 3.next_up() at the end (the direction
// is (2^-52, 0, 1) to the bit, and 3 + 2 * 2^-52 is exact). `is_zero` is
// `|w| < linear`:
//   linear = B.next_up(): A < linear and B < linear, both under: `CannotLie`
//   linear = B          : B < B is false, the end is off the axis: accepted
//   linear = A          : neither end under: accepted
//   linear = A.next_down(): accepted
fn near_the_axis() -> Line {
    line([3.0, 0.0, 0.0], [EPS, 0.0, 1.0], range(0.0, 2.0))
}

#[test]
fn a_ruling_is_on_the_axis_only_if_both_ends_are_strictly_under_the_tolerance() {
    let k = cone(world(), 2.0);
    let l = near_the_axis();
    let (a, b) = (3.0_f64, 3.0_f64.next_up());
    assert_eq!(l.direction(), Vector3::new(EPS, 0.0, 1.0));
    assert_eq!(l.evaluate(0.0).unwrap().x, a);
    assert_eq!(l.evaluate(2.0).unwrap().x, b);

    assert_eq!(
        solve_at(&l, &k, linear(b.next_up())),
        Err(PcurveError::CannotLie)
    );
    for length in [b, a, a.next_down()] {
        let found = line2(solve_at(&l, &k, linear(length)));
        assert_eq!(found.origin(), Point2::new(0.0, 0.0), "{length:e}");
        assert_eq!(found.velocity(), Vector2::new(0.0, 1.0), "{length:e}");
    }
}

// The same rule at the default tolerance (linear 1e-5), with both ends at the
// same distance from the axis: a ruling parallel to the axis.
#[test]
fn the_default_tolerance_is_a_strict_threshold_on_the_distance() {
    let k = cone(world(), 2.0);
    let axis_parallel = |offset: f64| line([offset, 0.0, 0.0], [0.0, 0.0, 1.0], range(0.0, 1.0));
    let limit = tol().linear();
    assert_eq!(
        solve(&axis_parallel(limit.next_down()), &k),
        Err(PcurveError::CannotLie)
    );
    for offset in [limit, limit.next_up(), 1e-3] {
        let found = line2(solve(&axis_parallel(offset), &k));
        assert_eq!(found.origin(), Point2::new(0.0, 0.0), "{offset:e}");
        assert_eq!(found.velocity(), Vector2::new(0.0, 1.0), "{offset:e}");
    }
    // The cone's own axis: zero distance at both ends.
    assert_eq!(solve(&axis_parallel(0.0), &k), Err(PcurveError::CannotLie));
    assert_eq!(solve(&axis_parallel(-0.0), &k), Err(PcurveError::CannotLie));
}

// One end on the axis is enough for a ruling: through the apex the start is on
// it (|w| = 0) and the other end is 3 away.
#[test]
fn a_ruling_from_the_apex_is_not_on_the_axis() {
    let k = cone(world(), 0.0);
    let l = through_the_apex([-3.0, 0.0, 4.0], range(0.0, 5.0));
    assert_eq!(line2(solve(&l, &k)).origin(), Point2::new(PI, 0.0));
}

// --- Row 7: evaluation errors (step 4, after the rise test) ---------------

// The end overflows: 1.7e308 + 0.7071e308 is over f64::MAX.
#[test]
fn a_ruling_whose_end_overflows_is_a_geometry_error() {
    let k = cone(world(), 2.0);
    let l = line([1.7e308, 0.0, 0.0], [1.0, 0.0, 1.0], range(0.0, 1e308));
    assert_eq!(l.evaluate(1e308), Err(GeometryError::Overflow));
    assert_eq!(
        solve(&l, &k),
        Err(PcurveError::Geometry(GeometryError::Overflow))
    );
}

// Both ends are evaluated: here the start overflows (the parameter is
// negative and the direction's x too).
#[test]
fn a_ruling_whose_start_overflows_is_a_geometry_error() {
    let k = cone(world(), 2.0);
    let l = line([1.7e308, 0.0, 0.0], [-1.0, 0.0, 1.0], range(-1e308, 0.0));
    assert_eq!(l.evaluate(-1e308), Err(GeometryError::Overflow));
    assert_eq!(
        solve(&l, &k),
        Err(PcurveError::Geometry(GeometryError::Overflow))
    );
}

// An evaluation failure is reported before the on-axis test: the ruling runs
// along the axis (off-axis length 0 at every point it reaches), but its end
// overflows, so it is `Overflow` and not `CannotLie`.
#[test]
fn an_evaluation_failure_comes_before_the_on_axis_test() {
    let k = cone(world(), 2.0);
    let l = line([0.0, 0.0, 1.7e308], [0.0, 0.0, 1.0], range(0.0, 1e308));
    assert_eq!(
        solve(&l, &k),
        Err(PcurveError::Geometry(GeometryError::Overflow))
    );
    let fits = line([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], range(0.0, 1.0));
    assert_eq!(solve(&fits, &k), Err(PcurveError::CannotLie));
}

// --- Row 8: `CannotLie` iff `facing == 0.0`; velocity is exactly +-1.0 ----------

#[test]
fn a_circle_square_to_the_axis_cannot_lie_whatever_the_sign_of_zero() {
    let k = cone(world(), 2.0);
    for (axis, hint) in SQUARE_AXES {
        let ring = circle(frame([0.0; 3], axis, hint));
        assert_eq!(solve(&ring, &k), Err(PcurveError::CannotLie), "{axis:?}");
    }
}

// Axis (1, 0, z), hint (0, 1, 0): x = (0, 1, 0) at angle pi/2 (grid value
// above), centre at the origin so the height is 0. Where the circle sits is
// not checked (the curve is taken to lie on the cone); the sign of `facing`
// alone gives +1 or -1, and nothing is compared with the angular tolerance.
#[test]
fn the_least_facing_of_either_sign_runs_with_or_against_u() {
    let k = cone(world(), 2.0);
    for (z, u_velocity) in [(LEAST, 1.0), (-LEAST, -1.0), (1e-12, 1.0), (-1e-12, -1.0)] {
        let ring = circle(frame([0.0; 3], [1.0, 0.0, z], [0.0, 1.0, 0.0]));
        assert_eq!(ring.frame().z_axis().z, z, "z = {z:e}");
        let found = line2(solve(&ring, &k));
        assert_eq!(found.velocity(), Vector2::new(u_velocity, 0.0), "z = {z:e}");
        assert_eq!(
            found.origin(),
            Point2::new(GRID_QUARTER_TURN, 0.0),
            "z = {z:e}"
        );
    }
}

#[test]
fn facing_is_measured_against_the_cones_own_axis() {
    let k = cone(frame([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]), 2.0);
    for (z, u_velocity) in [(LEAST, -1.0), (-LEAST, 1.0)] {
        let ring = circle(frame([0.0; 3], [1.0, 0.0, z], [0.0, 1.0, 0.0]));
        let found = line2(solve(&ring, &k));
        assert_eq!(found.velocity(), Vector2::new(u_velocity, 0.0), "z = {z:e}");
    }
}

// As on a cylinder: an x axis along -x is exactly pi, a tie on the grid, and
// takes the step above.
#[test]
fn a_start_at_pi_takes_the_step_above() {
    let k = cone(world(), 2.0);
    let ring = circle(frame([0.0; 3], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]));
    let found = line2(solve(&ring, &k));
    assert_eq!(found.origin().u, GRID_HALF_TURN);
    assert!(found.origin().u > PI);
}

// --- Row 9, and the order of decision ------------------------------------------------

// An ellipse has no closed form on a cone, decided before any position: one
// edge-on to the axis and one with an overflowing offset are `NoClosedForm`.
#[test]
fn an_ellipse_edge_on_to_the_axis_has_no_closed_form_not_cannot_lie() {
    let k = cone(world(), 2.0);
    for (axis, hint) in SQUARE_AXES {
        let oval = ellipse(frame([0.0; 3], axis, hint));
        assert_eq!(solve(&oval, &k), Err(PcurveError::NoClosedForm), "{axis:?}");
    }
    assert_eq!(solve(&ellipse(world()), &k), Err(PcurveError::NoClosedForm));
}

// BIG = 1.7e308: the cone is at (-BIG, 0, 0), the curve at (BIG, 0, 0): the
// offset overflows to infinity (and its other components to NaN), so the
// image's origin is not finite and `Line2::new` refuses it with
// `NonFinitePoint`, its first check. A wrong position is decided first.
const BIG: f64 = 1.7e308;

fn far_cone() -> Cone {
    cone(
        frame([-BIG, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        2.0,
    )
}

fn far_frame(axis: [f64; 3], x_hint: [f64; 3]) -> Frame {
    frame([BIG, 0.0, 0.0], axis, x_hint)
}

#[test]
fn an_overflowing_offset_in_a_valid_position_is_the_constructors_error() {
    let k = far_cone();
    let non_finite = Err(PcurveError::Geometry(GeometryError::NonFinitePoint));
    let ruling = line([BIG, 0.0, 0.0], [0.0, 0.0, 1.0], range(0.0, 1.0));
    assert_eq!(solve(&ruling, &k), non_finite);
    let level = circle(far_frame([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    assert_eq!(solve(&level, &k), non_finite);
}

#[test]
fn a_wrong_position_is_reported_before_a_constructor_failure() {
    let k = far_cone();
    let round = line([BIG, 0.0, 0.0], [1.0, 0.0, 0.0], range(0.0, 1.0));
    assert_eq!(solve(&round, &k), Err(PcurveError::CannotLie));
    let square = circle(far_frame([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
    assert_eq!(solve(&square, &k), Err(PcurveError::CannotLie));
}

#[test]
fn an_ellipse_with_an_overflowing_offset_is_still_no_closed_form() {
    let oval = ellipse(far_frame([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    assert_eq!(solve(&oval, &far_cone()), Err(PcurveError::NoClosedForm));
}

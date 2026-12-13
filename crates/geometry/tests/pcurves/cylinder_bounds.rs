//! The thresholds of rows 4 to 6 (a line, a circle and an ellipse on a
//! cylinder), each at, just under and just over, and the order in which the
//! cylinder's rows decide. Exact zero throughout: the rise of
//! a line (`d . c.z == 0.0`) and a circle's facing (`facing == 0.0`) are `==`
//! tests, so `-0.0` is zero and the least float of either sign is not.
//!
//! The helpers are this file's own.

use geometry::{
    Circle, ClosedFormPcurve, Curve, Cylinder, Ellipse, Frame, GeometryError, Line, ParameterRange,
    PcurveError, Point2, Point3, Surface, Vector2, Vector3, closed_form_pcurve,
};
use numeric::Tolerance;
use std::f64::consts::PI;

/// The least positive `f64`, 5e-324.
const LEAST: f64 = f64::from_bits(1);

/// `on_angle_grid(pi / 2)`, from exact rationals: pi/2
/// is three quarters of a step off the grid.
const GRID_QUARTER_TURN: f64 = 1.5707963267948983;

/// `on_angle_grid(pi)`: the f64 nearest pi is exactly half a step off the
/// grid (a tie), and rounds away from zero to pi + G/2.
const GRID_HALF_TURN: f64 = 3.1415926535897967;

fn tol() -> Tolerance {
    Tolerance::default()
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

/// The domain of a cylinder is not read, so any will do.
fn cylinder(f: Frame) -> Cylinder {
    Cylinder::new(
        f,
        2.0,
        ParameterRange::FULL_TURN,
        range(-100.0, 100.0),
        tol(),
    )
    .unwrap()
}

fn line(origin: [f64; 3], direction: [f64; 3]) -> Line {
    let (o, d) = (origin, direction);
    let (o, d) = (
        Point3::new(o[0], o[1], o[2]),
        Vector3::new(d[0], d[1], d[2]),
    );
    Line::new(o, d, range(0.0, 1.0), tol()).unwrap()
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

fn line2(r: Result<ClosedFormPcurve, PcurveError>) -> geometry::Line2 {
    match r {
        Ok(ClosedFormPcurve::Line(l)) => l,
        other => panic!("expected a Line2, got {other:?}"),
    }
}

/// Axes square to the cylinder's z axis (facing exactly 0), with the signs of
/// zero that make every product `-0.0` in the last two.
const SQUARE_AXES: [([f64; 3], [f64; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]),
    ([1.0, 0.0, -0.0], [0.0, 1.0, 0.0]),
    ([-1.0, -0.0, -0.0], [0.0, 1.0, 0.0]),
];

// --- Row 4: `CannotLie` iff the rise `d . c.z == 0.0` ---------------------------
//
// at: +-0.0 (every direction square to the axis, with either zero);
// just over: the least float of either sign, which is reached as a unit
// direction's z component (normalizing (1, 0, LEAST) leaves it).

#[test]
fn a_line_round_the_cylinder_has_no_rise_and_cannot_lie() {
    let c = cylinder(world());
    for d in [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, -0.0],
        [0.0, -1.0, 0.0],
        [-1.0, -0.0, -0.0],
        [1.0, 1.0, 0.0],
    ] {
        let l = line([2.0, 0.0, 3.0], d);
        assert_eq!(solve(&l, &c), Err(PcurveError::CannotLie), "{d:?}");
    }
}

#[test]
fn the_least_rise_of_either_sign_is_accepted_with_its_sign() {
    let c = cylinder(world());
    for z in [LEAST, -LEAST] {
        let l = line([2.0, 0.0, 0.0], [1.0, 0.0, z]);
        assert_eq!(l.direction().z, z, "z = {z:e}");
        let found = line2(solve(&l, &c));
        assert_eq!(found.velocity(), Vector2::new(0.0, z), "z = {z:e}");
        // The line's own origin gives (u, v): angle 0, height 0.
        assert_eq!(found.origin(), Point2::new(0.0, 0.0), "z = {z:e}");
    }
}

// The rise is the dot product with the cylinder's own axis: turned over, the
// least upward line is the least downward rise.
#[test]
fn the_rise_is_measured_along_the_cylinders_own_axis() {
    let c = cylinder(frame([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]));
    let up = line([2.0, 0.0, 0.0], [1.0, 0.0, LEAST]);
    assert_eq!(line2(solve(&up, &c)).velocity(), Vector2::new(0.0, -LEAST));
    let level = line([2.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert_eq!(solve(&level, &c), Err(PcurveError::CannotLie));
}

// --- Row 5: `CannotLie` iff `facing == 0.0`; velocity is exactly +-1.0 ---------

#[test]
fn a_circle_square_to_the_axis_cannot_lie_whatever_the_sign_of_zero() {
    let c = cylinder(world());
    for (axis, hint) in SQUARE_AXES {
        let ring = circle(frame([0.0; 3], axis, hint));
        assert_eq!(solve(&ring, &c), Err(PcurveError::CannotLie), "{axis:?}");
    }
}

// The circle's axis is (1, 0, z): x = (0, 1, 0) at angle pi/2 (grid value
// above), centre at the origin so v = 0. The velocity along u is +1 for the
// least positive facing and -1 for the least negative; nothing is compared
// with the angular tolerance (1e-12 rad off square is the same).
#[test]
fn the_least_facing_of_either_sign_runs_with_or_against_u() {
    let c = cylinder(world());
    for (z, u_velocity) in [(LEAST, 1.0), (-LEAST, -1.0), (1e-12, 1.0), (-1e-12, -1.0)] {
        let ring = circle(frame([0.0; 3], [1.0, 0.0, z], [0.0, 1.0, 0.0]));
        assert_eq!(ring.frame().z_axis().z, z, "z = {z:e}");
        let found = line2(solve(&ring, &c));
        assert_eq!(found.velocity(), Vector2::new(u_velocity, 0.0), "z = {z:e}");
        assert_eq!(
            found.origin(),
            Point2::new(GRID_QUARTER_TURN, 0.0),
            "z = {z:e}"
        );
    }
}

#[test]
fn facing_is_measured_against_the_cylinders_own_axis() {
    let c = cylinder(frame([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]));
    for (z, u_velocity) in [(LEAST, -1.0), (-LEAST, 1.0)] {
        let ring = circle(frame([0.0; 3], [1.0, 0.0, z], [0.0, 1.0, 0.0]));
        let found = line2(solve(&ring, &c));
        assert_eq!(found.velocity(), Vector2::new(u_velocity, 0.0), "z = {z:e}");
    }
}

// The start angle sits on the grid, and the tie matters: a circle whose x axis
// lies along -x has angle exactly pi, which is half a step off the grid and
// rounds away from zero (the same number as `on_angle_grid(PI)`, derived in
// grid.rs). Not PI itself, and not the step below it.
#[test]
fn a_start_at_pi_takes_the_step_above() {
    let c = cylinder(world());
    let ring = circle(frame([0.0; 3], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]));
    assert_eq!(ring.frame().x_axis(), Vector3::new(-1.0, 0.0, 0.0));
    let found = line2(solve(&ring, &c));
    assert_eq!(found.origin().u, GRID_HALF_TURN);
    assert!(found.origin().u > PI);
    assert_eq!(found.velocity(), Vector2::new(1.0, 0.0));
}

// --- Row 6, and the order of decision ------------------------------------------------
//
// An ellipse has no closed form on a cylinder (step 3 of the order in
// `errors.rs`): decided before any position is read, so one edge-on to the
// axis (facing exactly 0, which on a circle is `CannotLie`) and one with an
// overflowing offset are both `NoClosedForm`.

#[test]
fn an_ellipse_edge_on_to_the_axis_has_no_closed_form_not_cannot_lie() {
    let c = cylinder(world());
    for (axis, hint) in SQUARE_AXES {
        let oval = ellipse(frame([0.0; 3], axis, hint));
        assert_eq!(solve(&oval, &c), Err(PcurveError::NoClosedForm), "{axis:?}");
    }
    let level = ellipse(world());
    assert_eq!(solve(&level, &c), Err(PcurveError::NoClosedForm));
}

// BIG = 1.7e308: the cylinder is at (-BIG, 0, 0), the curve at (BIG, 0, 0):
// the offset is 3.4e308, which overflows to infinity, so the image's origin is
// not finite (angle NaN, height NaN) and `Line2::new` refuses it with
// `NonFinitePoint`, its first check.
const BIG: f64 = 1.7e308;

fn far_cylinder() -> Cylinder {
    cylinder(frame([-BIG, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]))
}

fn far_frame(axis: [f64; 3], x_hint: [f64; 3]) -> Frame {
    frame([BIG, 0.0, 0.0], axis, x_hint)
}

#[test]
fn an_overflowing_offset_in_a_valid_position_is_the_constructors_error() {
    let c = far_cylinder();
    let rising = line([BIG, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let non_finite = Err(PcurveError::Geometry(GeometryError::NonFinitePoint));
    assert_eq!(solve(&rising, &c), non_finite);
    let level = circle(far_frame([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    assert_eq!(solve(&level, &c), non_finite);
}

#[test]
fn a_wrong_position_is_reported_before_a_constructor_failure() {
    let c = far_cylinder();
    let round = line([BIG, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert_eq!(solve(&round, &c), Err(PcurveError::CannotLie));
    let square = circle(far_frame([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
    assert_eq!(solve(&square, &c), Err(PcurveError::CannotLie));
}

#[test]
fn an_ellipse_with_an_overflowing_offset_is_still_no_closed_form() {
    let c = far_cylinder();
    let oval = ellipse(far_frame([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    assert_eq!(solve(&oval, &c), Err(PcurveError::NoClosedForm));
}

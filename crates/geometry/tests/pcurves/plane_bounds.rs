//! The thresholds of rows 1 to 3 (a line, a circle and an ellipse on a plane),
//! each at, just under and just over. Not transitive and not tolerance-based:
//! rows 1 and 2 are moved code and test exact zero; only row 3's `Ellipse2`
//! uses the angular tolerance.
//!
//! The helpers are this file's own. Frames are built from a unit axis and a
//! hint, so a circle's `z` component is the float written in the case.

use geometry::{
    ClosedFormPcurve, Curve, Curve2, Ellipse, Ellipse2, Frame, GeometryError, Line, ParameterRange,
    PcurveError, Plane, Point2, Point3, Vector2, Vector3, Winding, closed_form_pcurve,
};
use numeric::Tolerance;

/// The least positive `f64`, 5e-324.
const LEAST: f64 = f64::from_bits(1);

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

fn plane(f: Frame) -> Plane {
    Plane::new(f, range(-100.0, 100.0), range(-100.0, 100.0), tol()).unwrap()
}

fn line(origin: [f64; 3], direction: [f64; 3]) -> Line {
    let (o, d) = (origin, direction);
    Line::new(
        Point3::new(o[0], o[1], o[2]),
        Vector3::new(d[0], d[1], d[2]),
        range(0.0, 1.0),
        tol(),
    )
    .unwrap()
}

fn circle(axis: [f64; 3], x_hint: [f64; 3], radius: f64) -> geometry::Circle {
    let f = frame([0.0; 3], axis, x_hint);
    geometry::Circle::new(f, radius, ParameterRange::FULL_TURN, tol()).unwrap()
}

fn ellipse(axis: [f64; 3], x_hint: [f64; 3], rx: f64, ry: f64) -> Ellipse {
    let f = frame([0.0; 3], axis, x_hint);
    Ellipse::new(f, rx, ry, ParameterRange::FULL_TURN, tol()).unwrap()
}

fn solve(curve: &dyn Curve, surface: &Plane) -> Result<ClosedFormPcurve, PcurveError> {
    closed_form_pcurve(curve, surface, tol())
}

fn line2(r: Result<ClosedFormPcurve, PcurveError>) -> geometry::Line2 {
    match r {
        Ok(ClosedFormPcurve::Line(l)) => l,
        other => panic!("expected a Line2, got {other:?}"),
    }
}

fn circle2(r: Result<ClosedFormPcurve, PcurveError>) -> geometry::Circle2 {
    match r {
        Ok(ClosedFormPcurve::Circle(c)) => c,
        other => panic!("expected a Circle2, got {other:?}"),
    }
}

fn ellipse2(r: Result<ClosedFormPcurve, PcurveError>) -> Ellipse2 {
    match r {
        Ok(ClosedFormPcurve::Ellipse(e)) => e,
        other => panic!("expected an Ellipse2, got {other:?}"),
    }
}

/// Axes square to the model z axis, as a plane sees them: facing is a sum of
/// products that are all zero, and the last two carry the sign of a zero.
/// Each comes with a hint that is not parallel to it.
const SQUARE_AXES: [([f64; 3], [f64; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]),
    // z is -0.0: facing = 0 + 0 + (-0.0 * 1) = 0.0, equal to zero.
    ([1.0, 0.0, -0.0], [0.0, 1.0, 0.0]),
    // every product is -0.0 except the first: -1 * 0 = -0.0, -0.0 * 0, -0.0 * 1.
    ([-1.0, -0.0, -0.0], [0.0, 1.0, 0.0]),
];

// --- Row 1: `CannotLie` iff the velocity `== Vector2::ZERO` -----------------
//
// The test is `==` on a pair of floats, so `-0.0` is zero, and the least
// nonzero is not. Nothing is compared with a tolerance: a line one part in
// 1e300 off the normal is not "along it" here (import's distance check meets
// it later).

#[test]
fn a_line_along_the_normal_has_zero_velocity_and_cannot_lie() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    for origin in [[0.0; 3], [5.0, -6.0, 7.0]] {
        // Line::new normalizes the direction; the zero components stay zero.
        for d in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0, 250.0]] {
            let l = line(origin, d);
            assert_eq!(
                solve(&l, &p),
                Err(PcurveError::CannotLie),
                "{origin:?} {d:?}"
            );
        }
    }
}

#[test]
fn a_negative_zero_component_is_still_zero() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    for d in [
        [-0.0, -0.0, 1.0],
        [0.0, -0.0, 1.0],
        [-0.0, 0.0, -1.0],
        [-0.0, -0.0, -1.0],
    ] {
        let l = line([0.0; 3], d);
        // The components really are zero of either sign after normalizing.
        assert!(l.direction().x == 0.0 && l.direction().y == 0.0, "{d:?}");
        assert_eq!(solve(&l, &p), Err(PcurveError::CannotLie), "{d:?}");
    }
}

#[test]
fn the_least_in_plane_component_is_accepted() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    // (direction, expected velocity): the plane's x and y are the model's.
    let cases = [
        ([LEAST, 0.0, 1.0], Vector2::new(LEAST, 0.0)),
        ([-LEAST, 0.0, 1.0], Vector2::new(-LEAST, 0.0)),
        ([0.0, LEAST, 1.0], Vector2::new(0.0, LEAST)),
        ([0.0, -LEAST, -1.0], Vector2::new(0.0, -LEAST)),
        ([LEAST, -LEAST, 1.0], Vector2::new(LEAST, -LEAST)),
    ];
    for (d, velocity) in cases {
        let l = line([0.0; 3], d);
        // Normalizing (LEAST, 0, 1) divides by 1: nothing is lost.
        let scale = d[2].abs();
        let kept = Vector3::new(d[0] / scale, d[1] / scale, d[2] / scale);
        assert_eq!(l.direction(), kept, "{d:?}");
        let found = line2(solve(&l, &p));
        assert_eq!(found.velocity(), velocity, "{d:?}");
        assert_eq!(found.origin(), Point2::new(0.0, 0.0), "{d:?}");
        assert_eq!(found.domain(), l.domain(), "{d:?}");
    }
}

// The plane's own axes decide which float is read: a plane turned over has
// y = z cross x = (0, -1, 0), so a line leaning towards +y has velocity -LEAST.
#[test]
fn the_least_component_is_read_along_the_planes_own_axes() {
    let f = frame([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]);
    assert_eq!(f.y_axis(), Vector3::new(0.0, -1.0, 0.0));
    let p = plane(f);
    let l = line([0.0; 3], [0.0, LEAST, 1.0]);
    assert_eq!(line2(solve(&l, &p)).velocity(), Vector2::new(0.0, -LEAST));
    let along = line([0.0; 3], [0.0, 0.0, 1.0]);
    assert_eq!(solve(&along, &p), Err(PcurveError::CannotLie));
}

// --- Row 2: `CannotLie` iff `facing == 0.0`; `facing > 0.0` is CCW ----------
//
// facing = circle z . plane z. The least float of either sign is a circle's
// axis (1, 0, +-LEAST), which Frame keeps to the bit (the oracle checks that
// normalizing leaves it). Nothing is compared with the angular tolerance:
// an axis 1e-12 rad off square (under the default 1e-11) is accepted too.

#[test]
fn a_circle_square_to_the_plane_cannot_lie_whatever_the_sign_of_zero() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    for (axis, hint) in SQUARE_AXES {
        let c = circle(axis, hint, 2.0);
        assert_eq!(solve(&c, &p), Err(PcurveError::CannotLie), "{axis:?}");
    }
}

#[test]
fn the_least_positive_facing_is_anticlockwise_and_the_least_negative_clockwise() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    for (z, winding) in [
        (LEAST, Winding::CounterClockwise),
        (-LEAST, Winding::Clockwise),
        // Far over the least float, and over the angular tolerance's scale:
        // still decided by the sign alone.
        (1e-12, Winding::CounterClockwise),
        (-1e-12, Winding::Clockwise),
    ] {
        let c = circle([1.0, 0.0, z], [0.0, 1.0, 0.0], 2.0);
        assert_eq!(c.frame().z_axis().z, z, "z = {z:e}");
        let found = circle2(solve(&c, &p));
        assert_eq!(found.winding(), winding, "z = {z:e}");
        assert_eq!(found.centre(), Point2::new(0.0, 0.0), "z = {z:e}");
        // The circle's x axis is (0, 1, 0): it starts at (0, r).
        assert_eq!(found.start(), Vector2::new(0.0, 2.0), "z = {z:e}");
    }
}

// The sign is that of the dot product with the plane's z, not of the circle's
// own axis: the same circles on a plane turned over wind the other way.
#[test]
fn facing_is_measured_against_the_planes_own_axis() {
    let f = frame([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]);
    let p = plane(f);
    for (z, winding) in [
        (LEAST, Winding::Clockwise),
        (-LEAST, Winding::CounterClockwise),
    ] {
        let c = circle([1.0, 0.0, z], [0.0, 1.0, 0.0], 2.0);
        let found = circle2(solve(&c, &p));
        assert_eq!(found.winding(), winding, "z = {z:e}");
        // This plane's y axis is (0, -1, 0), so the circle's x axis (0, 1, 0)
        // is at -y: start (0, -r).
        assert_eq!(found.start(), Vector2::new(0.0, -2.0), "z = {z:e}");
    }
    let square = circle([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 2.0);
    assert_eq!(solve(&square, &p), Err(PcurveError::CannotLie));
}

// --- Row 3: the same facing threshold; the images' quarter turn gives the
// winding. `Ellipse2` keeps start and quarter as given, and the turn is the
// sign of `start.u * quarter.v - start.v * quarter.u`. ----------------------

#[test]
fn an_ellipse_square_to_the_plane_cannot_lie_whatever_the_sign_of_zero() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    for (axis, hint) in SQUARE_AXES {
        let e = ellipse(axis, hint, 2.0, 1.0);
        assert_eq!(solve(&e, &p), Err(PcurveError::CannotLie), "{axis:?}");
    }
}

// Axis (1, 0, z), hint (0, 1, 0): x = (0, 1, 0), y = z cross x = (-z, 0, 1).
// With rx = 2 and ry = 1 the images are start (0, 2) and quarter (-z, 0), and
// start x quarter = 2z. `Ellipse2::new` scales before it normalizes, so even
// the least quarter is accepted (the angle between the images is pi/2).
#[test]
fn the_least_facing_of_either_sign_gives_an_ellipse_that_turns_by_its_sign() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    for z in [LEAST, -LEAST, 1e-12, -1e-12] {
        let e = ellipse([1.0, 0.0, z], [0.0, 1.0, 0.0], 2.0, 1.0);
        let found = ellipse2(solve(&e, &p));
        assert_eq!(found.start(), Vector2::new(0.0, 2.0), "z = {z:e}");
        assert_eq!(found.quarter(), Vector2::new(-z, 0.0), "z = {z:e}");
        let (s, q) = (found.start(), found.quarter());
        let turn = s.u * q.v - s.v * q.u;
        assert_eq!(turn > 0.0, z > 0.0, "z = {z:e}");
        assert_eq!(turn < 0.0, z < 0.0, "z = {z:e}");
    }
}

// --- Row 3: the parallel-axes threshold of `Ellipse2` ------------------------
//
// `Ellipse2::new` refuses iff the angle between the unit images, by
// `atan2(cross, dot)`, is strictly under the angular tolerance from 0 or pi
// (`<`, not `<=`): exactly the tolerance is accepted. The ellipse below has
// axis (0, 1, d) and hint (1, 0, 1) with d = 1e-9, so both images tilt by
// about d in opposite senses and the angle is about 2e-9 rad.
// The test reads the angle from the
// returned images by the constructor's own definition and makes it the
// angular tolerance:
//   tolerance == angle            -> accepted (`<` is false)
//   tolerance == angle.next_up()  -> the angle is one float under: refused
//   tolerance == angle.next_down()-> the angle is one float over: accepted
// and each answer is compared with `Ellipse2::new` called on the same images,
// so it shows the tolerance reaches the constructor unchanged.

fn at(angular: f64) -> Tolerance {
    Tolerance::new(tol().linear(), angular).unwrap()
}

fn unit_angle(e: &Ellipse2) -> f64 {
    let s = e.start().normalized().unwrap();
    let q = e.quarter().normalized().unwrap();
    (s.u * q.v - s.v * q.u).atan2(s.u * q.u + s.v * q.v)
}

fn direct(e: &Ellipse2, tolerance: Tolerance) -> Result<Ellipse2, GeometryError> {
    Ellipse2::new(e.centre(), e.start(), e.quarter(), e.domain(), tolerance)
}

#[test]
fn the_parallel_axes_threshold_is_the_angular_tolerance_with_equal_accepted() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    let e = ellipse([0.0, 1.0, 1e-9], [1.0, 0.0, 1.0], 2.0, 1.0);
    let found = ellipse2(solve(&e, &p));
    let angle = unit_angle(&found);
    assert!(angle > 1e-10 && angle < 1e-8, "angle {angle:e}");
    for angular in [angle, angle.next_down()] {
        let got = closed_form_pcurve(&e, &p, at(angular));
        assert_eq!(got, Ok(ClosedFormPcurve::Ellipse(found)), "{angular:e}");
        assert_eq!(direct(&found, at(angular)), Ok(found), "{angular:e}");
    }
    let refused = Err(PcurveError::Geometry(GeometryError::ParallelAxes));
    assert_eq!(closed_form_pcurve(&e, &p, at(angle.next_up())), refused);
    assert_eq!(
        direct(&found, at(angle.next_up())),
        Err(GeometryError::ParallelAxes)
    );
}

// The same rule on the far side: axes that point nearly opposite are parallel
// too. The ellipse has axis (0, -1, d), hint (1, 0, 1): the images are about
// (1, d) and (-1, d) scaled, so the angle is pi - 2d. `is_parallel` measures
// `|angle - pi|`, which is exact (the two are within a factor of two), so the
// same three tolerances apply to it. Facing is d > 0, so the position is fine.
#[test]
fn the_antiparallel_side_of_the_threshold_has_the_same_rule() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    let e = ellipse([0.0, -1.0, 1e-9], [1.0, 0.0, 1.0], 2.0, 1.0);
    let found = ellipse2(solve(&e, &p));
    let off = (unit_angle(&found) - std::f64::consts::PI).abs();
    assert!(off > 1e-10 && off < 1e-8, "distance from pi {off:e}");
    for angular in [off, off.next_down()] {
        let got = closed_form_pcurve(&e, &p, at(angular));
        assert_eq!(got, Ok(ClosedFormPcurve::Ellipse(found)), "{angular:e}");
        assert_eq!(direct(&found, at(angular)), Ok(found), "{angular:e}");
    }
    let refused = Err(PcurveError::Geometry(GeometryError::ParallelAxes));
    assert_eq!(closed_form_pcurve(&e, &p, at(off.next_up())), refused);
    assert_eq!(
        direct(&found, at(off.next_up())),
        Err(GeometryError::ParallelAxes)
    );
}

// The linear tolerance is not read by any plane row: a huge one changes
// nothing, however it is compared with the shapes' sizes.
#[test]
fn only_the_angular_tolerance_matters_on_a_plane() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    let e = ellipse([0.0, 1.0, 1e-9], [1.0, 0.0, 1.0], 2.0, 1.0);
    let wide = Tolerance::new(1e3, tol().angular()).unwrap();
    assert_eq!(closed_form_pcurve(&e, &p, wide), solve(&e, &p));
    let l = line([0.0; 3], [0.0, 0.0, 1.0]);
    assert_eq!(
        closed_form_pcurve(&l, &p, wide),
        Err(PcurveError::CannotLie)
    );
}

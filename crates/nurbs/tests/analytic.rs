//! Circles and lines as splines.
//!
//! The oracles are the circle and the line themselves: distances from the
//! centre and the plane, and the analytic point at the mapped angle.

mod arcs;

use arcs::{EPS, angle_size, arc, samples, standard_arcs, tilted};
use geometry::{
    Circle, Curve, CurveDerivatives, Frame, Line, ParameterRange, Point3, Side, Vector3,
};
use numeric::Tolerance;
use nurbs::{AngleMap, MAX_KNOT, NurbsCurve, NurbsError};
use shape_checks::check_curve;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

const ORIGIN: Point3 = Point3::new(0.0, 0.0, 0.0);
const X: Vector3 = Vector3::new(1.0, 0.0, 0.0);
const Z: Vector3 = Vector3::new(0.0, 0.0, 1.0);

fn frame(origin: Point3, z: Vector3, x: Vector3) -> Frame {
    Frame::new(origin, z, x, Tolerance::default()).unwrap()
}

/// The radius and how far the centre is from the model's origin: the scale
/// of the rounding in a point of the circle.
fn size(circle: &Circle) -> f64 {
    circle.radius() + (circle.frame().origin() - ORIGIN).length()
}

fn line(origin: Point3, start: f64, end: f64) -> Line {
    let domain = ParameterRange::new(start, end).unwrap();
    let direction = Vector3::new(1.0, -2.0, 0.5);
    Line::new(origin, direction, domain, Tolerance::default()).unwrap()
}

#[track_caller]
fn assert_within(actual: f64, limit: f64, what: &str) {
    assert!(actual <= limit, "{what}: {actual:e}, allowed {limit:e}");
}

#[test]
fn a_full_circle_is_the_textbook_one() {
    let circle = arc(frame(ORIGIN, Z, X), 1.0, 0.0, TAU);
    let curve = NurbsCurve::from_circle(&circle).unwrap();
    assert_eq!(curve.degree(), 2);
    let (q1, q2, q3) = (FRAC_PI_2, PI, 3.0 * FRAC_PI_2);
    assert_eq!(
        curve.knots().as_slice(),
        [0.0, 0.0, 0.0, q1, q1, q2, q2, q3, q3, TAU, TAU, TAU]
    );
    let expected = [
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (-1.0, 0.0),
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
        (1.0, 0.0),
    ];
    assert_eq!(curve.control_points().len(), 9);
    for (p, (x, y)) in curve.control_points().iter().zip(expected) {
        let off = (*p - Point3::new(x, y, 0.0)).length();
        assert_within(off, 4.0 * EPS, "control point");
    }
    assert_eq!(curve.weights().len(), 9);
    for (i, w) in curve.weights().iter().enumerate() {
        if i % 2 == 0 {
            assert_eq!(*w, 1.0);
        } else {
            assert_within((w - FRAC_1_SQRT_2).abs(), EPS, "weight");
        }
    }
}

#[test]
fn a_quarter_circle_is_one_arc() {
    let circle = arc(frame(ORIGIN, Z, X), 1.0, 0.0, FRAC_PI_2);
    let curve = NurbsCurve::from_circle(&circle).unwrap();
    let q = FRAC_PI_2;
    assert_eq!(curve.knots().as_slice(), [0.0, 0.0, 0.0, q, q, q]);
    assert_eq!(curve.control_points().len(), 3);
    for (p, (x, y)) in curve
        .control_points()
        .iter()
        .zip([(1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
    {
        let off = (*p - Point3::new(x, y, 0.0)).length();
        assert_within(off, 4.0 * EPS, "control point");
    }
}

#[test]
fn every_point_is_on_the_circle_and_in_its_plane() {
    for circle in standard_arcs() {
        let curve = NurbsCurve::from_circle(&circle).unwrap();
        let limit = 8.0 * EPS * size(&circle);
        for t in samples(circle.domain()) {
            let arm = curve.point_at(t).unwrap() - circle.frame().origin();
            let off = (arm.length() - circle.radius()).abs();
            assert_within(off, limit, "radius");
            let height = arm.dot(circle.frame().z_axis()).abs();
            assert_within(height, limit, "height");
        }
    }
}

#[test]
fn the_point_at_t_is_the_circles_at_the_mapped_angle() {
    for circle in standard_arcs() {
        let curve = NurbsCurve::from_circle(&circle).unwrap();
        let map = AngleMap::from_circle(&circle);
        let domain = circle.domain();
        // The second term is the spacing of the angles themselves.
        let limit = 8.0 * EPS * (size(&circle) + circle.radius() * angle_size(domain));
        for t in samples(domain) {
            let expected = circle.evaluate(map.angle_at(t).unwrap()).unwrap();
            let off = (curve.point_at(t).unwrap() - expected).length();
            assert_within(off, limit, "point");
        }
    }
}

#[test]
fn joins_domain_and_breaks_are_exact() {
    for circle in standard_arcs() {
        let curve = NurbsCurve::from_circle(&circle).unwrap();
        let map = AngleMap::from_circle(&circle);
        let joins = map.joins();
        for &join in joins {
            assert_eq!(
                curve.point_at(join).unwrap(),
                circle.evaluate(join).unwrap()
            );
        }
        assert_eq!(curve.domain(), circle.domain());
        assert_eq!(curve.breaks(), joins[1..joins.len() - 1]);
    }
}

/// The speed, and the part of the second derivative along the curve.
fn speed_and_push(d: &CurveDerivatives) -> (f64, f64) {
    let (first, second) = (d.get(1).unwrap(), d.get(2).unwrap());
    let speed = first.length();
    (speed, second.dot(first) / speed)
}

#[test]
fn the_angle_is_once_differentiable_at_a_join_and_no_more() {
    // Four arcs over 5.8 rad. The curve's speed is R times the slope of the
    // angle map, and the part of C'' along it is R times the map's second
    // derivative.
    let radius = 3.0;
    let circle = arc(tilted(Point3::new(1.0, 2.0, 3.0)), radius, 0.2, 6.0);
    let curve = NurbsCurve::from_circle(&circle).unwrap();
    let h: f64 = 5.8 / 8.0;
    let speed = radius * h.sin() / h;
    let jump = radius * h.sin() * (1.0 - h.cos()) / (h * h);
    assert_eq!(curve.breaks().len(), 3);
    for at in curve.breaks() {
        for (side, push) in [(Side::Before, -jump), (Side::After, jump)] {
            let d = curve.derivatives_from(at, 2, side).unwrap();
            let (s, p) = speed_and_push(&d);
            assert_within((s - speed).abs(), 1e-13 * radius, "speed");
            assert_within((p - push).abs(), 1e-13 * radius, "second derivative");
        }
    }
}

#[test]
fn circles_meet_the_curve_contract() {
    for (radius, start, length) in [
        (1.0, 0.0, TAU),
        (1e-3, 0.2, 2.0),
        (1e4, -1.0, 1.0),
        (10.0, -3.0, 3.0 * FRAC_PI_2 + 0.1),
        (50.0, 8185.0, TAU),
    ] {
        let centre = Point3::new(radius, 0.0, 0.0);
        let circle = arc(tilted(centre), radius, start, start + length);
        check_curve(&NurbsCurve::from_circle(&circle).unwrap(), 6, radius);
    }
}

#[test]
fn a_line_keeps_its_points_at_the_same_parameters() {
    for origin in [Point3::new(0.0, 2.0, 3.0), Point3::new(1e6, 2.0, 3.0)] {
        for (s, e) in [(0.0, 10.0), (3.0, 3.1), (-MAX_KNOT, MAX_KNOT)] {
            let line = line(origin, s, e);
            let curve = NurbsCurve::from_line(&line).unwrap();
            assert_eq!(curve.degree(), 1);
            assert_eq!(curve.knots().as_slice(), [s, s, e, e]);
            assert_eq!(curve.weights(), [1.0, 1.0]);
            assert!(curve.breaks().is_empty());
            let reach = (origin - ORIGIN).length() + s.abs().max(e.abs());
            for u in samples(line.domain()) {
                let off = (curve.point_at(u).unwrap() - line.evaluate(u).unwrap()).length();
                assert_within(off, 4.0 * EPS * reach, "point");
            }
        }
    }
    let curve = NurbsCurve::from_line(&line(Point3::new(0.0, 2.0, 3.0), 0.0, 10.0)).unwrap();
    check_curve(&curve, 6, 1e-9);
}

#[test]
fn a_lines_domain_reaches_the_largest_knot_and_no_further() {
    let convert = |s, e| NurbsCurve::from_line(&line(ORIGIN, s, e));
    for max in [MAX_KNOT.next_down(), MAX_KNOT] {
        assert!(convert(0.0, max).is_ok());
        assert!(convert(-max, 0.0).is_ok());
    }
    let value = MAX_KNOT.next_up();
    assert_eq!(
        convert(0.0, value),
        Err(NurbsError::KnotOutOfRange { index: 2, value })
    );
    assert_eq!(
        convert(-value, 0.0),
        Err(NurbsError::KnotOutOfRange {
            index: 0,
            value: -value
        })
    );
}

#[test]
fn a_point_too_large_for_an_f64_is_an_overflow() {
    // The corners lie along the model's axes, sqrt(2) radii out.
    let turned = frame(ORIGIN, Z, Vector3::new(1.0, 1.0, 0.0));
    let fits = arc(turned, f64::MAX / 1.5, 0.0, TAU);
    assert!(NurbsCurve::from_circle(&fits).is_ok());
    let circle = arc(turned, f64::MAX / 1.2, 0.0, TAU);
    for &join in AngleMap::from_circle(&circle).joins() {
        assert!(circle.evaluate(join).is_ok());
    }
    assert_eq!(NurbsCurve::from_circle(&circle), Err(NurbsError::Overflow));

    // An end of the arc itself.
    let far = frame(Point3::new(f64::MAX, 0.0, 0.0), Z, X);
    let circle = arc(far, f64::MAX / 2.0, 0.0, 1.0);
    assert_eq!(NurbsCurve::from_circle(&circle), Err(NurbsError::Overflow));
}

#[test]
fn a_line_at_the_largest_coordinates_converts() {
    // `f64::MAX` is only passed by a step of half its last place, 2^970, and
    // a line's knots stop at 2^20. So the end is always finite here, and the
    // largest coordinates convert.
    let domain = ParameterRange::new(0.0, MAX_KNOT).unwrap();
    let origin = Point3::new(f64::MAX, 0.0, 0.0);
    let line = Line::new(origin, X, domain, Tolerance::default()).unwrap();
    let curve = NurbsCurve::from_line(&line).unwrap();
    assert_eq!(curve.point_at(MAX_KNOT), Ok(origin));
}

#[test]
fn a_very_short_arc_at_the_largest_angle() {
    let max = ParameterRange::MAX_ANGLE;
    let radius = 1e8;
    let circle = arc(tilted(ORIGIN), radius, max.next_down(), max);
    let curve = NurbsCurve::from_circle(&circle).unwrap();
    let points = curve.control_points();
    assert_eq!(points.len(), 3);
    assert_eq!(points[0], circle.evaluate(max.next_down()).unwrap());
    assert_eq!(points[2], circle.evaluate(max).unwrap());
    // The corner is out by R (1 / cos h - 1), which is nothing for this h.
    for p in points {
        let off = ((*p - ORIGIN).length() - radius).abs();
        assert_within(off, 8.0 * EPS * radius, "radius");
    }
}

#[test]
fn the_same_shape_gives_the_same_spline() {
    for circle in standard_arcs() {
        assert_eq!(
            NurbsCurve::from_circle(&circle),
            NurbsCurve::from_circle(&circle)
        );
    }
}

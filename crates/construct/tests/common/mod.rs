//! Shared by the extrusion tests.
#![allow(dead_code)]

use construct::{ExtrudedSurface, Extrusion};
use geometry::{Circle, Curve, Cylinder, Frame, ParameterRange, Plane, Point3, Vector3};
use numeric::Tolerance;
use nurbs::NurbsSurface;

pub const EPS: f64 = f64::EPSILON;

pub fn tolerance() -> Tolerance {
    Tolerance::default()
}

pub fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

pub fn v(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3::new(x, y, z)
}

pub fn frame(origin: Point3, z: Vector3, x: Vector3) -> Frame {
    Frame::new(origin, z, x, tolerance()).unwrap()
}

pub fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

pub fn circle(frame: Frame, radius: f64, domain: ParameterRange) -> Circle {
    Circle::new(frame, radius, domain, tolerance()).unwrap()
}

pub fn next_down(x: f64) -> f64 {
    f64::from_bits(x.to_bits() - 1)
}

pub fn next_up(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1)
}

#[track_caller]
pub fn plane(extrusion: &Extrusion) -> &Plane {
    match &extrusion.surface {
        ExtrudedSurface::Plane(plane) => plane,
        other => panic!("expected a Plane, got {other:?}"),
    }
}

#[track_caller]
pub fn cylinder(extrusion: &Extrusion) -> &Cylinder {
    match &extrusion.surface {
        ExtrudedSurface::Cylinder(cylinder) => cylinder,
        other => panic!("expected a Cylinder, got {other:?}"),
    }
}

#[track_caller]
pub fn spline(extrusion: &Extrusion) -> &NurbsSurface {
    match &extrusion.surface {
        ExtrudedSurface::Spline(surface) => surface,
        other => panic!("expected a spline surface, got {other:?}"),
    }
}

#[track_caller]
pub fn assert_vector(actual: Vector3, expected: [f64; 3], error: f64, what: &str) {
    for (a, e) in [actual.x, actual.y, actual.z].into_iter().zip(expected) {
        assert!(
            (a - e).abs() <= error,
            "{what}: {actual:?} is not {expected:?} within {error:e}"
        );
    }
}

#[track_caller]
pub fn assert_point(actual: Point3, expected: [f64; 3], error: f64, what: &str) {
    assert_vector(
        Vector3::new(actual.x, actual.y, actual.z),
        expected,
        error,
        what,
    );
}

#[track_caller]
pub fn assert_near(actual: f64, expected: f64, error: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= error,
        "{what}: {actual:e} is not {expected:e} within {error:e}"
    );
}

/// `n + 1` values from `start` to `end`, both included.
pub fn spaced(start: f64, end: f64, n: usize) -> Vec<f64> {
    (0..=n)
        .map(|i| {
            if i == n {
                end
            } else {
                start + (end - start) * i as f64 / n as f64
            }
        })
        .collect()
}

/// The point at `t` of `profile`, pushed `s` along the unit vector `e`.
pub fn pushed(profile: &dyn Curve, t: f64, e: Vector3, s: f64) -> Point3 {
    profile.evaluate(t).unwrap() + e * s
}

/// `Some(distance)` of `p`, a point of a circle's extrusion along the unit
/// vector `e`, from the circle. Sliding `p` back along `e` onto the circle's
/// plane must land on the circle: `|q - centre| = radius`, `(q - centre).z = 0`.
/// The result is the larger of the two violations.
pub fn off_extruded_circle(point: Point3, circle: &Circle, e: Vector3) -> f64 {
    let z = circle.frame().z_axis();
    let o = circle.frame().origin();
    let height = (point - o).dot(z);
    let q = point - e * (height / e.dot(z));
    let radial = (q - o).length();
    (radial - circle.radius()).abs().max((q - o).dot(z).abs())
}

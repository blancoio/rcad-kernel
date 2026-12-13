//! What `closed_form_pcurve` says when it has no answer, and the order in
//! which it decides, in steps: (1) curve kind, (2) surface kind, (3) the
//! pair, (4) the position (`CannotLie`), (5) the p-curve's constructor.
//! This part covers the plane and shapes the table does not name; the
//! cylinder's and cone's cases are in `cylinder_bounds.rs` and
//! `cone_bounds.rs`, with their rows.
//!
//! The helpers are this file's own.

use geometry::{
    BoundingBox, Circle, Circle2, ClosedFormPcurve, Curve, CurveDerivatives, Ellipse, Ellipse2,
    Frame, GeometryError, Line, Line2, ParameterRange, PcurveError, Plane, Point2, Point3, Surface,
    SurfaceDerivatives, Vector2, Vector3, Winding, closed_form_pcurve,
};
use numeric::Tolerance;
use std::any::Any;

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
    let (o, d) = (
        Point3::new(o[0], o[1], o[2]),
        Vector3::new(d[0], d[1], d[2]),
    );
    Line::new(o, d, range(0.0, 1.0), tol()).unwrap()
}

fn circle(f: Frame, radius: f64) -> Circle {
    Circle::new(f, radius, ParameterRange::FULL_TURN, tol()).unwrap()
}

fn ellipse(f: Frame, rx: f64, ry: f64) -> Ellipse {
    Ellipse::new(f, rx, ry, ParameterRange::FULL_TURN, tol()).unwrap()
}

fn solve(curve: &dyn Curve, surface: &dyn Surface) -> Result<ClosedFormPcurve, PcurveError> {
    closed_form_pcurve(curve, surface, tol())
}

/// A curve this crate does not know.
struct Scribble;

impl Curve for Scribble {
    fn domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }
    fn evaluate(&self, _: f64) -> Result<Point3, GeometryError> {
        Ok(Point3::new(0.0, 0.0, 0.0))
    }
    fn derivatives(&self, _: f64, _: usize) -> Result<CurveDerivatives, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A surface this crate does not know.
struct Sheet;

impl Surface for Sheet {
    fn u_domain(&self) -> ParameterRange {
        ParameterRange::FULL_TURN
    }
    fn v_domain(&self) -> ParameterRange {
        ParameterRange::FULL_TURN
    }
    fn evaluate(&self, _: f64, _: f64) -> Result<Point3, GeometryError> {
        Ok(Point3::new(0.0, 0.0, 0.0))
    }
    fn derivatives(&self, _: f64, _: f64, _: usize) -> Result<SurfaceDerivatives, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn normal(&self, _: f64, _: f64) -> Result<Vector3, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn world() -> Frame {
    frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
}

// --- Order, steps 1 and 2: kind before position ------------------------------

// Every pairing with a shape the table does not name is "no closed form": no
// panic, no guess.
#[test]
fn a_shape_the_table_does_not_name_has_no_closed_form() {
    let l = line([0.0; 3], [1.0, 0.0, 0.0]);
    let ring = circle(world(), 1.0);
    let oval = ellipse(world(), 2.0, 1.0);
    let p = plane(world());
    assert_eq!(solve(&Scribble, &p), Err(PcurveError::NoClosedForm));
    assert_eq!(solve(&Scribble, &Sheet), Err(PcurveError::NoClosedForm));
    assert_eq!(solve(&l, &Sheet), Err(PcurveError::NoClosedForm));
    assert_eq!(solve(&ring, &Sheet), Err(PcurveError::NoClosedForm));
    assert_eq!(solve(&oval, &Sheet), Err(PcurveError::NoClosedForm));
}

// Step 2 before step 4: a line along a plane's normal would be `CannotLie` on
// a plane; on a surface of a kind the table does not name it is not.
#[test]
fn an_unknown_surface_is_decided_before_the_curves_position() {
    let along_normal = line([0.0; 3], [0.0, 0.0, 1.0]);
    assert_eq!(solve(&along_normal, &Sheet), Err(PcurveError::NoClosedForm));
    let square = circle(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 1.0);
    assert_eq!(solve(&square, &Sheet), Err(PcurveError::NoClosedForm));
    let edge_on = ellipse(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 2.0, 1.0);
    assert_eq!(solve(&edge_on, &Sheet), Err(PcurveError::NoClosedForm));
}

// Step 1 before step 4, on the surface the table does name: an unknown curve
// cannot be "off" the plane, so it is "no closed form" at once, wherever the
// plane is.
#[test]
fn an_unknown_curve_is_decided_before_any_position() {
    let p = plane(world());
    assert_eq!(solve(&Scribble, &p), Err(PcurveError::NoClosedForm));
    let tilted = plane(frame([10.0, -20.0, 30.0], [1.0, 2.0, 3.0], [1.0, 0.0, 0.0]));
    assert_eq!(solve(&Scribble, &tilted), Err(PcurveError::NoClosedForm));
}

// The two reasons are different values, and a plane tells them apart: a curve
// the table does not know is "no closed form"; an ellipse square to the plane
// is "cannot lie".
#[test]
fn the_two_reasons_are_told_apart() {
    let p = plane(world());
    let square = ellipse(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 2.0, 1.0);
    assert_eq!(solve(&Scribble, &p), Err(PcurveError::NoClosedForm));
    assert_eq!(solve(&square, &p), Err(PcurveError::CannotLie));
    assert_ne!(PcurveError::NoClosedForm, PcurveError::CannotLie);
}

// --- Order, steps 4 and 5: a wrong position before a constructor failure -----
//
// BIG = 1.7e308: the plane is at (-BIG, 0, 0) and the curve at (BIG, 0, 0), so
// their offset is 3.4e308, which overflows to infinity; its y component
// (inf * 0) is NaN. The image's origin or centre is then not finite, and
// `Line2::new`, `Circle2::new` and `Ellipse2::new` each refuse it with
// `NonFinitePoint`, their first check.

const BIG: f64 = 1.7e308;

fn far_plane() -> Plane {
    plane(frame([-BIG, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]))
}

fn far_frame(axis: [f64; 3], x_hint: [f64; 3]) -> Frame {
    frame([BIG, 0.0, 0.0], axis, x_hint)
}

const NON_FINITE: Result<ClosedFormPcurve, PcurveError> =
    Err(PcurveError::Geometry(GeometryError::NonFinitePoint));

// The constructors' own answers for the same image, called directly: the
// offset (inf, NaN) is what `closed_form_pcurve` hands them.
#[test]
fn the_constructors_refuse_the_overflowing_image_with_non_finite_point() {
    let at = Point2::new(f64::INFINITY, f64::NAN);
    let d = range(0.0, 1.0);
    let line = Line2::new(at, Vector2::new(1.0, 0.0), d);
    assert_eq!(line, Err(GeometryError::NonFinitePoint));
    let ring = Circle2::new(at, Vector2::new(1.0, 0.0), Winding::CounterClockwise, d);
    assert_eq!(ring, Err(GeometryError::NonFinitePoint));
    let oval = Ellipse2::new(at, Vector2::new(2.0, 0.0), Vector2::new(0.0, 1.0), d, tol());
    assert_eq!(oval, Err(GeometryError::NonFinitePoint));
}

// In a valid position the overflowing offset is the constructor's error.
#[test]
fn an_overflowing_offset_in_a_valid_position_is_the_constructors_error() {
    let p = far_plane();
    let along_x = line([BIG, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert_eq!(solve(&along_x, &p), NON_FINITE);
    let level = circle(far_frame([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), 1.0);
    assert_eq!(solve(&level, &p), NON_FINITE);
    let level_oval = ellipse(far_frame([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), 2.0, 1.0);
    assert_eq!(solve(&level_oval, &p), NON_FINITE);
}

// The same offsets with the position wrong: a line along the normal (velocity
// exactly zero), a circle and an ellipse square to the plane (facing exactly
// zero). Each constructor would refuse the offset, but step 4 comes first.
#[test]
fn a_wrong_position_is_reported_before_a_constructor_failure() {
    let p = far_plane();
    let along_normal = line([BIG, 0.0, 0.0], [0.0, 0.0, 1.0]);
    assert_eq!(solve(&along_normal, &p), Err(PcurveError::CannotLie));
    let square = far_frame([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert_eq!(solve(&circle(square, 1.0), &p), Err(PcurveError::CannotLie));
    assert_eq!(
        solve(&ellipse(square, 2.0, 1.0), &p),
        Err(PcurveError::CannotLie)
    );
}

// A constructor's own order (`Ellipse2::new` checks the centre before the
// angle between the axes): an ellipse whose images are parallel (axis (0, 1,
// 1e-13), well under the default angular tolerance of 1e-11) and whose offset
// overflows is `NonFinitePoint`, not `ParallelAxes`. Put at the origin, the
// same ellipse is `ParallelAxes`, so the order is what decides.
#[test]
fn a_constructor_reports_its_first_failure() {
    let axis = [0.0, 1.0, 1e-13];
    let hint = [1.0, 0.0, 1.0];
    let near_edge_on = |f: Frame| ellipse(f, 2.0, 1.0);
    let parallel = Err(PcurveError::Geometry(GeometryError::ParallelAxes));
    assert_eq!(
        solve(&near_edge_on(frame([0.0; 3], axis, hint)), &plane(world())),
        parallel
    );
    assert_eq!(
        solve(&near_edge_on(far_frame(axis, hint)), &far_plane()),
        NON_FINITE
    );
}

// --- Display and `Error` ---------------------------------------------------------

#[test]
fn the_errors_name_what_is_wrong() {
    let text = |e: PcurveError| e.to_string();
    assert!(text(PcurveError::NoClosedForm).contains("no closed form"));
    assert!(text(PcurveError::CannotLie).contains("cannot lie"));
    for inner in [
        GeometryError::ParallelAxes,
        GeometryError::NonFinitePoint,
        GeometryError::Overflow,
    ] {
        let wrapped = text(PcurveError::Geometry(inner));
        assert!(wrapped.contains(&inner.to_string()), "{wrapped}");
    }
}

// `PcurveError` is a std error and keeps the geometry error it wraps.
#[test]
fn the_error_is_a_std_error_and_carries_its_cause() {
    fn takes(_: &dyn std::error::Error) {}
    takes(&PcurveError::NoClosedForm);
    takes(&PcurveError::CannotLie);
    let g = PcurveError::Geometry(GeometryError::ParallelAxes);
    takes(&g);
    assert_eq!(g, PcurveError::Geometry(GeometryError::ParallelAxes));
    assert_ne!(g, PcurveError::Geometry(GeometryError::Overflow));
}

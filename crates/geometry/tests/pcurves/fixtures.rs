//! Shared fixtures for the p-curve tests: frames, shapes, the two oracles and
//! the helpers that read a result.
//!
//! The plain-f64 oracle (`plain_surface`, `plain_curve`) evaluates a surface
//! or a curve from its definition in ordinary `f64` arithmetic. It reads the
//! numbers a shape was built from (frame, radius, half angle, direction), and
//! shares no evaluation code with the crate.

use geometry::{
    Circle, Circle2, ClosedFormPcurve, Cone, Curve, Cylinder, Ellipse, Ellipse2, Frame, Line,
    Line2, ParameterRange, PcurveError, Plane, Point3, Surface, Vector3, closed_form_pcurve,
};
use numeric::Tolerance;

pub const FULL: ParameterRange = ParameterRange::FULL_TURN;

/// A point or a vector, as plain numbers.
pub type Xyz = [f64; 3];

pub fn tol() -> Tolerance {
    Tolerance::default()
}

pub fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

pub fn point(a: Xyz) -> Point3 {
    Point3::new(a[0], a[1], a[2])
}

pub fn vector(a: Xyz) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

pub fn frame(origin: Xyz, axis: Xyz, x_hint: Xyz) -> Frame {
    Frame::new(point(origin), vector(axis), vector(x_hint), tol()).unwrap()
}

/// Model axes at the origin.
pub fn world() -> Frame {
    frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
}

/// A frame aligned with no model axis, away from the origin.
pub fn tilted() -> Frame {
    frame([10.0, -20.0, 30.0], [1.0, 2.0, 3.0], [1.0, 0.0, 0.0])
}

/// `f` with its origin moved by `x`, `y` and `z` of its own axes, and then
/// turned by `angle` about its own z axis.
pub fn moved(f: &Frame, x: f64, y: f64, z: f64, angle: f64) -> Frame {
    let origin = f.origin() + f.x_axis() * x + f.y_axis() * y + f.z_axis() * z;
    let hint = f.x_axis() * angle.cos() + f.y_axis() * angle.sin();
    Frame::new(origin, f.z_axis(), hint, tol()).unwrap()
}

/// The frame turned over: its z axis reversed and its x axis kept, so that
/// its y axis is reversed too.
pub fn reversed(f: &Frame) -> Frame {
    Frame::new(f.origin(), f.z_axis() * -1.0, f.x_axis(), tol()).unwrap()
}

pub fn line(origin: Xyz, direction: Xyz, domain: ParameterRange) -> Line {
    Line::new(point(origin), vector(direction), domain, tol()).unwrap()
}

pub fn circle(f: Frame, radius: f64, domain: ParameterRange) -> Circle {
    Circle::new(f, radius, domain, tol()).unwrap()
}

pub fn ellipse(f: Frame, x_radius: f64, y_radius: f64, domain: ParameterRange) -> Ellipse {
    Ellipse::new(f, x_radius, y_radius, domain, tol()).unwrap()
}

/// A plane whose rectangle is large enough for any test's p-curve. The
/// function does not read a surface's domains.
pub fn plane(f: Frame) -> Plane {
    Plane::new(f, range(-100.0, 100.0), range(-100.0, 100.0), tol()).unwrap()
}

// ---- The results ---------------------------------------------------------

pub fn exact(curve: &dyn Curve, surface: &dyn Surface) -> ClosedFormPcurve {
    match closed_form_pcurve(curve, surface, tol()) {
        Ok(p) => p,
        Err(e) => panic!("expected a closed form, got {e:?}"),
    }
}

pub fn line2(p: ClosedFormPcurve) -> Line2 {
    match p {
        ClosedFormPcurve::Line(l) => l,
        other => panic!("expected a Line2, got {other:?}"),
    }
}

pub fn circle2(p: ClosedFormPcurve) -> Circle2 {
    match p {
        ClosedFormPcurve::Circle(c) => c,
        other => panic!("expected a Circle2, got {other:?}"),
    }
}

pub fn ellipse2(p: ClosedFormPcurve) -> Ellipse2 {
    match p {
        ClosedFormPcurve::Ellipse(e) => e,
        other => panic!("expected an Ellipse2, got {other:?}"),
    }
}

pub fn near(actual: f64, expected: f64, error: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= error,
        "{what}: {actual:?} vs {expected:?}"
    );
}

// ---- The plain-f64 oracle ------------------------------------------------

struct Axes {
    o: Xyz,
    x: Xyz,
    y: Xyz,
    z: Xyz,
}

fn axes(f: &Frame) -> Axes {
    let a = |p: Vector3| [p.x, p.y, p.z];
    Axes {
        o: [f.origin().x, f.origin().y, f.origin().z],
        x: a(f.x_axis()),
        y: a(f.y_axis()),
        z: a(f.z_axis()),
    }
}

/// The frame of a plane, cylinder or cone.
pub fn frame_of(surface: &dyn Surface) -> Frame {
    let any = surface.as_any();
    if let Some(s) = any.downcast_ref::<Plane>() {
        *s.frame()
    } else if let Some(s) = any.downcast_ref::<Cylinder>() {
        *s.frame()
    } else if let Some(s) = any.downcast_ref::<Cone>() {
        *s.frame()
    } else {
        panic!("not a plane, cylinder or cone")
    }
}

/// `S(u, v)` from the definitions: plane `o + u x + v y`; cylinder
/// `o + r (cos u x + sin u y) + v z`; cone the same with
/// `r = radius + v tan(half angle)`. Any `u`, in or out of a domain.
pub fn plain_surface(surface: &dyn Surface, u: f64, v: f64) -> Xyz {
    let any = surface.as_any();
    let (f, ring, planar) = if let Some(s) = any.downcast_ref::<Plane>() {
        (axes(s.frame()), 0.0, true)
    } else if let Some(s) = any.downcast_ref::<Cylinder>() {
        (axes(s.frame()), s.radius(), false)
    } else if let Some(s) = any.downcast_ref::<Cone>() {
        (
            axes(s.frame()),
            s.radius() + v * s.half_angle().tan(),
            false,
        )
    } else {
        panic!("not a plane, cylinder or cone")
    };
    std::array::from_fn(|i| {
        if planar {
            f.o[i] + u * f.x[i] + v * f.y[i]
        } else {
            f.o[i] + ring * u.cos() * f.x[i] + ring * u.sin() * f.y[i] + v * f.z[i]
        }
    })
}

/// `C(t)` from the definitions: line `a + t d`; circle
/// `o + r (cos t x + sin t y)`; ellipse `o + rx cos t x + ry sin t y`.
/// Any `t`, in or out of the domain.
pub fn plain_curve(curve: &dyn Curve, t: f64) -> Xyz {
    let any = curve.as_any();
    if let Some(l) = any.downcast_ref::<Line>() {
        let (a, d) = (l.origin(), l.direction());
        [a.x + t * d.x, a.y + t * d.y, a.z + t * d.z]
    } else if let Some(c) = any.downcast_ref::<Circle>() {
        let f = axes(c.frame());
        let r = c.radius();
        std::array::from_fn(|i| f.o[i] + r * t.cos() * f.x[i] + r * t.sin() * f.y[i])
    } else if let Some(e) = any.downcast_ref::<Ellipse>() {
        let f = axes(e.frame());
        let (rx, ry) = (e.x_radius(), e.y_radius());
        std::array::from_fn(|i| f.o[i] + rx * t.cos() * f.x[i] + ry * t.sin() * f.y[i])
    } else {
        panic!("not a line, circle or ellipse")
    }
}

fn distance(a: Xyz, b: Xyz) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

// ---- The two oracles -----------------------------------------------------

/// 33 parameters over `d`, the first and the last exactly its ends.
pub fn samples(d: ParameterRange) -> Vec<f64> {
    (0..=32)
        .map(|i| {
            if i == 32 {
                d.end()
            } else {
                d.start() + d.length() * (i as f64) / 32.0
            }
        })
        .collect()
}

/// `1e-12 * max(1, L)`, `L` the largest coordinate magnitude of the curve's
/// points at the 33 parameters and of the surface's origin.
pub fn bound(curve: &dyn Curve, surface: &dyn Surface) -> f64 {
    let mut largest = 1.0_f64;
    for t in samples(curve.domain()) {
        let p = curve.evaluate(t).unwrap();
        for c in [p.x, p.y, p.z] {
            largest = largest.max(c.abs());
        }
    }
    let o = frame_of(surface).origin();
    for c in [o.x, o.y, o.z] {
        largest = largest.max(c.abs());
    }
    1e-12 * largest
}

/// A surface of the same kind and size as `surface`, whose domains hold the
/// p-curve's image at the 33 parameters, so that `Surface::evaluate` accepts
/// it. The cone's `v` domain starts at the lowest `v` of the image (no
/// lower: a cone cannot start past its apex).
pub fn holding(surface: &dyn Surface, p: &ClosedFormPcurve) -> Box<dyn Surface> {
    let c = p.as_curve2();
    let (mut u0, mut u1, mut v0, mut v1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for t in samples(c.domain()) {
        let q = c.evaluate(t).unwrap();
        u0 = u0.min(q.u);
        u1 = u1.max(q.u);
        v0 = v0.min(q.v);
        v1 = v1.max(q.v);
    }
    let any = surface.as_any();
    // A rectangle needs a side; one turn at most for an angle.
    let angle = range(u0, u1.max(u0 + 1.0));
    if let Some(s) = any.downcast_ref::<Plane>() {
        Box::new(
            Plane::new(
                *s.frame(),
                range(u0 - 1.0, u1 + 1.0),
                range(v0 - 1.0, v1 + 1.0),
                tol(),
            )
            .unwrap(),
        )
    } else if let Some(s) = any.downcast_ref::<Cylinder>() {
        Box::new(
            Cylinder::new(
                *s.frame(),
                s.radius(),
                angle,
                range(v0 - 1.0, v1 + 1.0),
                tol(),
            )
            .unwrap(),
        )
    } else if let Some(s) = any.downcast_ref::<Cone>() {
        Box::new(
            Cone::new(
                *s.frame(),
                s.radius(),
                s.half_angle(),
                angle,
                range(v0, v1 + 1.0),
                tol(),
            )
            .unwrap(),
        )
    } else {
        panic!("not a plane, cylinder or cone")
    }
}

/// The p-curve's domain is the curve's.
pub fn assert_domain(curve: &dyn Curve, p: &ClosedFormPcurve, what: &str) {
    assert_eq!(p.as_curve2().domain(), curve.domain(), "{what}: domain");
}

/// The plan's oracle: at 33 parameters including both ends, the surface's
/// own evaluation at the p-curve's point is the curve's own evaluation, each
/// through its trait, within `bound`. The surface is rebuilt with domains
/// that hold the image.
pub fn assert_trait_path(
    curve: &dyn Curve,
    p: &ClosedFormPcurve,
    surface: &dyn Surface,
    what: &str,
) {
    let held = holding(surface, p);
    let error = bound(curve, surface);
    for t in samples(curve.domain()) {
        let q = p.as_curve2().evaluate(t).unwrap();
        let on_surface = held.evaluate(q.u, q.v).unwrap();
        let on_curve = curve.evaluate(t).unwrap();
        let miss = (on_surface - on_curve).length();
        assert!(
            miss <= error,
            "{what}: t = {t}, off by {miss:e} (bound {error:e})"
        );
    }
}

/// The second oracle: the same, with both sides from `plain_surface` and
/// `plain_curve`, which share no code with the crate and accept any `u`.
pub fn assert_plain_path(
    curve: &dyn Curve,
    p: &ClosedFormPcurve,
    surface: &dyn Surface,
    what: &str,
) {
    let error = bound(curve, surface);
    for t in samples(curve.domain()) {
        let q = p.as_curve2().evaluate(t).unwrap();
        let miss = distance(plain_surface(surface, q.u, q.v), plain_curve(curve, t));
        assert!(
            miss <= error,
            "{what}: t = {t}, off by {miss:e} (bound {error:e}, plain)"
        );
    }
}

/// Domain, then both oracles.
pub fn assert_same_path(
    curve: &dyn Curve,
    p: &ClosedFormPcurve,
    surface: &dyn Surface,
    what: &str,
) {
    assert_domain(curve, p, what);
    assert_trait_path(curve, p, surface, what);
    assert_plain_path(curve, p, surface, what);
}

// ---- Cylinders, a second tolerance, the errors ------------------------------

/// The default tolerance with another linear one.
pub fn linear(length: f64) -> Tolerance {
    Tolerance::new(length, tol().angular()).unwrap()
}

/// `f` with its origin moved by `by`, its axes as they were.
pub fn shifted(f: &Frame, by: Xyz) -> Frame {
    Frame::new(f.origin() + vector(by), f.z_axis(), f.x_axis(), tol()).unwrap()
}

pub fn exact_at(
    curve: &dyn Curve,
    surface: &dyn Surface,
    tolerance: Tolerance,
) -> ClosedFormPcurve {
    match closed_form_pcurve(curve, surface, tolerance) {
        Ok(p) => p,
        Err(e) => panic!("expected a closed form, got {e:?}"),
    }
}

pub fn failure(curve: &dyn Curve, surface: &dyn Surface) -> PcurveError {
    match closed_form_pcurve(curve, surface, tol()) {
        Ok(p) => panic!("expected no closed form, got {p:?}"),
        Err(e) => e,
    }
}

/// `x` turned into `[-pi, pi]` by whole turns.
pub fn wrap(x: f64) -> f64 {
    x - std::f64::consts::TAU * (x / std::f64::consts::TAU).round()
}

pub fn cylinder(f: Frame, radius: f64) -> Cylinder {
    Cylinder::new(f, radius, FULL, range(-100.0, 100.0), tol()).unwrap()
}

// ---- Cones ------------------------------------------------------------------

/// A cone of half angle `atan(slope)`, so that its radius at `v` is
/// `radius + v * slope`. `slope` 3/4 has sine 3/5 and cosine 4/5.
pub fn cone(f: Frame, radius: f64, slope: f64) -> Cone {
    Cone::new(f, radius, slope.atan(), FULL, range(0.0, 8.0), tol()).unwrap()
}

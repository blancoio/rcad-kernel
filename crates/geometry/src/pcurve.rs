//! The exact p-curve of a curve on a surface, where one has a closed form.

use crate::{
    Circle, Circle2, Cone, Curve, Curve2, Cylinder, Ellipse, Ellipse2, Frame, Line, Line2, Plane,
    Point2, Point3, Sphere, Surface, Torus, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// The exact p-curve of `curve` on `surface`: the curve in the surface's
/// `(u, v)` at the curve's own parameter, so that `surface(p(t))` is
/// `curve(t)` for every `t` in the curve's domain, up to rounding. The
/// p-curve's domain is the curve's. `None` if there is no closed form.
///
/// The shapes are found through [`Curve::as_any`] and [`Surface::as_any`].
/// Downcast the result through [`Curve2::as_any`] to read its parts.
///
/// | Curve on surface | P-curve |
/// |---|---|
/// | [`Line`], [`Circle`], [`Ellipse`] on a [`Plane`] | [`Line2`], [`Circle2`], [`Ellipse2`] |
/// | [`Line`] along a [`Cylinder`]'s axis | [`Line2`] along `v` |
/// | [`Circle`] about a cylinder's axis | [`Line2`] along `u` |
/// | [`Line`] on a [`Cone`] (a ruling) | [`Line2`] along `v` |
/// | [`Circle`] about a cone's axis | [`Line2`] along `u` |
/// | [`Circle`] of latitude on a [`Sphere`] | [`Line2`] along `u` |
/// | [`Circle`] through a sphere's poles (a meridian) | [`Line2`] along `v` |
/// | [`Circle`] about a [`Torus`]'s axis (a parallel) | [`Line2`] along `u` |
/// | [`Circle`] round a torus's tube (a meridian) | [`Line2`] along `v` |
///
/// - A circle on a plane turns counter-clockwise if its axis faces the
///   plane's normal (their dot product is above zero) and clockwise if
///   against it. An ellipse stays an [`Ellipse2`] even with equal radii.
/// - On a cylinder, `u` is the angle about the axis from the frame's x axis
///   and `v` the height. A ruling's `u` is in `(-π, π]`. A circle's p-curve
///   has velocity exactly `(1, 0)` if its axis faces the cylinder's and
///   `(-1, 0)` if against it, and starts on a grid of 2^-47 rad, so that the
///   p-curve of a closed circle whose domain starts on the grid spans
///   exactly one turn in `f64`, and fits a `u` domain of exactly one turn.
/// - On a cone, `u` and `v` are as on a cylinder, and a circle's p-curve is
///   made the same way. A ruling's `u` is that of the end of the line
///   farther from the axis (the start, if they are as far), since the end at
///   the apex has none. A ruling's `u` and a circle's start are in
///   `(-π, π]` before the start is put on the grid, and `+0` rather than
///   `-0`. Past the apex the cone's radius `r(v)` is negative,
///   and the formula puts a point half a turn from `u`: a circle there, or a
///   line whose far end is there, gets the `u` that matches, so the whole of
///   a line through the apex is on its p-curve.
/// - On a sphere, `u` is the longitude and `v` the latitude. A circle of
///   latitude's p-curve is made as a cylinder's circle's is, at
///   `v = atan2(h, r)` for its centre's height `h` above the sphere's centre
///   and its radius `r`, and `+0` rather than `-0`. A meridian's `u` is the
///   longitude, in `(-π, π]`, of the half of the circle that the middle of
///   its domain is on, and its `v` is `θ0 + s * t`: `s` is `1` if the circle
///   turns towards the north pole on that half and `-1` if towards the south,
///   and `θ0` is the angle of the circle's x axis from the equator on that
///   half, as `atan2` gives it, moved by the whole turns that bring the
///   middle of the domain within half a turn of the equator, and not moved
///   at all when it is there already. So a meridian whose frame is aligned
///   with the sphere's starts and ends exactly where it should, at a pole
///   included. A meridian is split at the poles first: its p-curve may pass
///   a pole by an arc of the linear tolerance, `|v| <= π/2 + linear /
///   radius` at both ends of the domain, equal accepted, and gets `None`
///   past that. Within that arc `v` is past `π/2` and the sphere refuses to
///   evaluate there. A short arc across a pole within the slack is given on
///   the half its middle is on.
/// - On a torus, `u` goes round the ring and `v` round the tube, from the
///   outermost circle. A parallel's p-curve is made as a cylinder's circle's
///   is, at `v = atan2(h, r - R)` for its centre's height `h` above the
///   torus's centre, its radius `r` and the major radius `R`, in `(-π, π]`
///   and `+0` rather than `-0`. A tube circle lies in a plane through the
///   axis, centred on the core circle, the circle of radius `R` that the
///   tube's centre follows. Its `u` is that of the plane's half that holds
///   its centre, in `(-π, π]`, and its `v` is `θ0 + s * t`: `s` is `1` if the
///   circle turns as `v` does and `-1` if against it, and `θ0` is the angle of
///   the circle's x axis from the outermost circle, in `(-π, π]` and `+0`
///   rather than `-0`, moved by the whole turns that bring the middle of the
///   domain within half a turn of `v = 0` only when it is more than half a
///   turn from it. So a closed tube circle whose frame is aligned with the
///   torus's starts and ends exactly where it should. `θ0` is not put on the
///   grid, which would move `π/2` and `π`, so a closed tube circle in a skew
///   frame spans one turn only to rounding. A torus has no pole.
///
/// `None` for a curve or surface of any other kind, for any pair outside
/// the table (an ellipse on a cylinder or a cone is a sinusoid, which is
/// fitted instead, and a line, an ellipse or any other circle on a sphere or
/// a torus is fitted too; a line cannot lie on either), for a curve exactly
/// square to the surface (a line along a plane's normal or square to a
/// cylinder's or cone's axis, a circle or ellipse whose axis is square to the
/// plane's normal or the cylinder's or cone's axis), for a line exactly on a
/// cone's axis at both ends, and when the p-curve's own constructor refuses
/// it, as [`Ellipse2::new`] does an ellipse seen nearly edge-on.
///
/// On a plane, a cylinder and a cone the tests of position are exact zeros.
/// On a sphere and a torus, where a circle has either answer, they use the
/// angular tolerance, strictly below it as [`Tolerance::is_parallel`] has it,
/// for a circle's normal `n` and radius `r`, and the surface's axis `z`:
/// - a circle of latitude or a parallel: `atan2(|n × z|, n · z)` within the
///   tolerance of `0` or `π`, by `is_parallel`;
/// - otherwise a meridian: `atan2(|n · z|, |n × z|)` below the tolerance,
///   and `atan2(|d|, r)` below it, for the offset `d` of the circle's centre
///   from the sphere's centre, or on a torus from the point at `R` from the
///   torus's centre along `±(z × n)`, the way that points to the circle's
///   centre.
///
/// The curve is taken to lie on the surface: how far it is from it is not
/// checked, so a curve off the surface gets the p-curve of its projection:
/// a tilted circle on a cylinder or a cone, which cannot lie on either,
/// gets that of the circle about the axis through its centre and start, and
/// a line on a cone that of the ruling through its far end. On a sphere a
/// circle of latitude off the axis gets that of the latitude of its centre
/// and radius, and so does a parallel on a torus. A tube circle's radius is
/// not read.
/// The surface's domains are not read, so the p-curve may leave them.
/// `tolerance` is used by [`Ellipse2::new`] and by the sphere's and the
/// torus's tests; the sphere's pole slack takes its linear value rather than
/// the one the sphere stores.
pub fn closed_form_pcurve(
    curve: &dyn Curve,
    surface: &dyn Surface,
    tolerance: Tolerance,
) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    let curve = Shape::of(curve)?;
    let surface = surface.as_any();
    if let Some(plane) = surface.downcast_ref::<Plane>() {
        on_plane(curve, plane.frame(), tolerance)
    } else if let Some(cylinder) = surface.downcast_ref::<Cylinder>() {
        on_cylinder(curve, cylinder.frame())
    } else if let Some(cone) = surface.downcast_ref::<Cone>() {
        on_cone(curve, cone)
    } else if let Some(sphere) = surface.downcast_ref::<Sphere>() {
        on_sphere(curve, sphere, tolerance)
    } else if let Some(torus) = surface.downcast_ref::<Torus>() {
        on_torus(curve, torus, tolerance)
    } else {
        None
    }
}

/// The kinds of curve that have rows.
#[derive(Clone, Copy)]
enum Shape<'a> {
    Line(&'a Line),
    Circle(&'a Circle),
    Ellipse(&'a Ellipse),
}

impl<'a> Shape<'a> {
    fn of(curve: &'a dyn Curve) -> Option<Self> {
        let any = curve.as_any();
        if let Some(line) = any.downcast_ref::<Line>() {
            Some(Self::Line(line))
        } else if let Some(circle) = any.downcast_ref::<Circle>() {
            Some(Self::Circle(circle))
        } else {
            any.downcast_ref::<Ellipse>().map(Self::Ellipse)
        }
    }
}

/// `offset` in the plane's `(u, v)`.
fn in_plane(plane: &Frame, offset: Vector3) -> Vector2 {
    Vector2::new(offset.dot(plane.x_axis()), offset.dot(plane.y_axis()))
}

fn point(plane: &Frame, position: Point3) -> Point2 {
    let offset = in_plane(plane, position - plane.origin());
    Point2::new(offset.u, offset.v)
}

fn on_plane(
    curve: Shape<'_>,
    plane: &Frame,
    tolerance: Tolerance,
) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    match curve {
        Shape::Line(line) => {
            let velocity = in_plane(plane, line.direction());
            if velocity == Vector2::ZERO {
                return None;
            }
            let origin = point(plane, line.origin());
            shared(Line2::new(origin, velocity, line.domain()).ok()?)
        }
        Shape::Circle(circle) => {
            let frame = circle.frame();
            let facing = frame.z_axis().dot(plane.z_axis());
            if facing == 0.0 {
                return None;
            }
            let winding = if facing > 0.0 {
                Winding::CounterClockwise
            } else {
                Winding::Clockwise
            };
            let start = in_plane(plane, frame.x_axis()) * circle.radius();
            let centre = point(plane, frame.origin());
            shared(Circle2::new(centre, start, winding, circle.domain()).ok()?)
        }
        Shape::Ellipse(ellipse) => {
            let frame = ellipse.frame();
            if frame.z_axis().dot(plane.z_axis()) == 0.0 {
                return None;
            }
            let start = in_plane(plane, frame.x_axis()) * ellipse.x_radius();
            let quarter = in_plane(plane, frame.y_axis()) * ellipse.y_radius();
            let centre = point(plane, frame.origin());
            let domain = ellipse.domain();
            shared(Ellipse2::new(centre, start, quarter, domain, tolerance).ok()?)
        }
    }
}

fn on_cylinder(curve: Shape<'_>, axis: &Frame) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    match curve {
        Shape::Line(line) => {
            let rise = line.direction().dot(axis.z_axis());
            if rise == 0.0 {
                return None;
            }
            let offset = line.origin() - axis.origin();
            let origin = Point2::new(angle(axis, offset), offset.dot(axis.z_axis()));
            shared(Line2::new(origin, Vector2::new(0.0, rise), line.domain()).ok()?)
        }
        Shape::Circle(circle) => {
            let frame = circle.frame();
            let facing = frame.z_axis().dot(axis.z_axis());
            if facing == 0.0 {
                return None;
            }
            let turn = if facing > 0.0 { 1.0 } else { -1.0 };
            let origin = Point2::new(
                on_angle_grid(angle(axis, frame.x_axis())),
                (frame.origin() - axis.origin()).dot(axis.z_axis()),
            );
            shared(Line2::new(origin, Vector2::new(turn, 0.0), circle.domain()).ok()?)
        }
        Shape::Ellipse(_) => None,
    }
}

fn on_cone(curve: Shape<'_>, cone: &Cone) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    let axis = cone.frame();
    // The side of the apex `position` is on: `false` past it, where the
    // formula puts a point half a turn from `u`.
    let own_side = |position: Point3| {
        let v = (position - axis.origin()).dot(axis.z_axis());
        cone.radius() + v * cone.half_angle().tan() >= 0.0
    };
    match curve {
        Shape::Line(line) => {
            let rise = line.direction().dot(axis.z_axis());
            if rise == 0.0 {
                return None;
            }
            let domain = line.domain();
            let start = line.evaluate(domain.start()).ok()?;
            let end = line.evaluate(domain.end()).ok()?;
            let (start_off, end_off) = (off_axis(axis, start), off_axis(axis, end));
            if start_off == Vector3::ZERO && end_off == Vector3::ZERO {
                return None;
            }
            let (far, off) = if end_off.length() > start_off.length() {
                (end, end_off)
            } else {
                (start, start_off)
            };
            let off = if own_side(far) { off } else { off * -1.0 };
            let offset = line.origin() - axis.origin();
            let origin = Point2::new(half_open(angle(axis, off)), offset.dot(axis.z_axis()));
            shared(Line2::new(origin, Vector2::new(0.0, rise), domain).ok()?)
        }
        Shape::Circle(circle) => {
            let frame = circle.frame();
            let facing = frame.z_axis().dot(axis.z_axis());
            if facing == 0.0 {
                return None;
            }
            let turn = if facing > 0.0 { 1.0 } else { -1.0 };
            let start = if own_side(frame.origin()) {
                frame.x_axis()
            } else {
                frame.x_axis() * -1.0
            };
            let origin = Point2::new(
                circle_start(axis, start),
                (frame.origin() - axis.origin()).dot(axis.z_axis()),
            );
            shared(Line2::new(origin, Vector2::new(turn, 0.0), circle.domain()).ok()?)
        }
        Shape::Ellipse(_) => None,
    }
}

fn on_sphere(
    curve: Shape<'_>,
    sphere: &Sphere,
    tolerance: Tolerance,
) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    let Shape::Circle(circle) = curve else {
        return None;
    };
    let axis = sphere.frame();
    let frame = circle.frame();
    let (normal, pole) = (frame.z_axis(), axis.z_axis());
    let across = normal.cross(pole).length();
    let along = normal.dot(pole);
    if tolerance.is_parallel(across.atan2(along)) {
        let height = (frame.origin() - axis.origin()).dot(pole);
        return about_axis(circle, axis, along, height.atan2(circle.radius()) + 0.0);
    }
    let off_centre = (frame.origin() - axis.origin()).length();
    if along.abs().atan2(across) >= tolerance.angular()
        || off_centre.atan2(circle.radius()) >= tolerance.angular()
    {
        return None;
    }
    meridian(circle, axis, sphere.radius(), tolerance)
}

/// The p-curve along `u` at `v` of a circle about `axis`, turning with it if
/// `along`, its axis's dot product with `axis`'s z axis, is above zero.
fn about_axis(
    circle: &Circle,
    axis: &Frame,
    along: f64,
    v: f64,
) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    let turn = if along > 0.0 { 1.0 } else { -1.0 };
    let origin = Point2::new(circle_start(axis, circle.frame().x_axis()), v);
    shared(Line2::new(origin, Vector2::new(turn, 0.0), circle.domain()).ok()?)
}

fn on_torus(
    curve: Shape<'_>,
    torus: &Torus,
    tolerance: Tolerance,
) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    let Shape::Circle(circle) = curve else {
        return None;
    };
    let axis = torus.frame();
    let frame = circle.frame();
    let (normal, z) = (frame.z_axis(), axis.z_axis());
    let across = normal.cross(z).length();
    let along = normal.dot(z);
    let offset = frame.origin() - axis.origin();
    if tolerance.is_parallel(across.atan2(along)) {
        let height = offset.dot(z);
        let v = half_open(height.atan2(circle.radius() - torus.major_radius())) + 0.0;
        return about_axis(circle, axis, along, v);
    }
    if along.abs().atan2(across) >= tolerance.angular() {
        return None;
    }
    // Square to the circle's plane's normal and to the axis, towards the
    // centre: the direction of `u` in the plane, and the way that `v` turns
    // about `normal`.
    let outward = z.cross(normal).normalized().ok()?;
    let s = if offset.dot(outward) < 0.0 { -1.0 } else { 1.0 };
    let outward = outward * s;
    let core = axis.origin() + outward * torus.major_radius();
    if (frame.origin() - core).length().atan2(circle.radius()) >= tolerance.angular() {
        return None;
    }
    let x = frame.x_axis();
    let mut start = half_open(x.dot(z).atan2(x.dot(outward))) + 0.0;
    let domain = circle.domain();
    let middle = start + s * (domain.start() + domain.length() / 2.0);
    // No turn unless the middle is more than half a turn from `v = 0`, so
    // that `atan2`'s value is kept as it is.
    if middle.abs() > PI {
        start -= (middle / TAU).round() * TAU;
    }
    let origin = Point2::new(half_open(angle(axis, outward)), start);
    shared(Line2::new(origin, Vector2::new(0.0, s), domain).ok()?)
}

/// The p-curve of a great circle through the poles: `u` the longitude of the
/// half of the circle that the middle of its domain is on, and `v` the angle
/// along the circle from the equator on that half, which is the latitude
/// while it stays within a pole.
fn meridian(
    circle: &Circle,
    axis: &Frame,
    radius: f64,
    tolerance: Tolerance,
) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    let frame = circle.frame();
    let pole = axis.z_axis();
    let x = frame.x_axis();
    // Square to the pole in the circle's plane, so that the circle turns
    // from it towards the pole.
    let mut equator = pole.cross(frame.z_axis()).normalized().ok()?;
    let mut s = 1.0;
    let domain = circle.domain();
    let middle = domain.start() + domain.length() / 2.0;
    let mut start = x.dot(pole).atan2(x.dot(equator)) + 0.0;
    if (start + s * middle).cos() < 0.0 {
        equator = equator * -1.0;
        s = -1.0;
        start = x.dot(pole).atan2(x.dot(equator)) + 0.0;
    }
    // No turn when the middle is within half a turn of the equator, so that
    // `atan2`'s value is kept as it is.
    start -= ((start + s * middle) / TAU).round() * TAU;
    let limit = FRAC_PI_2 + tolerance.linear() / radius;
    let ends = [domain.start(), domain.end()].map(|t| start + s * t);
    if ends.iter().any(|v| v.abs() > limit) {
        return None;
    }
    let origin = Point2::new(half_open(angle(axis, equator)), start);
    shared(Line2::new(origin, Vector2::new(0.0, s), domain).ok()?)
}

/// The start of a circle's p-curve about `axis`, from its x axis: the angle
/// in `(-π, π]`, on the grid, and `+0` rather than `-0`.
fn circle_start(axis: &Frame, x_axis: Vector3) -> f64 {
    on_angle_grid(half_open(angle(axis, x_axis))) + 0.0
}

/// The part of `position`'s offset from `frame`'s origin that is square to
/// its z axis.
fn off_axis(frame: &Frame, position: Point3) -> Vector3 {
    let offset = position - frame.origin();
    offset - frame.z_axis() * offset.dot(frame.z_axis())
}

/// `angle` with `-π` made `π`, which `atan2` gives for a negative zero.
fn half_open(angle: f64) -> f64 {
    if angle == -PI { PI } else { angle }
}

fn shared(pcurve: impl Curve2 + Send + Sync + 'static) -> Option<Arc<dyn Curve2 + Send + Sync>> {
    Some(Arc::new(pcurve))
}

/// The angle of `offset` about `frame`'s z axis, from its x axis, in
/// `(-π, π]`. Negative zero is made zero, so that a domain starts at `0.0`.
fn angle(frame: &Frame, offset: Vector3) -> f64 {
    offset.dot(frame.y_axis()).atan2(offset.dot(frame.x_axis())) + 0.0
}

/// The step to which the angles of circles are rounded: 2^-47 rad, about
/// 7e-15 rad, which moves a point on a circle of a kilometre by under 1e-8
/// mm. The `f64` nearest 2π is a whole number of these steps, and so is any
/// angle under 32 rad in size that is a sum of them, exactly. So a closed
/// circle's p-curve on a cylinder spans exactly `TAU`, and a domain of one
/// turn that starts on the grid holds it.
pub(crate) const ANGLE_GRID: f64 = 1.0 / (1u64 << 47) as f64;

/// `x` rounded to the nearest multiple of [`ANGLE_GRID`], half a step away
/// from zero.
pub(crate) fn on_angle_grid(x: f64) -> f64 {
    (x / ANGLE_GRID).round() * ANGLE_GRID
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn a_turn_is_a_whole_number_of_grid_steps() {
        let steps = TAU / ANGLE_GRID;
        assert_eq!(steps, steps.round());
        assert_eq!(on_angle_grid(TAU), TAU);
    }

    #[test]
    fn grid_values_add_exactly() {
        for a in [-3.0, -0.3, 0.0, 1e-9, 2.5, 3.1] {
            let t0 = on_angle_grid(a);
            let t1 = t0 + TAU;
            assert_eq!(t1 - t0, TAU);
            for o in [-3.1, -1.0, 0.7, 3.0] {
                let o = on_angle_grid(o);
                assert_eq!((o + t1) - (o + t0), TAU);
                assert_eq!((o - t0) - (o - t1), TAU);
            }
        }
    }

    #[test]
    fn half_a_step_rounds_away_from_zero() {
        let step = ANGLE_GRID;
        // (steps to the half-way point, below it, at it, above it)
        for (half, below, at, above) in [
            (0.5, 0.0, 1.0, 1.0),
            (7.5, 7.0, 8.0, 8.0),
            (-0.5, -1.0, -1.0, 0.0),
            (-2.5, -3.0, -3.0, -2.0),
        ] {
            let x = half * step;
            assert_eq!(on_angle_grid(x.next_down()), below * step, "{half}");
            assert_eq!(on_angle_grid(x), at * step, "{half}");
            assert_eq!(on_angle_grid(x.next_up()), above * step, "{half}");
        }
    }
}

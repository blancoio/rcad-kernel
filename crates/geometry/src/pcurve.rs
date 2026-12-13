//! The exact p-curve of a curve on a surface, where one has a closed form.
//!
//! A p-curve is a curve in a surface's parameter space: the `(u, v)` at which
//! the surface is at each point of a curve lying on it. For a line, circle or
//! ellipse on a plane the answer is a line, circle or ellipse in `(u, v)`.
//! [`closed_form_pcurve`] works it out from the shapes alone, so that STEP
//! import and the booleans share one answer.

use crate::{
    Circle, Circle2, Cone, Curve, Curve2, Cylinder, Ellipse, Ellipse2, Frame, GeometryError, Line,
    Line2, Plane, Point2, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::fmt;

/// The exact p-curve of a curve on a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClosedFormPcurve {
    /// A straight line in parameter space.
    Line(Line2),
    /// A circle in parameter space.
    Circle(Circle2),
    /// An ellipse in parameter space.
    Ellipse(Ellipse2),
}

impl ClosedFormPcurve {
    /// The p-curve as a [`Curve2`]. Its domain is the curve's.
    pub fn as_curve2(&self) -> &dyn Curve2 {
        match self {
            Self::Line(c) => c,
            Self::Circle(c) => c,
            Self::Ellipse(c) => c,
        }
    }
}

/// Why [`closed_form_pcurve`] has no exact p-curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PcurveError {
    /// The pair is not in the table: the curve or the surface is of a kind
    /// the function does not know, or the pair has no closed form. The caller
    /// fits a p-curve instead.
    NoClosedForm,
    /// A curve of this kind cannot lie on this surface in this position, for
    /// example a line across a plane's normal.
    CannotLie,
    /// Evaluating the curve, or building the p-curve, failed.
    Geometry(GeometryError),
}

impl From<GeometryError> for PcurveError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

impl fmt::Display for PcurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoClosedForm => write!(f, "the curve has no closed form on the surface"),
            Self::CannotLie => write!(f, "a curve of this kind cannot lie on this surface here"),
            Self::Geometry(error) => write!(f, "the p-curve could not be built: {error}"),
        }
    }
}

impl std::error::Error for PcurveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Geometry(error) => Some(error),
            _ => None,
        }
    }
}

/// The p-curve of `curve` on `surface`, in closed form.
///
/// The result's domain is the curve's, and `surface(p(t)) = curve(t)` for
/// every `t` in it, to rounding. The shapes are found by downcasting
/// [`Curve::as_any`] and [`Surface::as_any`]. A curve or surface of a kind the
/// function does not know, and any pair it has no row for, give
/// [`NoClosedForm`](PcurveError::NoClosedForm).
///
/// The curve is taken to lie on the surface. How far it is from it is not
/// measured, and the surface's domains are not read, so the p-curve may leave
/// them: the caller decides what to do with that.
///
/// Rows, by curve and surface:
///
/// - A [`Line`] on a [`Plane`] is a [`Line2`]. It
///   [cannot lie](PcurveError::CannotLie) if it runs along the plane's
///   normal, so that its velocity in `(u, v)` is exactly zero.
/// - A [`Circle`] on a plane is a [`Circle2`], counter-clockwise if the
///   circle's axis faces the plane's (their dot product is above zero) and
///   clockwise if it faces against it. It cannot lie if the axes are exactly
///   square (the dot product is exactly zero).
/// - An [`Ellipse`] on a plane is an [`Ellipse2`] with the same centre,
///   whatever its radii: equal radii do not make a `Circle2`. It cannot lie
///   if the axes are exactly square. Seen nearly edge-on its two axes are
///   nearly parallel, and the error is that of [`Ellipse2::new`].
///
/// - A [`Line`] on a [`Cylinder`] is a [`Line2`] along `v` at a fixed `u`:
///   the cylinder's `u` is the angle about its axis from its frame's x axis,
///   in `(-π, π]`, and `v` the height. It cannot lie if it is exactly square
///   to the axis. The line's own point decides `u`, and the radius is not
///   read.
/// - A [`Circle`] on a cylinder is a [`Line2`] along `u` at a fixed `v`, with
///   velocity exactly `1` if the circle's axis faces the cylinder's and `-1`
///   if it faces against it. It cannot lie if the axes are exactly square.
///   Its `u` is [on the angle grid](on_angle_grid), so that a closed circle
///   whose domain is on the grid has a p-curve that spans exactly one turn.
/// - An [`Ellipse`] on a cylinder is a sinusoid in `(u, v)`, which has no
///   closed form here: `NoClosedForm`.
///
/// - A [`Line`] on a [`Cone`] is a ruling, a [`Line2`] along `v` at a fixed
///   `u`: the cone's `v` is the distance along its axis, and its `u` the
///   angle about the axis. The line's own point may be the apex, which has no
///   angle, so `u` is taken from whichever end of the domain is farther from
///   the axis (the start if they are equally far), turned half a turn if that
///   end is on the cone's lower nappe, where the radius is negative. The
///   cone's radius and half angle are read for that, and for nothing else.
///   A line cannot lie if it is exactly square to the axis, or if both ends
///   are on the axis, which is strictly less than the linear tolerance from
///   it. Its ends are evaluated, so an error there is
///   [`PcurveError::Geometry`].
/// - A [`Circle`] on a cone is as on a cylinder: its `v` is its height.
/// - An [`Ellipse`] on a cone has no closed form here: `NoClosedForm`.
///
/// `tolerance` is used by [`Ellipse2::new`] and to decide that a ruling is on
/// a cone's axis.
///
/// Order of errors: an unknown curve kind, then an unknown surface kind, then
/// a pair outside the table, are all `NoClosedForm`, before any position is
/// read. Then `CannotLie`, then the error of the p-curve's constructor.
pub fn closed_form_pcurve(
    curve: &dyn Curve,
    surface: &dyn Surface,
    tolerance: Tolerance,
) -> Result<ClosedFormPcurve, PcurveError> {
    let curve = Shape::of(curve).ok_or(PcurveError::NoClosedForm)?;
    let any = surface.as_any();
    if let Some(plane) = any.downcast_ref::<Plane>() {
        return on_plane(curve, plane, tolerance);
    }
    if let Some(cylinder) = any.downcast_ref::<Cylinder>() {
        return on_cylinder(curve, cylinder);
    }
    if let Some(cone) = any.downcast_ref::<Cone>() {
        return on_cone(curve, cone, tolerance);
    }
    Err(PcurveError::NoClosedForm)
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

/// Rows 1 to 3. On a plane `u` and `v` are distances along the frame's x and
/// y axes, so a line stays a line, and a circle or ellipse its own kind.
fn on_plane(
    curve: Shape<'_>,
    plane: &Plane,
    tolerance: Tolerance,
) -> Result<ClosedFormPcurve, PcurveError> {
    let c = plane.frame();
    let project = |v: Vector3| Vector2::new(v.dot(c.x_axis()), v.dot(c.y_axis()));
    match curve {
        Shape::Line(line) => {
            let offset = line.origin() - c.origin();
            let direction = line.direction();
            let velocity = project(direction);
            if velocity == Vector2::ZERO {
                return Err(PcurveError::CannotLie);
            }
            let at = project(offset);
            Ok(ClosedFormPcurve::Line(Line2::new(
                Point2::new(at.u, at.v),
                velocity,
                line.domain(),
            )?))
        }
        Shape::Circle(circle) => {
            let f = circle.frame();
            let facing = f.z_axis().dot(c.z_axis());
            if facing == 0.0 {
                return Err(PcurveError::CannotLie);
            }
            let centre = project(f.origin() - c.origin());
            let radius = circle.radius();
            let winding = if facing > 0.0 {
                Winding::CounterClockwise
            } else {
                Winding::Clockwise
            };
            Ok(ClosedFormPcurve::Circle(Circle2::new(
                Point2::new(centre.u, centre.v),
                Vector2::new(
                    f.x_axis().dot(c.x_axis()) * radius,
                    f.x_axis().dot(c.y_axis()) * radius,
                ),
                winding,
                circle.domain(),
            )?))
        }
        Shape::Ellipse(ellipse) => {
            let f = ellipse.frame();
            let facing = f.z_axis().dot(c.z_axis());
            if facing == 0.0 {
                return Err(PcurveError::CannotLie);
            }
            let centre = project(f.origin() - c.origin());
            let (rx, ry) = (ellipse.x_radius(), ellipse.y_radius());
            Ok(ClosedFormPcurve::Ellipse(Ellipse2::new(
                Point2::new(centre.u, centre.v),
                Vector2::new(
                    f.x_axis().dot(c.x_axis()) * rx,
                    f.x_axis().dot(c.y_axis()) * rx,
                ),
                Vector2::new(
                    f.y_axis().dot(c.x_axis()) * ry,
                    f.y_axis().dot(c.y_axis()) * ry,
                ),
                ellipse.domain(),
                tolerance,
            )?))
        }
    }
}

/// The angle of `offset` about `frame`'s z axis, from its x axis, in
/// `(-π, π]`. Negative zero is made zero, so that a domain starts at `0.0`.
fn angle(frame: &Frame, offset: Vector3) -> f64 {
    offset.dot(frame.y_axis()).atan2(offset.dot(frame.x_axis())) + 0.0
}

/// The step to which the angles of circles are rounded: 2^-47 rad, about
/// 7e-15 rad, which moves a point on a circle of a kilometre by under 1e-8
/// mm. The `f64` nearest 2π is a whole number of these steps.
///
/// Sums of grid values are exact while `|o| + |a| + TAU < 64` for the
/// operands `o` and `a`: every value is then a multiple of 2^-47 below 2^6,
/// which needs at most 53 bits. So a closed circle's p-curve on a cylinder
/// spans exactly `TAU`, and a domain of one turn that starts on the grid
/// holds it.
pub const ANGLE_GRID: f64 = 1.0 / 140_737_488_355_328.0;

/// `angle` rounded to the nearest multiple of [`ANGLE_GRID`], half a step
/// rounding away from zero. NaN and the infinities come back unchanged, and
/// so does the sign of a zero.
pub fn on_angle_grid(angle: f64) -> f64 {
    (angle / ANGLE_GRID).round() * ANGLE_GRID
}

/// Rows 4 to 6. On a cylinder `u` is the angle about the axis and `v` the
/// height, so a line along the axis keeps its `u`, and a circle about the axis
/// its `v`.
fn on_cylinder(curve: Shape<'_>, cylinder: &Cylinder) -> Result<ClosedFormPcurve, PcurveError> {
    let c = cylinder.frame();
    match curve {
        Shape::Line(line) => {
            let rise = line.direction().dot(c.z_axis());
            if rise == 0.0 {
                return Err(PcurveError::CannotLie);
            }
            let offset = line.origin() - c.origin();
            Ok(ClosedFormPcurve::Line(Line2::new(
                Point2::new(angle(c, offset), offset.dot(c.z_axis())),
                Vector2::new(0.0, rise),
                line.domain(),
            )?))
        }
        Shape::Circle(circle) => circle_about_axis(circle, c),
        Shape::Ellipse(_) => Err(PcurveError::NoClosedForm),
    }
}

/// Rows 5 and 8: a circle about the axis of a cylinder or cone, whose frame
/// is `c`, is a line along `u` at its centre's height.
fn circle_about_axis(circle: &Circle, c: &Frame) -> Result<ClosedFormPcurve, PcurveError> {
    let f = circle.frame();
    let facing = f.z_axis().dot(c.z_axis());
    if facing == 0.0 {
        return Err(PcurveError::CannotLie);
    }
    let turn = if facing > 0.0 { 1.0 } else { -1.0 };
    Ok(ClosedFormPcurve::Line(Line2::new(
        Point2::new(
            on_angle_grid(angle(c, f.x_axis())),
            (f.origin() - c.origin()).dot(c.z_axis()),
        ),
        Vector2::new(turn, 0.0),
        circle.domain(),
    )?))
}

/// `v` without its part along the unit vector `z`.
fn off_axis(v: Vector3, z: Vector3) -> Vector3 {
    v - z * v.dot(z)
}

/// Rows 7 to 9. On a cone `v` is the distance along the axis and `u` the
/// angle about it, as on a cylinder; the radius at `v` is `r(v)`, which is
/// negative on the far side of the apex.
fn on_cone(
    curve: Shape<'_>,
    cone: &Cone,
    tolerance: Tolerance,
) -> Result<ClosedFormPcurve, PcurveError> {
    let c = cone.frame();
    match curve {
        Shape::Line(line) => {
            let z = c.z_axis();
            let rise = line.direction().dot(z);
            if rise == 0.0 {
                return Err(PcurveError::CannotLie);
            }
            let domain = line.domain();
            let start = line.evaluate(domain.start())? - c.origin();
            let end = line.evaluate(domain.end())? - c.origin();
            let (start_off, end_off) = (off_axis(start, z), off_axis(end, z));
            let (start_length, end_length) = (start_off.length(), end_off.length());
            if tolerance.is_zero(start_length) && tolerance.is_zero(end_length) {
                return Err(PcurveError::CannotLie);
            }
            let (end_of_ruling, off) = if end_length > start_length {
                (end, end_off)
            } else {
                (start, start_off)
            };
            // The ruling's off-axis part is `r(v) * (cos u, sin u)`. Where the
            // radius is negative, on the far side of the apex, the angle is
            // that of the part turned round. The zero is positive, so that
            // the angle is `π`, not `-π`.
            let radius = cone.radius() + end_of_ruling.dot(z) * cone.half_angle().tan();
            let at = if radius < 0.0 {
                Vector3::new(0.0 - off.x, 0.0 - off.y, 0.0 - off.z)
            } else {
                off
            };
            let offset = line.origin() - c.origin();
            Ok(ClosedFormPcurve::Line(Line2::new(
                Point2::new(angle(c, at), offset.dot(z)),
                Vector2::new(0.0, rise),
                domain,
            )?))
        }
        Shape::Circle(circle) => circle_about_axis(circle, c),
        Shape::Ellipse(_) => Err(PcurveError::NoClosedForm),
    }
}

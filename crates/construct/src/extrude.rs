use crate::{ConstructError, ExtrudedSurface, Extrusion, ParameterMap};
use geometry::{Curve, Frame, GeometryError, Line, ParameterRange, Plane, Vector3};
use numeric::Tolerance;

/// The unit direction, and the length checked: direction first, then length.
fn check(direction: Vector3, length: f64, tolerance: Tolerance) -> Result<Vector3, ConstructError> {
    let direction = direction.normalized()?;
    if !length.is_finite() || length <= 0.0 {
        return Err(ConstructError::InvalidLength { length });
    }
    if tolerance.is_zero(length) {
        return Err(GeometryError::ExtentBelowTolerance { extent: length }.into());
    }
    Ok(direction)
}

/// Angle between two directions, accurate near 0 and pi.
fn angle(a: Vector3, b: Vector3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// Pushes `line` by `length` millimetres along `direction`, whose own length
/// is ignored, and gives the plane the push sweeps.
///
/// The plane has the line's origin, its `x` axis is the line's direction and
/// its normal is `line direction x push direction`. A push that is not
/// perpendicular to the line sweeps a parallelogram; the plane's `u` domain is
/// widened to hold it, and the returned [`ParameterMap`] carries the shear.
///
/// # Errors
///
/// In this order: `Geometry(InvalidDirection)` for a direction that is zero or
/// not finite; [`ConstructError::InvalidLength`] for a length that is NaN,
/// infinite, zero or negative; `Geometry(ExtentBelowTolerance)` for a length
/// under the linear tolerance; [`ConstructError::DirectionInProfilePlane`] for
/// a direction along or against the line, within the angular tolerance; then
/// whatever building the plane refuses, such as a side thinner than the
/// linear tolerance.
pub fn extrude_line(
    line: &Line,
    direction: Vector3,
    length: f64,
    tolerance: Tolerance,
) -> Result<Extrusion, ConstructError> {
    let e = check(direction, length, tolerance)?;
    let d = line.direction();
    if tolerance.is_parallel(angle(d, e)) {
        return Err(ConstructError::DirectionInProfilePlane);
    }
    // Where `e` is nearly along `d` the cross product has lost digits and leans
    // towards `d`. `Frame` would keep it and turn the x axis off the line.
    let normal = d.cross(e).normalized()?;
    let normal = normal - d * normal.dot(d);
    let frame = Frame::new(line.origin(), normal, d, tolerance)?;
    let map = ParameterMap {
        shear: e.dot(frame.x_axis()),
        scale: e.dot(frame.y_axis()),
    };
    let domain = line.domain();
    let (u_start, _) = map.apply(domain.start(), length);
    let (u_end, v_end) = map.apply(domain.end(), length);
    let plane = Plane::new(
        frame,
        ParameterRange::new(domain.start().min(u_start), domain.end().max(u_end))?,
        ParameterRange::new(0.0, v_end)?,
        tolerance,
    )?;
    Ok(Extrusion {
        surface: ExtrudedSurface::Plane(plane),
        map,
        deviation: 0.0,
    })
}

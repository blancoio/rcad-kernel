use crate::{GeometryError, Point3, Vector3};
use numeric::Tolerance;

/// A right-handed orthonormal coordinate system placed in model space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    origin: Point3,
    x_axis: Vector3,
    y_axis: Vector3,
    z_axis: Vector3,
}

impl Frame {
    /// A frame with `z_axis` in exactly the given direction and the x axis
    /// as close to `x_hint` as perpendicularity allows. Neither needs to be
    /// unit length.
    ///
    /// Fails if `origin` is not finite, either vector has no direction, or
    /// the two are parallel or antiparallel within `tolerance`.
    pub fn new(
        origin: Point3,
        z_axis: Vector3,
        x_hint: Vector3,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !origin.is_finite() {
            return Err(GeometryError::NonFinitePoint);
        }
        let z_axis = z_axis.normalized()?;
        let x_hint = x_hint.normalized()?;
        // atan2 stays accurate near 0 and PI, where acos of the dot product
        // cannot resolve angles as small as the angular tolerance.
        let angle = z_axis.cross(x_hint).length().atan2(z_axis.dot(x_hint));
        if tolerance.is_parallel(angle) {
            return Err(GeometryError::ParallelAxes);
        }
        // For a nearly parallel hint the first pass cancels most digits and
        // leaves a residual along z; the second removes it.
        let x_axis = reject(x_hint, z_axis)
            .and_then(|x| reject(x, z_axis))
            // Nothing was left, so `tolerance` was finer than f64 resolves.
            .map_err(|_| GeometryError::ParallelAxes)?;
        Ok(Self {
            origin,
            x_axis,
            y_axis: z_axis.cross(x_axis),
            z_axis,
        })
    }

    /// The frame whose z axis is the direction of `z`, whose x axis is the
    /// direction of the part of `x` perpendicular to it, and whose y axis
    /// completes a right-handed set.
    ///
    /// For inputs already orthonormal to within a few ulps, as the axes of a
    /// rigid move are. It takes no tolerance, so it cannot judge a bad
    /// input: it only passes on [`GeometryError::InvalidDirection`] from the
    /// normalisation, which a valid frame never reaches. Used so that moving
    /// or composing frames does not let the axes drift away from orthonormal.
    pub(crate) fn rebuilt(origin: Point3, z: Vector3, x: Vector3) -> Result<Self, GeometryError> {
        let z_axis = z.normalized()?;
        let x_axis = reject(x, z_axis)?;
        Ok(Self {
            origin,
            x_axis,
            y_axis: z_axis.cross(x_axis),
            z_axis,
        })
    }

    /// A frame from its parts as they are, for constants: no check is made.
    pub(crate) const fn raw(
        origin: Point3,
        x_axis: Vector3,
        y_axis: Vector3,
        z_axis: Vector3,
    ) -> Self {
        Self {
            origin,
            x_axis,
            y_axis,
            z_axis,
        }
    }

    pub fn origin(&self) -> Point3 {
        self.origin
    }

    pub fn x_axis(&self) -> Vector3 {
        self.x_axis
    }

    pub fn y_axis(&self) -> Vector3 {
        self.y_axis
    }

    pub fn z_axis(&self) -> Vector3 {
        self.z_axis
    }
}

/// The direction of the part of `v` perpendicular to the unit vector `axis`.
fn reject(v: Vector3, axis: Vector3) -> Result<Vector3, GeometryError> {
    (v - axis * v.dot(axis)).normalized()
}

//! The point of a spline surface nearest to a point.

use crate::NurbsSurface;
use geometry::{GeometryError, Point3, SurfaceNearest};
use numeric::Tolerance;

impl NurbsSurface {
    /// Not yet implemented: always fails with [`GeometryError::Overflow`].
    pub fn nearest_point(
        &self,
        p: Point3,
        tolerance: Tolerance,
    ) -> Result<SurfaceNearest, GeometryError> {
        let _ = (p, tolerance);
        Err(GeometryError::Overflow)
    }
}

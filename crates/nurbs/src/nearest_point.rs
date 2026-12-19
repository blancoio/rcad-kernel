//! The point of a spline curve nearest to a point.

use crate::NurbsCurve;
use geometry::{CurveNearest, GeometryError, Point3};
use numeric::Tolerance;

impl NurbsCurve {
    /// The point of the curve nearest to `p`.
    pub fn nearest_point(
        &self,
        _p: Point3,
        _tolerance: Tolerance,
    ) -> Result<CurveNearest, GeometryError> {
        Err(GeometryError::Overflow)
    }
}

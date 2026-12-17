//! What intersecting an edge's curve with a surface returns.

use crate::{Contact, IntersectError};
use geometry::{Curve, Point2, Point3, Surface};
use numeric::Tolerance;

/// One point where a curve meets a surface.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CurveSurfacePoint {
    /// The point on the curve, at `parameter`.
    pub point: Point3,
    /// The curve's parameter, in its domain and never wrapped.
    pub parameter: f64,
    /// The point in the surface's parameters.
    pub uv: Point2,
    /// Whether the curve crosses the surface here or only touches it.
    pub contact: Contact,
}

impl CurveSurfacePoint {
    /// A point of the given contact. Nothing is checked.
    pub fn new(point: Point3, parameter: f64, uv: Point2, contact: Contact) -> Self {
        Self {
            point,
            parameter,
            uv,
            contact,
        }
    }
}

/// What intersecting a curve with a surface returns.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CurveSurfaceIntersection {
    /// The curve does not meet the surface's patch.
    Empty,
    /// The curve meets the patch at these points, sorted by the curve's
    /// parameter: at least one.
    Points(Vec<CurveSurfacePoint>),
    /// The whole curve is within tolerance of the surface's carrier.
    #[non_exhaustive]
    LiesIn {
        /// The largest distance, in millimetres, from the curve to the
        /// carrier.
        deviation: f64,
    },
}

impl CurveSurfaceIntersection {
    /// `Empty` if `points` is empty, and `Points` otherwise. The points are
    /// to be sorted by parameter. Nothing is checked.
    pub fn from_points(points: Vec<CurveSurfacePoint>) -> Self {
        if points.is_empty() {
            Self::Empty
        } else {
            Self::Points(points)
        }
    }

    /// The curve lies in the surface to within `deviation`.
    pub fn lies_in(deviation: f64) -> Self {
        Self::LiesIn { deviation }
    }

    /// The points; none unless the result is `Points`.
    pub fn points(&self) -> &[CurveSurfacePoint] {
        match self {
            Self::Points(points) => points,
            _ => &[],
        }
    }

    /// Whether the curve does not meet the surface.
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }
}

/// Where `curve` meets `surface`.
pub fn intersect_curve_surface(
    _curve: &dyn Curve,
    _surface: &dyn Surface,
    _tolerance: Tolerance,
) -> Result<CurveSurfaceIntersection, IntersectError> {
    Err(IntersectError::UnsupportedCurve)
}

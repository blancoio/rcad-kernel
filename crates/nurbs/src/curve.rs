use crate::{KnotVector, NurbsError, deboor};
use geometry::{ParameterRange, Point3};

/// A rational B-spline curve in model space.
///
/// Control points and weights are kept as a pair, never pre-multiplied, so
/// positions read back exactly. Weights are strictly positive. The curve is
/// clamped: it starts at the first control point and ends at the last.
#[derive(Debug, Clone, PartialEq)]
pub struct NurbsCurve {
    knots: KnotVector,
    points: Vec<Point3>,
    weights: Vec<f64>,
}

impl NurbsCurve {
    /// Fails if there is not one finite point and one weight per control
    /// point of `knots`, or a weight is not a positive finite number.
    pub fn new(
        knots: KnotVector,
        points: Vec<Point3>,
        weights: Vec<f64>,
    ) -> Result<Self, NurbsError> {
        let expected = knots.control_point_count();
        if points.len() != expected {
            return Err(NurbsError::ControlPointCountMismatch {
                expected,
                found: points.len(),
            });
        }
        if weights.len() != expected {
            return Err(NurbsError::WeightCountMismatch {
                expected,
                found: weights.len(),
            });
        }
        if let Some(index) = points.iter().position(|p| !p.is_finite()) {
            return Err(NurbsError::NonFinitePoint { index });
        }
        // `> 0.0` is false for NaN, zero and negatives; infinity is checked
        // separately.
        if let Some(index) = weights.iter().position(|&w| !(w > 0.0 && w.is_finite())) {
            return Err(NurbsError::InvalidWeight {
                index,
                weight: weights[index],
            });
        }
        Ok(Self {
            knots,
            points,
            weights,
        })
    }

    pub fn degree(&self) -> usize {
        self.knots.degree()
    }

    pub fn knots(&self) -> &KnotVector {
        &self.knots
    }

    pub fn control_points(&self) -> &[Point3] {
        &self.points
    }

    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// The first and last knot.
    pub fn domain(&self) -> ParameterRange {
        self.knots.domain()
    }

    /// The point at `u`, by de Boor's algorithm.
    ///
    /// At an interior knot the span to its right is used, and at the last
    /// knot the span to its left, as in [`KnotVector::find_span`]. The curve
    /// is continuous, so the value is the same either way.
    ///
    /// Fails if `u` is NaN or outside the domain.
    pub fn point_at(&self, u: f64) -> Result<Point3, NurbsError> {
        let points: Vec<[f64; 3]> = self.points.iter().map(|p| [p.x, p.y, p.z]).collect();
        let [x, y, z] = deboor::evaluate(&self.knots, &points, &self.weights, u)?;
        Ok(Point3::new(x, y, z))
    }
}

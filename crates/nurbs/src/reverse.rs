//! Reversing a curve on its own domain.

use crate::{KnotVector, NurbsCurve, NurbsCurve2, NurbsError};
use geometry::{Point2, Point3};

/// The knots, control points and weights of a curve to be built.
pub(crate) type Pieces<P> = (KnotVector, Vec<P>, Vec<f64>);

/// The curve with its knots mirrored, which is checked to keep their order.
fn reverse<P: Copy>(
    knots: &KnotVector,
    points: &[P],
    weights: &[f64],
) -> Result<Pieces<P>, NurbsError> {
    let domain = knots.domain();
    let (a, b) = (domain.start(), domain.end());
    // One rounded sum serves every knot.
    let sum = a + b;
    let image = |u: f64| {
        if u == a {
            b
        } else if u == b {
            a
        } else {
            sum - u
        }
    };
    let all = knots.as_slice();
    for pair in all.windows(2) {
        if pair[0] < pair[1] && image(pair[1]) >= image(pair[0]) {
            return Err(NurbsError::KnotsCollide {
                first: pair[0],
                second: pair[1],
            });
        }
    }
    let mirrored = all.iter().rev().map(|&u| image(u)).collect();
    Ok((
        KnotVector::new(knots.degree(), mirrored)?,
        points.iter().rev().copied().collect(),
        weights.iter().rev().copied().collect(),
    ))
}

impl NurbsCurve {
    /// The curve run the other way over the same domain `[a, b]`:
    /// `C_rev(t) = C(a + b - t)`. The control points and weights are the
    /// original's in reverse order, copied exactly.
    ///
    /// The end knots are `a` and `b` copied, not computed. Every other knot
    /// `k` becomes `(a + b) - k`, rounded, so the mirror image is exact only
    /// where that sum and difference are, and reversing twice may move a knot
    /// by rounding. Knots of equal value stay equal, and multiplicities are
    /// kept.
    ///
    /// Fails with [`NurbsError::KnotsCollide`] if two distinct knots, the ends
    /// included, are so close that rounding loses their order: merging them
    /// would change the curve. The lowest such pair is named. A reversed curve
    /// can itself be refused: `a + b` is rounded in the binade of the larger
    /// end, so a knot one ulp inside the smaller end can mirror back onto the
    /// other end.
    pub fn reversed(&self) -> Result<Self, NurbsError> {
        let (knots, points, weights) =
            reverse::<Point3>(self.knots(), self.control_points(), self.weights())?;
        Self::new(knots, points, weights)
    }
}

impl NurbsCurve2 {
    /// The p-curve run the other way over the same domain, as
    /// [`NurbsCurve::reversed`] does for a curve in model space.
    pub fn reversed(&self) -> Result<Self, NurbsError> {
        let (knots, points, weights) =
            reverse::<Point2>(self.knots(), self.control_points(), self.weights())?;
        Self::new(knots, points, weights)
    }
}

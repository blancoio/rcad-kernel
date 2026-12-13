use crate::{KnotVector, MAX_DEGREE, NurbsError};

/// De Boor's algorithm on a rational curve of any dimension `N`, in affine
/// form: each step is a convex combination of points, so the result stays
/// inside the control points' hull, no weighted sum can overflow, and an
/// end parameter gives its control point exactly.
///
/// With weights `w0`, `w1` and the usual blend `alpha`, a step takes
/// `w = (1 - alpha) w0 + alpha w1` and `beta = alpha w1 / w`, then
/// `P = (1 - beta) P0 + beta P1`. At `alpha` 0 or 1, `beta` is exactly 0 or 1.
///
/// `points` and `weights` hold one entry per control point.
pub(crate) fn evaluate<const N: usize>(
    knots: &KnotVector,
    points: &[[f64; N]],
    weights: &[f64],
    u: f64,
) -> Result<[f64; N], NurbsError> {
    let span = knots.find_span(u)?;
    let p = knots.degree();
    let t = knots.as_slice();
    let mut d = [[0.0; N]; MAX_DEGREE + 1];
    let mut w = [0.0; MAX_DEGREE + 1];
    for j in 0..=p {
        let i = span - p + j;
        d[j] = points[i];
        w[j] = weights[i];
    }
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = j + span - p;
            // `t[i + p + 1 - r] > t[i]` within a non-empty span.
            let alpha = (u - t[i]) / (t[i + p + 1 - r] - t[i]);
            let wj = (1.0 - alpha) * w[j - 1] + alpha * w[j];
            let beta = alpha * w[j] / wj;
            for k in 0..N {
                d[j][k] = (1.0 - beta) * d[j - 1][k] + beta * d[j][k];
            }
            w[j] = wj;
        }
    }
    let result = d[p];
    if result.iter().all(|c| c.is_finite()) {
        Ok(result)
    } else {
        Err(NurbsError::Overflow)
    }
}

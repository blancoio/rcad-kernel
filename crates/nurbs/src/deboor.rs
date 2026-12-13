use crate::shared::EvalError;
use crate::wide::{Real, Wide};
use crate::{KnotVector, MAX_DEGREE};

/// The smallest local weight that de Boor's step handles as written: 2^-500.
/// A blend of weights at least this large is a normal number, and
/// `alpha * w1` is only subnormal for an `alpha` below 2^-574, where its
/// rounding is far below one ulp of any point.
const FAST_WEIGHT_MIN: f64 = 3.054936363499605e-151;

/// De Boor's algorithm on a rational curve of any dimension `N`, in affine
/// form: each step is a convex combination of points, so the result stays
/// inside the control points' hull to within rounding, no weighted sum can
/// overflow, and an end parameter gives its control point, except that a
/// coordinate of -0.0 can come back as 0.0.
///
/// With weights `w0`, `w1` and the usual blend `alpha`, a step takes
/// `w = (1 - alpha) w0 + alpha w1` and `beta = alpha w1 / w`, then
/// `P = (1 - beta) P0 + beta P1`. At `alpha` 0 or 1, `beta` is exactly 0 or 1.
///
/// The step above rounds badly once a weight is tiny: a blend or `alpha * w1`
/// that falls into the subnormal range loses its digits or becomes 0, and
/// `beta` comes out as a wrong number or `0 / 0`. A blend never leaves the
/// range of its inputs, so only the smallest local weight matters. Weights
/// down to `FAST_WEIGHT_MIN` use the step as written; below it, the weights
/// are carried as [`Wide`] numbers, whose exponent cannot run out. Scaling the
/// weights instead is not enough: they can differ by more than an `f64` can
/// hold, and a weight that is negligible beside the largest still decides the
/// point where the largest one's basis function is 0 or tiny.
///
/// `d` and `w` hold the `degree + 1` control points and weights that act on
/// `span`, which must be a non-empty span whose closure holds `u`.
pub(crate) fn evaluate<const N: usize>(
    knots: &KnotVector,
    span: usize,
    mut d: [[f64; N]; MAX_DEGREE + 1],
    mut w: [f64; MAX_DEGREE + 1],
    u: f64,
) -> Result<[f64; N], EvalError> {
    let p = knots.degree();
    let t = knots.as_slice();
    let smallest = w[..=p].iter().copied().fold(f64::INFINITY, f64::min);
    if smallest < FAST_WEIGHT_MIN {
        evaluate_wide(knots, span, &mut d, &w, u);
    } else {
        for r in 1..=p {
            for j in (r..=p).rev() {
                let i = j + span - p;
                // `t[i + p + 1 - r] > t[i]` within a non-empty span.
                let alpha = (u - t[i]) / (t[i + p + 1 - r] - t[i]);
                let wj = (1.0 - alpha) * w[j - 1] + alpha * w[j];
                let beta = alpha * w[j] / wj;
                blend(&mut d, j, beta);
                w[j] = wj;
            }
        }
    }
    let result = d[p];
    if result.iter().all(|c| c.is_finite()) {
        Ok(result)
    } else {
        Err(EvalError::Overflow)
    }
}

/// `d[j] = (1 - beta) d[j - 1] + beta d[j]`.
fn blend<const N: usize>(d: &mut [[f64; N]; MAX_DEGREE + 1], j: usize, beta: f64) {
    for k in 0..N {
        d[j][k] = (1.0 - beta) * d[j - 1][k] + beta * d[j][k];
    }
}

/// The same steps as [`evaluate`] for weights of any positive finite size,
/// leaving the point in `d[degree]`.
fn evaluate_wide<const N: usize>(
    knots: &KnotVector,
    span: usize,
    d: &mut [[f64; N]; MAX_DEGREE + 1],
    weights: &[f64; MAX_DEGREE + 1],
    u: f64,
) {
    let p = knots.degree();
    let t = knots.as_slice();
    let mut w = weights.map(Wide::of);
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = j + span - p;
            let (lo, hi) = (t[i], t[i + p + 1 - r]);
            // Each share is formed from its own difference: `1 - alpha` would
            // have few digits for an `alpha` near 1, and a large `w[j - 1]`
            // would show it. It is divided as a `Wide`, since a quotient of
            // tiny parameters can be too small for an `f64`.
            let width = Wide::of(hi - lo);
            let low = w[j - 1].mul(Wide::of(hi - u).div(width));
            let high = w[j].mul(Wide::of(u - lo).div(width));
            let sum = low.add(high);
            blend(d, j, high.over(sum));
            w[j] = sum;
        }
    }
}

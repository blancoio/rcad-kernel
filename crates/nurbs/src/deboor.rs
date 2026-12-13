use crate::shared::EvalError;
use crate::{KnotVector, MAX_DEGREE};

/// The smallest local weight that de Boor's step handles as written: 2^-500.
/// A blend of weights at least this large is a normal number, and
/// `alpha * w1` is only subnormal for an `alpha` below 2^-574, where its
/// rounding is far below one ulp of any point.
const FAST_WEIGHT_MIN: f64 = 3.054936363499605e-151;

/// De Boor's algorithm on a rational curve of any dimension `N`, in affine
/// form: each step is a convex combination of points, so the result stays
/// inside the control points' hull, no weighted sum can overflow, and an
/// end parameter gives its control point exactly.
///
/// With weights `w0`, `w1` and the usual blend `alpha`, a step takes
/// `w = (1 - alpha) w0 + alpha w1` and `beta = alpha w1 / w`, then
/// `P = (1 - beta) P0 + beta P1`. At `alpha` 0 or 1, `beta` is exactly 0 or 1.
///
/// The step above rounds badly once a weight is tiny: a blend or `alpha * w1`
/// that falls into the subnormal range loses its digits or becomes 0, and
/// `beta` comes out as a wrong number or `0 / 0`. A blend never leaves the
/// range of its inputs, so only the smallest local weight matters. Weights
/// down to `FAST_WEIGHT_MIN` use the step as written; below it, the local
/// weights are first divided by their largest (a uniform scale, which the
/// curve does not notice) and each step is formed from its two weights
/// divided by the larger, so neither the blend nor `beta` can underflow to a
/// wrong value. A weight so small beside the largest that it divides to 0 is
/// negligible beside it, and a step whose two weights both divide to 0 takes
/// `beta = alpha`, which only moves a point that no later step gives weight.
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
    let scaled = smallest < FAST_WEIGHT_MIN;
    if scaled {
        let largest = w[..=p].iter().copied().fold(0.0, f64::max);
        for x in &mut w[..=p] {
            *x /= largest;
        }
    }
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = j + span - p;
            // `t[i + p + 1 - r] > t[i]` within a non-empty span.
            let alpha = (u - t[i]) / (t[i + p + 1 - r] - t[i]);
            let (beta, wj) = if scaled {
                scaled_step(alpha, w[j - 1], w[j])
            } else {
                let wj = (1.0 - alpha) * w[j - 1] + alpha * w[j];
                (alpha * w[j] / wj, wj)
            };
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
        Err(EvalError::Overflow)
    }
}

/// One step's `(beta, w)` for weights `w0` and `w1` in `[0, 1]`, formed from
/// the weights divided by the larger so that nothing underflows to a wrong
/// value. `beta` is exactly 0 at `alpha` 0 and exactly 1 at `alpha` 1.
fn scaled_step(alpha: f64, w0: f64, w1: f64) -> (f64, f64) {
    if alpha == 0.0 {
        return (0.0, w0);
    }
    if alpha == 1.0 {
        return (1.0, w1);
    }
    let m = w0.max(w1);
    if m == 0.0 {
        return (alpha, 0.0);
    }
    let (a, b) = (w0 / m, w1 / m);
    // One of `a`, `b` is exactly 1 and `0 < alpha < 1`, so `blend > 0`, and it
    // is at least `alpha * b`, so `beta <= 1`.
    let blend = (1.0 - alpha) * a + alpha * b;
    (alpha * b / blend, m * blend)
}

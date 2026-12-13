use crate::shared::EvalError;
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
    let mut w = weights.map(Wide::new);
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = j + span - p;
            let (lo, hi) = (t[i], t[i + p + 1 - r]);
            // Each share is formed from its own difference: `1 - alpha` would
            // have few digits for an `alpha` near 1, and a large `w[j - 1]`
            // would show it.
            let low = w[j - 1].times((hi - u) / (hi - lo));
            let high = w[j].times((u - lo) / (hi - lo));
            let sum = low.plus(high);
            blend(d, j, high.over(sum));
            w[j] = sum;
        }
    }
}

/// A number `m * 2^e` that is 0 or has `1 <= m < 2`. A product or a sum of
/// non-negative ones keeps full precision however large or small it is, so
/// long as `e` fits: from `f64`s, through at most `MAX_DEGREE` steps, `|e|`
/// stays under 30,000.
#[derive(Clone, Copy)]
struct Wide {
    m: f64,
    e: i32,
}

impl Wide {
    /// `x`, exactly. `x` is finite and not negative.
    fn new(x: f64) -> Self {
        if x == 0.0 {
            return Self { m: 0.0, e: 0 };
        }
        // A subnormal is first made normal, by 2^64, exactly.
        let (x, shift) = if x < f64::MIN_POSITIVE {
            (x * 18_446_744_073_709_551_616.0, -64)
        } else {
            (x, 0)
        };
        let bits = x.to_bits();
        Self {
            m: f64::from_bits((bits & FRACTION_BITS) | 1.0_f64.to_bits()),
            e: (bits >> 52) as i32 - 1023 + shift,
        }
    }

    /// The product with a finite `x` that is not negative.
    fn times(self, x: f64) -> Self {
        let x = Self::new(x);
        // A product in [1, 4), or 0.
        let m = Self::new(self.m * x.m);
        Self {
            m: m.m,
            e: m.e + self.e + x.e,
        }
    }

    fn plus(self, other: Self) -> Self {
        if self.m == 0.0 {
            return other;
        }
        if other.m == 0.0 {
            return self;
        }
        let (big, small) = if self.e >= other.e {
            (self, other)
        } else {
            (other, self)
        };
        let m = Self::new(big.m + scale_down(small.m, big.e - small.e));
        Self {
            m: m.m,
            e: m.e + big.e,
        }
    }

    /// `self / sum` as an `f64`, for a `sum` that has `self` as a part and is
    /// not 0. It is in `[0, 1]`.
    fn over(self, sum: Self) -> f64 {
        if self.m == 0.0 {
            return 0.0;
        }
        // `self <= sum`, so `self.e <= sum.e`.
        scale_down(self.m / sum.m, sum.e - self.e)
    }
}

/// The fraction bits of an `f64`.
const FRACTION_BITS: u64 = (1 << 52) - 1;

/// `x * 2^-n` for `x` in `[0, 2)` and `n >= 0`; 0 for an `n` past the range
/// of a normal power of two, where the result is below 2^-1021. That shows
/// only in a point blended with one about 2^970 times larger or more.
fn scale_down(x: f64, n: i32) -> f64 {
    if n > 1022 {
        return 0.0;
    }
    x * f64::from_bits(((1023 - n) as u64) << 52)
}

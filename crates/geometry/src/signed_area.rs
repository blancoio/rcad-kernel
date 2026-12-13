use crate::{ParameterRange, Point2, Vector2, Winding};

/// Half the unit roundoff of `f64`, `2^-53`: the largest relative error of one
/// correctly rounded operation.
const U: f64 = 1.0 / 9_007_199_254_740_992.0;

/// The smallest positive subnormal, `2^-1074`: the largest absolute error of
/// one product that underflows is half of it.
const ETA: f64 = 5e-324;

/// `n * U / (1 - n * U)`: the largest relative error of a chain of `n`
/// rounded operations. Infinite if `n * U >= 1`, which refuses rather than
/// misjudges.
fn gamma(n: f64) -> f64 {
    let nu = n * U;
    if nu < 1.0 {
        nu / (1.0 - nu)
    } else {
        f64::INFINITY
    }
}

/// A signed area in `(u, v)`, and a bound on how far rounding can have moved
/// it from the exact area of what it describes. Positive is anticlockwise,
/// with `u` to the right and `v` up.
///
/// The bound covers rounding in the arithmetic that made the value, given its
/// inputs as they are. It does not cover the inputs being wrong, such as an
/// angle that is only the nearest `f64` to a real one, or a point that
/// [`Curve2::evaluate`](crate::Curve2::evaluate) put a few ulps off.
///
/// [`winding`](Self::winding) judges the sign only when the value is larger
/// than the bound, as the exact `orient2d` filter does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignedArea {
    value: f64,
    bound: f64,
}

impl SignedArea {
    /// The area of nothing, with no rounding in it: value 0, bound 0.
    pub const ZERO: Self = Self {
        value: 0.0,
        bound: 0.0,
    };

    /// An area with the given value and bound. Nothing is checked; a bound
    /// should be zero or more, and [`winding`](Self::winding) refuses one
    /// that is not.
    pub const fn new(value: f64, bound: f64) -> Self {
        Self { value, bound }
    }

    /// The area as computed, in `f64`.
    pub fn value(self) -> f64 {
        self.value
    }

    /// The most the exact area can differ from [`value`](Self::value) because
    /// of rounding.
    pub fn bound(self) -> f64 {
        self.bound
    }

    /// `Some(CounterClockwise)` if `value > bound`, `Some(Clockwise)` if
    /// `-value > bound`, otherwise `None`: too thin to judge. `>` certifies a
    /// sign and `<=` refuses, the strictness of the `orient2d` filter, so a
    /// value equal to its bound is refused.
    ///
    /// A NaN or infinite value or bound also gives `None`: an area that
    /// overflowed refuses and never misjudges. So does a negative bound,
    /// which no rule here makes but [`new`](Self::new) does not check.
    pub fn winding(self) -> Option<Winding> {
        if !self.value.is_finite() || !self.bound.is_finite() || self.bound < 0.0 {
            None
        } else if self.value > self.bound {
            Some(Winding::CounterClockwise)
        } else if -self.value > self.bound {
            Some(Winding::Clockwise)
        } else {
            None
        }
    }

    /// The same area traversed the other way: the value negated, which is
    /// exact, and the bound unchanged.
    pub fn reversed(self) -> Self {
        Self {
            value: -self.value,
            bound: self.bound,
        }
    }

    /// The sum of two areas, with the bound widened for the addition's own
    /// rounding.
    ///
    /// `value = a + b` rounded, so it is off by at most `u |value|`, and
    /// `bound = (a.bound + b.bound + u |value|)(1 + 4u)`. The factor covers the
    /// rounding of the two additions and the product that make the bound: each
    /// can shave a relative `u` off, so `(1 - u)^3 (1 + 4u) >= 1`.
    ///
    /// Sum several areas left to right: the order changes the rounding.
    pub fn plus(self, other: Self) -> Self {
        let value = self.value + other.value;
        let bound = (self.bound + other.bound + U * value.abs()) * (1.0 + 4.0 * U);
        Self { value, bound }
    }

    /// The area of the closed polygon through `corners`, the last joined back
    /// to the first. Positive if it runs anticlockwise. Empty or one corner:
    /// [`ZERO`](Self::ZERO). Repeated corners add nothing.
    ///
    /// The polygon is measured from `corners[0]` so a loop far from the
    /// origin does not lose its digits: with `x_i = corners[i] - corners[0]`
    /// (rounded), `t_i = x_i.u * x_(i+1).v - x_i.v * x_(i+1).u` (indices modulo
    /// `n`), the value is `0.5 * sum t_i`, added in index order.
    ///
    /// Bound. Each `x_i` component is off by a relative `u` (a difference of
    /// doubles); each product by `u` more, and a product that underflows by up
    /// to `eta / 2`, `eta = 2^-1074`; the difference inside `t_i` by `u`; and
    /// the `n - 1` additions of the sum by `u` each. That is at most
    /// `n + 3` roundings on every term, so with the permanent
    /// `M = sum (|x_i.u x_(i+1).v| + |x_i.v x_(i+1).u|)` the error is at most
    /// `0.5 * gamma(n + 3) * M + (n + 1) * eta`, where
    /// `gamma(k) = k u / (1 - k u)`. The bound stored is
    /// `0.5 * gamma(n + 4) * M' * (1 + 2 gamma(n + 4)) + (2n + 2) * eta`, where
    /// `M'` is `M` as computed. The extra rounding in `gamma(n + 4)` and the
    /// factor cover `M'` falling short of `M` and the rounding of the bound
    /// itself; the `eta` terms are doubled for the same reason. Shewchuk's
    /// analysis of the `orient2d` filter, cited in design.md, is the model.
    ///
    /// A non-finite corner, or a difference or product that overflows, gives a
    /// value or bound that is NaN or infinite, which `winding` refuses.
    pub fn polygon(corners: &[Point2]) -> Self {
        let n = corners.len();
        if n < 2 {
            return Self::ZERO;
        }
        let origin = corners[0];
        let x = |i: usize| {
            let c = corners[i % n];
            (c.u - origin.u, c.v - origin.v)
        };
        let mut sum = 0.0;
        let mut permanent = 0.0;
        for i in 0..n {
            let (au, av) = x(i);
            let (bu, bv) = x(i + 1);
            let (p, q) = (au * bv, av * bu);
            sum += p - q;
            permanent += p.abs() + q.abs();
        }
        let g = gamma(n as f64 + 4.0);
        let bound = 0.5 * g * permanent * (1.0 + 2.0 * g) + (2.0 * n as f64 + 2.0) * ETA;
        Self {
            value: 0.5 * sum,
            bound,
        }
    }
}
/// The area between an arc `centre + cos t * start + sin t * quarter` over
/// `domain` and its chord, in the direction of increasing `t`.
///
/// Green's theorem on the arc and the chord back to its start gives the area
/// swept about the arc's own start, `1/2 integral (p - p(a)) x p' dt`. Writing
/// `p - centre = cos t * s + sin t * q`, the area swept about the centre is
/// `k/2 * dt`, `k = s x q`, `dt = b - a`, and the triangle centre, `p(a)`,
/// `p(b)` has area `k/2 * sin dt`, so the segment is `k/2 * (dt - sin dt)`. It
/// depends on neither the centre nor where the domain starts.
///
/// Bound: `0.5 * gamma(8) * Mk * (|dt| + |sin dt|) + 4 eta`, with
/// `Mk = |s.u q.v| + |s.v q.u|`. To first order in `u`, against
/// `Mk (|dt| + |sin dt|)`: rounding `dt` moves it by `u |dt|` and so `sin dt`
/// by as much again; `sin` is off by at most one ulp, `2u |sin dt|` (libm
/// gives no such promise in Rust, and a target with a worse `sin` must widen
/// this constant); together `2u`. The subtraction adds `u`, `k` two products
/// and a difference, `2u` of `Mk`, and the final product `u`: `6u` in all.
/// `gamma(8)` leaves `2u` for the second-order terms and the rounding of the
/// bound itself. `4 eta` covers an underflowing `k`: its error of up to `eta`
/// is multiplied by `|dt - sin dt| <= 2 pi` and halved, and the final product
/// adds half of `eta` more.
pub(crate) fn arc_chord_area(
    start: Vector2,
    quarter: Vector2,
    domain: ParameterRange,
) -> SignedArea {
    let dt = domain.end() - domain.start();
    let sin = dt.sin();
    let (p, q) = (start.u * quarter.v, start.v * quarter.u);
    let k = p - q;
    let mk = p.abs() + q.abs();
    let value = 0.5 * k * (dt - sin);
    let bound = 0.5 * gamma(8.0) * mk * (dt.abs() + sin.abs()) + 4.0 * ETA;
    SignedArea { value, bound }
}

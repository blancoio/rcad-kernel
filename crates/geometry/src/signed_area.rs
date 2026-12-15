use crate::{Point2, Vector2, Winding};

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
    /// Both bounds must be zero or more, as [`new`](Self::new) asks: a negative
    /// bound is not caught here, and can cancel the other's.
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

    /// The area between the arc `centre + cos(t) * start + sin(t) * quarter`,
    /// `t` over a range of length `sweep`, and its chord. Positive where the
    /// arc bulges to the right of the chord's direction of travel.
    ///
    /// The arc is the image of an arc of the unit circle under the map taking
    /// `(1, 0)` to `start` and `(0, 1)` to `quarter`, which scales areas by
    /// `d = start x quarter`; the unit segment of sweep `s` has area
    /// `(s - sin s) / 2`. So the value is `d * f / 2` with `f = s - sin s`.
    ///
    /// Bound, for `|s| <= 2 pi`. `f` carries the rounding of `sin` (taken as at
    /// most one ulp, `2u |sin s|`), of the subtraction (`u |f|`), and the error
    /// of `s` as given, which `f' = 1 - cos s <= 2` carries over: at most
    /// `8 u |s| + 2 u |f|` in all. `d` is the difference of two products, off
    /// by at most `gamma(3)` times their absolute sum, and by `4 eta` for
    /// underflow. The product `d f / 2` adds `2 u |d f|`. The bound is
    /// `(|d| e_f + |f| e_d + e_d e_f) / 2` plus that, widened by `1 + 8u` for
    /// its own rounding. An arc whose `d` overflows has a NaN or infinite value
    /// or bound, which [`winding`](Self::winding) refuses.
    pub(crate) fn segment(start: Vector2, quarter: Vector2, sweep: f64) -> Self {
        let (p, q) = (start.u * quarter.v, start.v * quarter.u);
        let d = p - q;
        let ed = gamma(3.0) * (p.abs() + q.abs()) + 4.0 * ETA;
        let f = sweep - sweep.sin();
        let ef = 8.0 * U * sweep.abs() + 2.0 * U * f.abs();
        let value = 0.5 * d * f;
        let bound = (0.5 * (d.abs() * ef + f.abs() * ed + ed * ef) + 2.0 * U * (d * f).abs())
            * (1.0 + 8.0 * U)
            + ETA;
        Self { value, bound }
    }
}

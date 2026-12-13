//! Numbers with the precision of an `f64` and a much wider range, for weights
//! further apart than an `f64` can hold as a ratio.

/// The arithmetic a formula needs, so that it can be written once and run on
/// `f64`, or on [`Wide`] where an `f64` would overflow or underflow on the way.
pub(crate) trait Real: Copy {
    const ZERO: Self;
    /// `x`, exactly. `x` is finite.
    fn of(x: f64) -> Self;
    fn add(self, other: Self) -> Self;
    fn sub(self, other: Self) -> Self;
    fn mul(self, other: Self) -> Self;
    /// `other` is not 0.
    fn div(self, other: Self) -> Self;
    /// `self > other`, for numbers that are not negative.
    fn exceeds(self, other: Self) -> bool;
    /// The nearest `f64`: infinite if it is too large for one.
    fn to_f64(self) -> f64;
}

impl Real for f64 {
    const ZERO: Self = 0.0;
    fn of(x: f64) -> Self {
        x
    }
    fn add(self, other: Self) -> Self {
        self + other
    }
    fn sub(self, other: Self) -> Self {
        self - other
    }
    fn mul(self, other: Self) -> Self {
        self * other
    }
    fn div(self, other: Self) -> Self {
        self / other
    }
    fn exceeds(self, other: Self) -> bool {
        self > other
    }
    fn to_f64(self) -> f64 {
        self
    }
}

/// A number `m * 2^e` that is 0 or has `1 <= |m| < 2`. Each operation rounds
/// `m` as an `f64` operation would, however large or small the number is, so
/// long as `e` fits. The formulas here take `f64`s through at most a few
/// hundred products and quotients, which keeps `|e|` under a million.
#[derive(Clone, Copy)]
pub(crate) struct Wide {
    m: f64,
    e: i32,
}

impl Wide {
    /// `self / sum` as an `f64`, for numbers that are not negative and a `sum`
    /// that has `self` as a part and is not 0. It is in `[0, 1]`.
    pub(crate) fn over(self, sum: Self) -> f64 {
        if self.m == 0.0 {
            return 0.0;
        }
        // `self <= sum`, so `self.e <= sum.e`.
        scale_down(self.m / sum.m, sum.e - self.e)
    }
}

impl Real for Wide {
    const ZERO: Self = Self { m: 0.0, e: 0 };

    fn of(x: f64) -> Self {
        if x == 0.0 {
            return Self::ZERO;
        }
        // A subnormal is first made normal, by 2^64, exactly.
        let (x, shift) = if x.abs() < f64::MIN_POSITIVE {
            (x * 18_446_744_073_709_551_616.0, -64)
        } else {
            (x, 0)
        };
        let bits = x.to_bits();
        Self {
            m: f64::from_bits((bits & !EXPONENT_BITS) | 1.0_f64.to_bits()),
            e: ((bits & EXPONENT_BITS) >> 52) as i32 - 1023 + shift,
        }
    }

    fn add(self, other: Self) -> Self {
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
        let m = Self::of(big.m + scale_down(small.m, big.e - small.e));
        if m.m == 0.0 {
            return m;
        }
        Self {
            m: m.m,
            e: m.e + big.e,
        }
    }

    fn sub(self, other: Self) -> Self {
        self.add(Self {
            m: -other.m,
            e: other.e,
        })
    }

    fn mul(self, other: Self) -> Self {
        // A product of size in [1, 4), or 0.
        let m = Self::of(self.m * other.m);
        if m.m == 0.0 {
            return m;
        }
        Self {
            m: m.m,
            e: m.e + self.e + other.e,
        }
    }

    fn div(self, other: Self) -> Self {
        // A quotient of size in (1/2, 2), or 0.
        let m = Self::of(self.m / other.m);
        if m.m == 0.0 {
            return m;
        }
        Self {
            m: m.m,
            e: m.e + self.e - other.e,
        }
    }

    fn exceeds(self, other: Self) -> bool {
        if self.m == 0.0 || other.m == 0.0 {
            return self.m > other.m;
        }
        (self.e, self.m) > (other.e, other.m)
    }

    fn to_f64(self) -> f64 {
        if self.e > 1023 {
            self.m * f64::INFINITY
        } else if self.e >= -1022 {
            self.m * f64::from_bits(((self.e + 1023) as u64) << 52)
        } else {
            // First to the smallest normal exponent, exactly, so that the
            // step into the subnormals is the only one that rounds. Below
            // 2^-1075 the result is 0.
            scale_down(self.m * f64::MIN_POSITIVE, -1022 - self.e)
        }
    }
}

/// The exponent bits of an `f64`.
const EXPONENT_BITS: u64 = 0x7ff << 52;

/// `x * 2^-n` for `|x| < 2` and `n >= 0`; 0 for an `n` past the range of a
/// normal power of two, where the result is below 2^-1021. In a sum that is
/// far below rounding. As a share of a point ([`Wide::over`]) it shows only
/// beside a point about 2^970 times larger or more.
fn scale_down(x: f64, n: i32) -> f64 {
    if n > 1022 {
        return 0.0;
    }
    x * f64::from_bits(((1023 - n) as u64) << 52)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: [f64; 12] = [
        5e-324,
        1.5e-323,
        2.225073858507201e-308,
        f64::MIN_POSITIVE,
        1e-200,
        0.1,
        1.0,
        1.9999999999999998,
        3.0,
        1e200,
        8.98846567431158e307,
        f64::MAX,
    ];

    fn signed() -> impl Iterator<Item = f64> {
        EDGES.into_iter().flat_map(|x| [x, -x]).chain([0.0])
    }

    #[test]
    fn every_f64_comes_back() {
        for x in signed() {
            assert_eq!(Wide::of(x).to_f64(), x);
        }
    }

    // Where the `f64` result is normal, or exact, it is the same.
    #[test]
    fn operations_agree_with_f64_where_it_has_the_range() {
        let same = |wide: Wide, plain: f64, what: &str| {
            if plain.is_normal() {
                assert_eq!(wide.to_f64(), plain, "{what}");
            }
        };
        for a in signed() {
            for b in signed() {
                let (x, y) = (Wide::of(a), Wide::of(b));
                same(x.add(y), a + b, &format!("{a:e} + {b:e}"));
                same(x.sub(y), a - b, &format!("{a:e} - {b:e}"));
                same(x.mul(y), a * b, &format!("{a:e} * {b:e}"));
                if b != 0.0 {
                    same(x.div(y), a / b, &format!("{a:e} / {b:e}"));
                }
            }
        }
        assert_eq!(Wide::of(0.1).sub(Wide::of(0.1)).to_f64(), 0.0);
    }

    #[test]
    fn products_outside_the_range_of_an_f64_come_back_into_it() {
        let (big, small) = (Wide::of(f64::MAX), Wide::of(-5e-324));
        assert_eq!(big.mul(big).div(big).to_f64(), f64::MAX);
        assert_eq!(small.mul(small).div(small).to_f64(), -5e-324);
        assert_eq!(big.mul(big).to_f64(), f64::INFINITY);
        assert_eq!(small.mul(big).mul(big).mul(big).to_f64(), f64::NEG_INFINITY);
        assert_eq!(small.mul(small).to_f64(), 0.0);
    }

    #[test]
    fn exceeds_agrees_with_f64() {
        let values = || EDGES.into_iter().chain([0.0]);
        for a in values() {
            for b in values() {
                assert_eq!(a.exceeds(b), a > b, "{a:e} > {b:e}");
                let wide = Wide::of(a).exceeds(Wide::of(b));
                assert_eq!(wide, a > b, "{a:e} > {b:e}");
            }
        }
    }

    #[test]
    fn exceeds_orders_numbers_outside_the_range_of_an_f64() {
        let (big, small) = (Wide::of(f64::MAX), Wide::of(5e-324));
        for (more, less) in [
            (big.mul(big), big),
            (small, small.mul(small)),
            (big.mul(big), small.mul(small)),
            (small.mul(small), Wide::ZERO),
        ] {
            assert!(more.exceeds(less) && !less.exceeds(more));
            assert!(!more.exceeds(more) && !less.exceeds(less));
        }
    }
}

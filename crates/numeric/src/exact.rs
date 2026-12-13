//! Exact integer arithmetic on `f64` values, for the cases a floating-point
//! shortcut cannot settle.
//!
//! Every finite `f64` is an integer times a power of two. Given the lowest
//! such power among a set of values, each value is an integer multiple of
//! it, so sums, differences and products of those integers are the true
//! results scaled by a positive power of two: same sign, no rounding, no
//! overflow. The integers are only as long as the values' exponents are far
//! apart, so ordinary coordinates give integers of a word or two.

use crate::Sign;
use std::cmp::Ordering;

/// An integer of any size.
///
/// The magnitude is in base 2^32, least significant limb first, with no
/// zero limbs at the top, so zero has no limbs and is never negative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Int {
    negative: bool,
    limbs: Vec<u32>,
}

/// `x` as `(m, e)` with `x = ±m * 2^e` and `m` odd, or `(0, 0)` for zero.
/// `x` must be finite.
fn decompose(x: f64) -> (u64, i32) {
    let bits = x.abs().to_bits();
    let biased = (bits >> 52) as i32;
    let fraction = bits & ((1 << 52) - 1);
    let (m, e) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1 << 52), biased - 1075)
    };
    if m == 0 {
        return (0, 0);
    }
    let zeros = m.trailing_zeros();
    (m >> zeros, e + zeros as i32)
}

/// The lowest power of two that every one of `values` is a multiple of.
/// The values must be finite. All zero gives 0.
pub(crate) fn common_exponent(values: &[f64]) -> i32 {
    values
        .iter()
        .filter(|x| **x != 0.0)
        .map(|x| decompose(*x).1)
        .min()
        .unwrap_or(0)
}

impl Int {
    /// `x / 2^base` as an integer. `x` must be finite and a multiple of
    /// `2^base`, which [`common_exponent`] guarantees.
    pub(crate) fn from_f64(x: f64, base: i32) -> Int {
        let (m, e) = decompose(x);
        if m == 0 {
            return Int::zero();
        }
        debug_assert!(e >= base);
        let shift = (e - base) as usize;
        let mut limbs = vec![0u32; shift / 32];
        let (low, high) = (m << (shift % 32), m.checked_shr(64 - (shift % 32) as u32));
        limbs.push(low as u32);
        limbs.push((low >> 32) as u32);
        limbs.push(high.unwrap_or(0) as u32);
        let mut int = Int {
            negative: x < 0.0,
            limbs,
        };
        int.trim();
        int
    }

    fn zero() -> Int {
        Int {
            negative: false,
            limbs: Vec::new(),
        }
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
        if self.limbs.is_empty() {
            self.negative = false;
        }
    }

    pub(crate) fn sign(&self) -> Sign {
        match (self.limbs.is_empty(), self.negative) {
            (true, _) => Sign::Zero,
            (false, true) => Sign::Negative,
            (false, false) => Sign::Positive,
        }
    }

    pub(crate) fn add(&self, other: &Int) -> Int {
        if self.negative == other.negative {
            let mut sum = Int {
                negative: self.negative,
                limbs: add_magnitudes(&self.limbs, &other.limbs),
            };
            sum.trim();
            return sum;
        }
        // Opposite signs: the larger magnitude decides the sign.
        let (larger, smaller) = match compare_magnitudes(&self.limbs, &other.limbs) {
            Ordering::Equal => return Int::zero(),
            Ordering::Greater => (self, other),
            Ordering::Less => (other, self),
        };
        let mut difference = Int {
            negative: larger.negative,
            limbs: subtract_magnitudes(&larger.limbs, &smaller.limbs),
        };
        difference.trim();
        difference
    }

    pub(crate) fn sub(&self, other: &Int) -> Int {
        self.add(&other.negated())
    }

    pub(crate) fn mul(&self, other: &Int) -> Int {
        if self.limbs.is_empty() || other.limbs.is_empty() {
            return Int::zero();
        }
        let mut limbs = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &x) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &y) in other.limbs.iter().enumerate() {
                // At most (2^32 - 1)^2 + 2 * (2^32 - 1) = 2^64 - 1: no overflow.
                let t = u64::from(x) * u64::from(y) + u64::from(limbs[i + j]) + carry;
                limbs[i + j] = t as u32;
                carry = t >> 32;
            }
            limbs[i + other.limbs.len()] = carry as u32;
        }
        let mut product = Int {
            negative: self.negative != other.negative,
            limbs,
        };
        product.trim();
        product
    }

    fn negated(&self) -> Int {
        Int {
            negative: !self.negative && !self.limbs.is_empty(),
            limbs: self.limbs.clone(),
        }
    }
}

fn compare_magnitudes(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_magnitudes(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut sum = Vec::with_capacity(long.len() + 1);
    let mut carry = 0u64;
    for (i, &x) in long.iter().enumerate() {
        let t = u64::from(x) + u64::from(short.get(i).copied().unwrap_or(0)) + carry;
        sum.push(t as u32);
        carry = t >> 32;
    }
    sum.push(carry as u32);
    sum
}

/// `a - b`, where `a` is at least `b`.
fn subtract_magnitudes(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut difference = Vec::with_capacity(a.len());
    let mut borrow = 0i64;
    for (i, &x) in a.iter().enumerate() {
        let mut t = i64::from(x) - i64::from(b.get(i).copied().unwrap_or(0)) - borrow;
        borrow = i64::from(t < 0);
        t += borrow << 32;
        difference.push(t as u32);
    }
    debug_assert_eq!(borrow, 0);
    difference
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(x: f64) -> Int {
        Int::from_f64(x, common_exponent(&[x]).min(0))
    }

    /// Converts back, for values small enough to be exact in an i128.
    fn value(x: &Int) -> i128 {
        let magnitude = x
            .limbs
            .iter()
            .rev()
            .fold(0i128, |acc, &limb| (acc << 32) | i128::from(limb));
        if x.negative { -magnitude } else { magnitude }
    }

    #[test]
    fn decompose_takes_out_every_factor_of_two() {
        assert_eq!(decompose(0.0), (0, 0));
        assert_eq!(decompose(-0.0), (0, 0));
        assert_eq!(decompose(1.0), (1, 0));
        assert_eq!(decompose(12.0), (3, 2));
        assert_eq!(decompose(-0.375), (3, -3));
        assert_eq!(decompose(f64::from_bits(1)), (1, -1074));
        assert_eq!(decompose(f64::MAX), ((1 << 53) - 1, 971));
        let smallest_normal = f64::MIN_POSITIVE;
        assert_eq!(decompose(smallest_normal), (1, -1022));
    }

    #[test]
    fn the_common_exponent_is_the_lowest() {
        assert_eq!(common_exponent(&[]), 0);
        assert_eq!(common_exponent(&[0.0, -0.0]), 0);
        assert_eq!(common_exponent(&[12.0, 0.0, 0.375]), -3);
        assert_eq!(common_exponent(&[f64::MAX, f64::from_bits(1)]), -1074);
    }

    #[test]
    fn arithmetic_matches_i128() {
        let values = [
            0.0,
            1.0,
            -1.0,
            3.0,
            -7.0,
            4294967295.0,
            4294967296.0,
            -4294967297.0,
            9007199254740991.0,
            -18014398509481984.0,
        ];
        for &x in &values {
            for &y in &values {
                let (a, b) = (int(x), int(y));
                let (vx, vy) = (x as i128, y as i128);
                assert_eq!(value(&a.add(&b)), vx + vy, "{x} + {y}");
                assert_eq!(value(&a.sub(&b)), vx - vy, "{x} - {y}");
                assert_eq!(value(&a.mul(&b)), vx * vy, "{x} * {y}");
            }
        }
    }

    #[test]
    fn zero_is_never_negative() {
        let (a, b) = (int(-5.0), int(5.0));
        assert_eq!(a.add(&b), Int::zero());
        assert_eq!(a.mul(&Int::zero()), Int::zero());
        assert_eq!(Int::zero().negated(), Int::zero());
        assert_eq!(a.add(&b).sign(), Sign::Zero);
    }

    #[test]
    fn the_whole_range_fits() {
        let base = common_exponent(&[f64::MAX, f64::from_bits(1)]);
        let (max, tiny) = (
            Int::from_f64(f64::MAX, base),
            Int::from_f64(f64::from_bits(1), base),
        );
        // MAX / 2^-1074 needs 971 + 1074 + 53 = 2098 bits: 66 limbs.
        assert_eq!(max.limbs.len(), 66);
        assert_eq!(value(&tiny), 1);
        assert_eq!(max.sub(&max.add(&tiny)).sign(), Sign::Negative);
        assert_eq!(max.mul(&max).sub(&max.mul(&max)).sign(), Sign::Zero);
    }
}

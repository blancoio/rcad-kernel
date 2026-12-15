//! Exact comparison of two sums of dot products.
//!
//! The order of `sum a_j . b_j` against `sum a_j . c_j` is the sign of
//! `sum a_j . (b_j - c_j)`, and every value is an integer times a power of two, so the sign
//! is found on integers ([`crate::exact::Int`]): no rounding, no overflow, no underflow. The
//! comparison costs one pass of integer products, whose length depends on how far apart the
//! values' exponents are; ordinary coordinates give integers of a word or two.

use crate::Sign;
use crate::exact::{self, Int};
use std::cmp::Ordering;

/// The order of `sum_j a[j] . b[j]` against `sum_j a[j] . c[j]`, in exact arithmetic.
///
/// `Less` if the first sum is less than the second, `Equal` if they are equal as real numbers,
/// `Greater` otherwise: the sums are never rounded, whatever overflows, underflows or is
/// absorbed in `f64`. An empty list gives `Some(Equal)`, and `-0.0` counts as `0`.
///
/// `None` if a value is NaN or infinite, or if the three lists differ in length.
pub fn compare_dot_sums(a: &[[f64; 3]], b: &[[f64; 3]], c: &[[f64; 3]]) -> Option<Ordering> {
    if a.len() != b.len() || a.len() != c.len() {
        return None;
    }
    if a.iter().chain(b).chain(c).flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let values: Vec<f64> = a.iter().chain(b).chain(c).flatten().copied().collect();
    let base = exact::common_exponent(&values);
    let int = |x: f64| Int::from_f64(x, base);
    let mut difference = Int::from_f64(0.0, base);
    for ((a, b), c) in a.iter().zip(b).zip(c) {
        for i in 0..3 {
            let gap = int(b[i]).sub(&int(c[i]));
            difference = difference.add(&int(a[i]).mul(&gap));
        }
    }
    Some(match difference.sign() {
        Sign::Negative => Ordering::Less,
        Sign::Zero => Ordering::Equal,
        Sign::Positive => Ordering::Greater,
    })
}

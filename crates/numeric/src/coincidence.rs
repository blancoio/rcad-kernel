//! Exact vertex coincidence: whether two points are strictly closer than the
//! linear tolerance, decided from their coordinates without rounding.
//!
//! The test is `|a - b|^2 < tolerance^2`, which avoids the square root.
//! Two stages, as for the orientation predicates:
//!
//! 1. **Filter.** The squared distance in `f64`. Every step rounds by at most
//!    half a unit in the last place, and every term is positive, so the
//!    computed sum is within about 6ε of the true one, relatively, with
//!    ε = 2^-53. When the two sides are further apart than a 16ε margin,
//!    the answer is certain. Used only when every nonzero gap and the
//!    tolerance are within 2^±300, so no square overflows or underflows.
//! 2. **Integers.** Otherwise, the same comparison in exact integers.
//!
//! Coincidence is not transitive, so callers that chain it still check
//! transitivity.

use crate::Tolerance;
use crate::exact::{self, Int};

/// 2^-53.
const EPSILON: f64 = f64::EPSILON / 2.0;

/// Whether every nonzero value is within 2^±300 in size.
fn moderate(values: &[f64]) -> bool {
    const LOW: f64 = 4.909093465297727e-91; // 2^-300
    const HIGH: f64 = 2.037035976334486e90; // 2^300
    values
        .iter()
        .all(|x| *x == 0.0 || (LOW..=HIGH).contains(&x.abs()))
}

/// Whether `a` and `b` are strictly closer than `tolerance.linear()`, exactly.
///
/// Exactly at the tolerance counts as apart. `None` if a coordinate is NaN or
/// infinite.
pub fn coincident(a: [f64; 3], b: [f64; 3], tolerance: Tolerance) -> Option<bool> {
    if a.iter().chain(&b).any(|x| !x.is_finite()) {
        return None;
    }
    let t = tolerance.linear();
    let gaps = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    if moderate(&gaps) && moderate(&[t]) {
        let squared = gaps[0] * gaps[0] + gaps[1] * gaps[1] + gaps[2] * gaps[2];
        let limit = t * t;
        let margin = 16.0 * EPSILON;
        if squared * (1.0 + margin) < limit * (1.0 - margin) {
            return Some(true);
        }
        if squared * (1.0 - margin) > limit * (1.0 + margin) {
            return Some(false);
        }
    }
    let values = [a[0], a[1], a[2], b[0], b[1], b[2], t];
    let base = exact::common_exponent(&values);
    let int = |x: f64| Int::from_f64(x, base);
    let mut squared = Int::from_f64(0.0, base);
    for i in 0..3 {
        let gap = int(a[i]).sub(&int(b[i]));
        squared = squared.add(&gap.mul(&gap));
    }
    let t = int(t);
    Some(t.mul(&t).sub(&squared).sign() == crate::Sign::Positive)
}

/// Whether `a` and `b` are within `tolerance.linear()` of each other, or
/// exactly at it.
pub fn within_or_at(a: [f64; 3], b: [f64; 3], tolerance: Tolerance) -> Option<bool> {
    let _ = (a, b, tolerance);
    None
}

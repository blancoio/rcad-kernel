//! Orientation predicates: which side of a line or plane a point is on.
//!
//! The answers are exact: the sign of the true determinant of the given
//! coordinates, for every finite input. Two stages, after Shewchuk,
//! "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric
//! Predicates" (1997):
//!
//! 1. **Filter.** The determinant in plain `f64`, and a bound on its
//!    rounding error from the paper's analysis. When the value is further
//!    from zero than the bound, its sign is the true sign. Almost every
//!    input that is not close to degenerate stops here.
//! 2. **Exact.** Otherwise, the determinant in integers ([`crate::exact`]),
//!    with no rounding at all.
//!
//! The paper's own exact stage, floating-point expansions, is exact only if
//! nothing overflows or underflows. The integer stage has no such limit,
//! which is why it is used here (docs/decisions.md). The filter is used only
//! where its bound holds: every nonzero difference between `[2^-300,
//! 2^300]` in size, so no product of up to three overflows or underflows.

use crate::exact::{self, Int};

/// The sign of an orientation determinant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    Negative,
    Zero,
    Positive,
}

/// 2^-53, the paper's epsilon: half a unit in the last place of 1.
const EPSILON: f64 = f64::EPSILON / 2.0;

/// Whether every nonzero value is between 2^-300 and 2^300 in size, so that
/// products of up to three of them neither overflow nor underflow. False for
/// a non-finite value.
fn in_filter_range(values: &[f64]) -> bool {
    const LOW: f64 = 4.909093465297727e-91; // 2^-300
    const HIGH: f64 = 2.037035976334486e90; // 2^300
    values
        .iter()
        .all(|x| *x == 0.0 || (LOW..=HIGH).contains(&x.abs()))
}

/// The sign of `det` if it is further from zero than `bound`.
fn filtered(det: f64, bound: f64) -> Option<Sign> {
    if det > bound {
        Some(Sign::Positive)
    } else if -det > bound {
        Some(Sign::Negative)
    } else {
        None
    }
}

/// Whether `a`, `b`, `c` turn anticlockwise ([`Sign::Positive`]), clockwise
/// ([`Sign::Negative`]), or lie on one line ([`Sign::Zero`]). Equivalently,
/// which side of the line from `a` to `b` `c` is on: positive to the left.
///
/// Exact for every finite input. `None` only if a coordinate is NaN or
/// infinite.
pub fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Option<Sign> {
    if [a, b, c].iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let differences = [a[0] - c[0], a[1] - c[1], b[0] - c[0], b[1] - c[1]];
    if in_filter_range(&differences) {
        let [acx, acy, bcx, bcy] = differences;
        let (left, right) = (acx * bcy, acy * bcx);
        // The paper bounds the error by (3ε + 16ε²)(|left| + |right|). 4ε
        // covers that and the rounding in computing the bound itself.
        let bound = 4.0 * EPSILON * (left.abs() + right.abs());
        if let Some(sign) = filtered(left - right, bound) {
            return Some(sign);
        }
    }
    let coordinates = [a[0], a[1], b[0], b[1], c[0], c[1]];
    let base = exact::common_exponent(&coordinates);
    let [ax, ay, bx, by, cx, cy] = coordinates.map(|x| Int::from_f64(x, base));
    let (acx, acy, bcx, bcy) = (ax.sub(&cx), ay.sub(&cy), bx.sub(&cx), by.sub(&cy));
    Some(acx.mul(&bcy).sub(&acy.mul(&bcx)).sign())
}

/// Which side of the plane through `a`, `b`, `c` `d` is on: positive on the
/// side `(b - a) × (c - a)` points to, from which `a`, `b`, `c` turn
/// anticlockwise; zero if all four lie in one plane.
///
/// Exact for every finite input. `None` only if a coordinate is NaN or
/// infinite.
pub fn orient3d(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Option<Sign> {
    if [a, b, c, d].iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let minus_d = |p: [f64; 3]| [p[0] - d[0], p[1] - d[1], p[2] - d[2]];
    let ([ax, ay, az], [bx, by, bz], [cx, cy, cz]) = (minus_d(a), minus_d(b), minus_d(c));
    if in_filter_range(&[ax, ay, az, bx, by, bz, cx, cy, cz]) {
        // The determinant of the rows a - d, b - d, c - d, which is positive
        // when `d` is on the other side, so negated at the end.
        let det = ax * (by * cz - bz * cy) + bx * (cy * az - cz * ay) + cx * (ay * bz - az * by);
        let permanent = ax.abs() * ((by * cz).abs() + (bz * cy).abs())
            + bx.abs() * ((cy * az).abs() + (cz * ay).abs())
            + cx.abs() * ((ay * bz).abs() + (az * by).abs());
        // The paper bounds the error by (7ε + 56ε²) times the permanent. 8ε
        // covers that and the rounding in computing the permanent.
        if let Some(sign) = filtered(-det, 8.0 * EPSILON * permanent) {
            return Some(sign);
        }
    }
    let points = [a, b, c, d];
    let base = exact::common_exponent(points.as_flattened());
    let [a, b, c, d] = points.map(|p| p.map(|x| Int::from_f64(x, base)));
    let minus_d = |p: &[Int; 3]| [p[0].sub(&d[0]), p[1].sub(&d[1]), p[2].sub(&d[2])];
    let ([ax, ay, az], [bx, by, bz], [cx, cy, cz]) = (minus_d(&a), minus_d(&b), minus_d(&c));
    let det = ax
        .mul(&by.mul(&cz).sub(&bz.mul(&cy)))
        .add(&bx.mul(&cy.mul(&az).sub(&cz.mul(&ay))))
        .add(&cx.mul(&ay.mul(&bz).sub(&az.mul(&by))));
    Some(flip(det.sign()))
}

fn flip(sign: Sign) -> Sign {
    match sign {
        Sign::Negative => Sign::Positive,
        Sign::Zero => Sign::Zero,
        Sign::Positive => Sign::Negative,
    }
}

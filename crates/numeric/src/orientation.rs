//! Orientation predicates: which side of a line or plane a point is on.
//!
//! Phase 1 computes them in plain `f64`, on the differences between the
//! points, rescaled by a power of two so the largest is near 1. A power of
//! two scales exactly and leaves every rounding as it was, but keeps the
//! products from overflowing or underflowing, so the size of the input
//! does not change the answer: a right triangle 1e-300 across is as clear
//! as one 1e300 across.
//!
//! The answer can still be wrong, as a wrong sign or a false zero, where the
//! input is close to degenerate: when the determinant is small next to the
//! rounding in its terms. Task 14b's corpus records such cases. It can also
//! be wrong when the differences span more than about 2^1000 between them,
//! since the smallest then underflow once rescaled; that too is a degenerate
//! shape, a sliver far thinner than it is long. Phase 2 makes the sign exact
//! behind these same signatures (see docs/design.md); the rescaling stays,
//! since the exact method assumes its products neither overflow nor
//! underflow.

/// The sign of an orientation determinant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    Negative,
    Zero,
    Positive,
}

/// The sign of `det`, or `None` if it is NaN or overflowed.
fn sign(det: f64) -> Option<Sign> {
    if !det.is_finite() {
        None
    } else if det > 0.0 {
        Some(Sign::Positive)
    } else if det < 0.0 {
        Some(Sign::Negative)
    } else {
        Some(Sign::Zero)
    }
}

/// `2^e` for `e` from -1022 to 1023, the normal range.
fn power_of_two(e: i32) -> f64 {
    debug_assert!((-1022..=1023).contains(&e));
    f64::from_bits(((e + 1023) as u64) << 52)
}

/// The exponent of the highest bit of `x`, which must be finite and not
/// zero: `x / 2^e` is in `[1, 2)`. Subnormals included.
fn exponent(x: f64) -> i32 {
    let bits = x.abs().to_bits();
    let biased = (bits >> 52) as i32;
    if biased == 0 {
        // Subnormal: the value is fraction * 2^-1074.
        -1074 + (63 - bits.leading_zeros() as i32)
    } else {
        biased - 1023
    }
}

/// `values` scaled by one power of two so that the largest is in `[1, 2)`,
/// or `None` if one is not finite. All zero stays all zero.
fn rescaled<const N: usize>(values: [f64; N]) -> Option<[f64; N]> {
    if values.iter().any(|x| !x.is_finite()) {
        return None;
    }
    let largest = values.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    if largest == 0.0 {
        return Some(values);
    }
    // In two steps, since the whole shift can be outside the normal range.
    let shift = -exponent(largest);
    let (first, second) = (shift / 2, shift - shift / 2);
    let (first, second) = (power_of_two(first), power_of_two(second));
    Some(values.map(|x| x * first * second))
}

/// Whether `a`, `b`, `c` turn anticlockwise ([`Sign::Positive`]), clockwise
/// ([`Sign::Negative`]), or lie on one line ([`Sign::Zero`]). Equivalently,
/// which side of the line from `a` to `b` `c` is on: positive to the left.
///
/// `None` if a coordinate is not finite, or one of `a` or `b` differs from
/// `c` by more than an `f64` holds.
pub fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Option<Sign> {
    if [a, b, c].iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let [acx, acy, bcx, bcy] = rescaled([a[0] - c[0], a[1] - c[1], b[0] - c[0], b[1] - c[1]])?;
    sign(acx * bcy - acy * bcx)
}

/// Which side of the plane through `a`, `b`, `c` `d` is on: positive on the
/// side `(b - a) × (c - a)` points to, from which `a`, `b`, `c` turn
/// anticlockwise; zero if all four lie in one plane.
///
/// `None` if a coordinate is not finite, or one of `a`, `b` or `c` differs
/// from `d` by more than an `f64` holds.
pub fn orient3d(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Option<Sign> {
    if [a, b, c, d].iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let minus_d = |p: [f64; 3]| [p[0] - d[0], p[1] - d[1], p[2] - d[2]];
    let ([ax, ay, az], [bx, by, bz], [cx, cy, cz]) = (minus_d(a), minus_d(b), minus_d(c));
    let [ax, ay, az, bx, by, bz, cx, cy, cz] = rescaled([ax, ay, az, bx, by, bz, cx, cy, cz])?;
    // The determinant of the rows a - d, b - d, c - d, which is positive when
    // `d` is on the other side, so negated.
    let det = ax * (by * cz - bz * cy) + bx * (cy * az - cz * ay) + cx * (ay * bz - az * by);
    sign(-det)
}

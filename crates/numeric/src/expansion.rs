//! Exact sums of products in floating point, after Shewchuk, "Adaptive
//! Precision Floating-Point Arithmetic and Fast Robust Geometric
//! Predicates" (1997).
//!
//! An expansion is a sum of `f64` components that do not overlap, smallest
//! first. Its sign is the sign of its largest component. Products of two or
//! three values become exact expansions with a fused multiply-add, and
//! [`grow`] adds a value to an expansion without rounding.
//!
//! This is exact only if nothing overflows and every exact intermediate is a
//! multiple of the smallest subnormal. Both hold when every nonzero input is
//! between 2^-300 and 2^300 in size: a product of three is then below
//! 2^900, and a multiple of 2^-1056, since each input is a multiple of
//! 2^-352. Callers check that first.

use crate::Sign;

/// `a + b` as `(sum, error)`, exactly: `a + b = sum + error`.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let b_part = sum - a;
    let a_part = sum - b_part;
    (sum, (a - a_part) + (b - b_part))
}

/// `a * b` as `(product, error)`, exactly. A fused multiply-add rounds
/// once, so `a * b - product` comes out exact.
fn two_product(a: f64, b: f64) -> (f64, f64) {
    let product = a * b;
    (product, a.mul_add(b, -product))
}

/// Adds `b` to `expansion` exactly, dropping zero components.
fn grow(expansion: &mut Vec<f64>, b: f64) {
    let mut carry = b;
    let mut kept = 0;
    for i in 0..expansion.len() {
        let (sum, error) = two_sum(carry, expansion[i]);
        carry = sum;
        if error != 0.0 {
            expansion[kept] = error;
            kept += 1;
        }
    }
    expansion.truncate(kept);
    if carry != 0.0 {
        expansion.push(carry);
    }
}

/// Adds `sign * x * y * z` to `expansion` exactly.
fn add_product(expansion: &mut Vec<f64>, sign: f64, x: f64, y: f64, z: f64) {
    let (p, e) = two_product(sign * x, y);
    for part in [p, e] {
        let (q, f) = two_product(part, z);
        grow(expansion, q);
        grow(expansion, f);
    }
}

fn sign(expansion: &[f64]) -> Sign {
    match expansion.last() {
        None => Sign::Zero,
        Some(x) if *x > 0.0 => Sign::Positive,
        Some(_) => Sign::Negative,
    }
}

/// The sign of `(ax - cx)(by - cy) - (ay - cy)(bx - cx)`, expanded into
/// products of coordinates; the `cx * cy` terms cancel.
pub(crate) fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Sign {
    let mut e = Vec::with_capacity(16);
    for (s, x, y) in [
        (1.0, a[0], b[1]),
        (-1.0, a[0], c[1]),
        (-1.0, c[0], b[1]),
        (-1.0, a[1], b[0]),
        (1.0, a[1], c[0]),
        (1.0, c[1], b[0]),
    ] {
        add_product(&mut e, s, x, y, 1.0);
    }
    sign(&e)
}

/// The sign of the determinant with rows `p`, `q`, `r`, added to `e` with
/// the given sign.
fn add_det3(e: &mut Vec<f64>, s: f64, p: [f64; 3], q: [f64; 3], r: [f64; 3]) {
    add_product(e, s, p[0], q[1], r[2]);
    add_product(e, -s, p[0], q[2], r[1]);
    add_product(e, s, p[1], q[2], r[0]);
    add_product(e, -s, p[1], q[0], r[2]);
    add_product(e, s, p[2], q[0], r[1]);
    add_product(e, -s, p[2], q[1], r[0]);
}

/// The sign of the determinant with rows `a - d`, `b - d`, `c - d`. Each row
/// is linear, and any determinant with `d` in two rows is zero, so it is
/// `|a b c| - |d b c| - |a d c| - |a b d|`.
pub(crate) fn det3(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Sign {
    let mut e = Vec::with_capacity(64);
    add_det3(&mut e, 1.0, a, b, c);
    add_det3(&mut e, -1.0, d, b, c);
    add_det3(&mut e, -1.0, a, d, c);
    add_det3(&mut e, -1.0, a, b, d);
    sign(&e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_sum_and_two_product_are_exact() {
        let u = f64::EPSILON / 2.0;
        assert_eq!(two_sum(1.0, u), (1.0, u));
        assert_eq!(two_sum(1.0, -1.0), (0.0, 0.0));
        let (p, e) = two_product(1.0 + 2.0 * u, 1.0 + 2.0 * u);
        // (1 + 2u)^2 = 1 + 4u + 4u^2.
        assert_eq!((p, e), (1.0 + 4.0 * u, 4.0 * u * u));
    }

    #[test]
    fn grow_keeps_every_bit() {
        let u = f64::EPSILON / 2.0;
        let mut e = Vec::new();
        for x in [1.0, u * u, -1.0, u * u * u] {
            grow(&mut e, x);
        }
        // 1 + u^2 - 1 + u^3: only the tiny parts are left.
        assert_eq!(e, vec![u * u * u, u * u]);
        grow(&mut e, -u * u);
        grow(&mut e, -u * u * u);
        assert_eq!(sign(&e), Sign::Zero);
    }
}

//! Orientation predicates: which side of a line or plane a point is on.
//!
//! Phase 1 computes them in plain `f64`. The sign is right whenever the
//! determinant is computed without rounding, which covers inputs well away
//! from degenerate and many exactly on it. Close to degenerate, rounding can
//! give the wrong sign, or zero for a point that is off the line. Phase 2
//! makes them exact behind these same signatures (see docs/design.md).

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

/// Whether `a`, `b`, `c` turn anticlockwise ([`Sign::Positive`]), clockwise
/// ([`Sign::Negative`]), or lie on one line ([`Sign::Zero`]). Equivalently,
/// which side of the line from `a` to `b` `c` is on: positive to the left.
///
/// `None` if a coordinate is not finite, or the determinant overflows.
pub fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Option<Sign> {
    if [a, b, c].iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let (acx, acy) = (a[0] - c[0], a[1] - c[1]);
    let (bcx, bcy) = (b[0] - c[0], b[1] - c[1]);
    sign(acx * bcy - acy * bcx)
}

/// Which side of the plane through `a`, `b`, `c` `d` is on: positive on the
/// side `(b - a) × (c - a)` points to, from which `a`, `b`, `c` turn
/// anticlockwise; zero if all four lie in one plane.
///
/// `None` if a coordinate is not finite, or the determinant overflows.
pub fn orient3d(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Option<Sign> {
    if [a, b, c, d].iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let minus_d = |p: [f64; 3]| [p[0] - d[0], p[1] - d[1], p[2] - d[2]];
    let ([ax, ay, az], [bx, by, bz], [cx, cy, cz]) = (minus_d(a), minus_d(b), minus_d(c));
    // The determinant of the rows a - d, b - d, c - d, which is positive when
    // `d` is on the other side, so negated.
    let det = ax * (by * cz - bz * cy) + bx * (cy * az - cz * ay) + cx * (ay * bz - az * by);
    sign(-det)
}

//! The signed area between a p-curve and its chord, for
//! [`NurbsCurve2::chord_area`].
//!
//! The curve is cut into Bézier pieces by inserting knots. Its area is the
//! area of the polygon through the joints of the pieces, plus the area
//! between each piece and its own chord: the area between the curve and its
//! chord is that of the closed path, the curve and then the straight side
//! back, and Green's theorem adds over the pieces.
//!
//! One piece of degree `d` with control points `P_0 .. P_d` encloses, with
//! its chord, `1/2 integral (P(t) - P_0) x P'(t) dt`. In terms of
//! `x_i = P_i - P_0` that is `1/2 sum a_ij x_i x x_j` over `i, j` in `1 ..= d`,
//! with `a_ij` the integral of `B_i B_j'` over `[0, 1]`, `B_i` the Bernstein
//! polynomial. Only the antisymmetric part of `a_ij` counts, since
//! `x_i x x_j = -(x_j x x_i)`, and the integral of a product of two
//! Bernstein polynomials is `C(m, i) C(n, j) / ((m + n + 1) C(m + n, i + j))`,
//! which gives, for `i < j`,
//!
//! `area = sum w_ij (x_i x x_j)`, `w_ij = d (j - i) C(d, i) C(d, j) /
//! ((i + j) (2d - i - j) C(2d, i + j))`.
//!
//! Every `w_ij` is a positive rational no larger than 1/3, whose reduced
//! numerator and denominator are below 2^53 for every degree up to
//! `MAX_DEGREE`, so each is a ratio of two exact `f64`s.
//!
//! A rational piece has no closed form: `rational_area` integrates it. The
//! cuts that make the pieces are made here, on the points times their weights
//! with the weights, for a rational curve.

use crate::rational_area::rational_piece_area;
use crate::{NurbsCurve2, NurbsError};
use geometry::{Point2, SignedArea};

/// `2^-53`, the largest relative error of one correctly rounded operation.
pub(crate) const U: f64 = 1.0 / 9_007_199_254_740_992.0;

/// `2^-1074`, the smallest positive subnormal.
pub(crate) const ETA: f64 = 5e-324;

/// `2^53`: integers below it are exact in an `f64`.
const EXACT: u64 = 1 << 53;

/// A number as the unevaluated sum of two `f64`s, the second at most half an
/// ulp of the first.
pub(crate) type Dd = (f64, f64);

/// `a + b` as `(s, e)` with `s = a + b` rounded and `s + e = a + b` exactly,
/// for any two finite `a`, `b` whose sum does not overflow.
pub(crate) fn two_sum(a: f64, b: f64) -> Dd {
    let s = a + b;
    let b_virtual = s - a;
    let a_virtual = s - b_virtual;
    (s, (a - a_virtual) + (b - b_virtual))
}

/// As `two_sum`, for `|a| >= |b|`.
fn fast_two_sum(a: f64, b: f64) -> Dd {
    let s = a + b;
    (s, b - (s - a))
}

/// `a * b` as `(p, e)` with `p = a * b` rounded and `p + e = a * b` exactly,
/// unless the product is so small that `e` underflows.
fn two_prod(a: f64, b: f64) -> Dd {
    let p = a * b;
    (p, a.mul_add(b, -p))
}

/// The sum of two double-doubles, with relative error at most
/// `3 u^2 / (1 - 4 u)` of the exact sum of its two operands (Joldes, Muller
/// and Popescu 2017, the accurate addition).
pub(crate) fn dd_add(x: Dd, y: Dd) -> Dd {
    let (sh, sl) = two_sum(x.0, y.0);
    let (th, tl) = two_sum(x.1, y.1);
    let (vh, vl) = fast_two_sum(sh, sl + th);
    fast_two_sum(vh, tl + vl)
}

/// The product of two double-doubles, with relative error at most `5 u^2`
/// (the same paper, the third multiplication).
fn dd_mul(x: Dd, y: Dd) -> Dd {
    let (ch, cl) = two_prod(x.0, y.0);
    let low = x.0.mul_add(y.1, x.1 * y.1);
    let low = x.1.mul_add(y.0, low);
    fast_two_sum(ch, cl + low)
}

fn dd_neg(x: Dd) -> Dd {
    (-x.0, -x.1)
}

/// `p / q` as a double-double, for integers below `2^53`, with relative
/// error under `1.1 u^2`: the quotient is rounded, and the remainder
/// `p - hi * q` is exact (it is an `f64` and the fused product holds all its
/// bits), so dividing it by `q` gives the low half.
fn ratio(p: u64, q: u64) -> Dd {
    let (p, q) = (p as f64, q as f64);
    let hi = p / q;
    let rest = (-hi).mul_add(q, p);
    (hi, rest / q)
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `n` choose `k`, for `n <= 2 * MAX_DEGREE`, exact in `u128`.
fn binomial(n: u128, k: u128) -> u128 {
    let k = k.min(n - k);
    let mut c = 1_u128;
    for i in 0..k {
        // Each step keeps `c` an exact binomial, so the division is exact.
        c = c * (n - i) / (i + 1);
    }
    c
}

/// The weights `w_ij` of degree `d`, for `1 <= i < j <= d`, in the order of
/// `j` and then `i`. `None` if one does not reduce to integers below `2^53`,
/// which does not happen for any degree up to `MAX_DEGREE` (a test checks).
fn weights(d: usize) -> Option<Vec<Dd>> {
    let d = d as u128;
    let mut table = Vec::with_capacity((d * (d - 1) / 2) as usize);
    for j in 2..=d {
        for i in 1..j {
            let m = i + j;
            let numerator = d * (j - i) * binomial(d, i) * binomial(d, j);
            let denominator = m * (2 * d - m) * binomial(2 * d, m);
            let g = gcd(numerator, denominator);
            let (p, q) = (numerator / g, denominator / g);
            if p >= EXACT as u128 || q >= EXACT as u128 {
                return None;
            }
            table.push(ratio(p as u64, q as u64));
        }
    }
    Some(table)
}

/// A control point of `N` coordinates with a bound on how far it is from the
/// point it stands for, in each coordinate. For a rational curve `N` is 3,
/// the point and its weight in homogeneous form.
#[derive(Clone, Copy)]
pub(crate) struct Located<const N: usize> {
    pub(crate) at: [f64; N],
    pub(crate) off: [f64; N],
}

/// The point `alpha * b + (1 - alpha) * a` of knot insertion, with the error
/// bound carried along.
///
/// With `alpha` computed as `(t - k0) / (k1 - k0)`, its three roundings put
/// it within `3.1 u alpha` of the exact ratio, and `1 - alpha` within `4.1 u`
/// of the exact complement. Each coordinate then adds the errors of its two
/// products and its sum, `2.1 u` of the size of each term, so the point is off
/// by at most `alpha e_b + (1 - alpha) e_a`, plus `6.2 u (|a| + |b|)` for those
/// roundings and the weights' own, plus `6.2 u (e_a + e_b)` for the size of
/// the points being the computed one rather than the true one. `8 u` replaces
/// `6.2 u`, and the factor `1 + 8 u` the rounding of the bound itself.
fn insert_point<const N: usize>(a: Located<N>, b: Located<N>, alpha: f64) -> Located<N> {
    let beta = 1.0 - alpha;
    let mut at = [0.0; N];
    let mut off = [0.0; N];
    for c in 0..N {
        at[c] = alpha * b.at[c] + beta * a.at[c];
        let carried = alpha * b.off[c] + beta * a.off[c];
        let rounding = 8.0 * U * (a.at[c].abs() + b.at[c].abs() + a.off[c] + b.off[c]);
        off[c] = (carried + rounding) * (1.0 + 8.0 * U);
    }
    Located { at, off }
}

/// Inserts `t`, a knot of multiplicity `s` strictly inside the domain, once.
/// `degree` is `p`; the algorithm is Boehm's.
fn insert_once<const N: usize>(
    knots: &mut Vec<f64>,
    points: &mut Vec<Located<N>>,
    degree: usize,
    t: f64,
    s: usize,
) {
    // The span with knots[k] <= t < knots[k + 1].
    let k = knots.partition_point(|&x| x <= t) - 1;
    let first = k + 1 - degree;
    let last = k - s;
    let mut updated = Vec::with_capacity(points.len() + 1);
    updated.extend_from_slice(&points[..first]);
    for i in first..=last {
        let alpha = (t - knots[i]) / (knots[i + degree] - knots[i]);
        updated.push(insert_point(points[i - 1], points[i], alpha));
    }
    updated.extend_from_slice(&points[last..]);
    knots.insert(k + 1, t);
    *points = updated;
}

/// Cuts a clamped spline into Bézier pieces. The points of the result run
/// `P_0 .. P_n` for `n` a multiple of `degree`, piece `k` using the points
/// `k * degree ..= (k + 1) * degree`, and neighbouring pieces share one.
fn extract<const N: usize>(degree: usize, knots: &[f64], points: &[Located<N>]) -> Vec<Located<N>> {
    let mut knots = knots.to_vec();
    let mut points = points.to_vec();
    let mut at = degree + 1;
    // The knots up to the clamped end, which grows as knots go in.
    while at < knots.len() - degree - 1 {
        let end = knots.len() - degree - 1;
        let t = knots[at];
        let s = knots[at..end].iter().take_while(|&&x| x == t).count();
        for already in s..degree {
            insert_once(&mut knots, &mut points, degree, t, already);
        }
        // The knot now stands `degree` times, from `at`.
        at += degree;
    }
    points
}

/// The area between one Bézier piece and its chord, with a bound that covers
/// the arithmetic here and the errors its points carry.
fn piece_area(piece: &[Located<2>], table: &[Dd]) -> SignedArea {
    let d = piece.len() - 1;
    // `x_i = P_i - P_0` exactly, as two `f64`s a coordinate.
    let mut x = Vec::with_capacity(d + 1);
    let mut off = Vec::with_capacity(d + 1);
    for p in piece {
        let (a, b) = (
            two_sum(p.at[0], -piece[0].at[0]),
            two_sum(p.at[1], -piece[0].at[1]),
        );
        x.push([a, b]);
        off.push([p.off[0] + piece[0].off[0], p.off[1] + piece[0].off[1]]);
    }
    let mut sum: Dd = (0.0, 0.0);
    let mut permanent = 0.0;
    let mut data = 0.0;
    let mut terms = 0.0;
    let mut at = 0;
    for j in 2..=d {
        for i in 1..j {
            let w = table[at];
            at += 1;
            terms += 1.0;
            let cross = dd_add(dd_mul(x[i][0], x[j][1]), dd_neg(dd_mul(x[i][1], x[j][0])));
            sum = dd_add(sum, dd_mul(w, cross));
            let (iu, iv, ju, jv) = (
                x[i][0].0.abs(),
                x[i][1].0.abs(),
                x[j][0].0.abs(),
                x[j][1].0.abs(),
            );
            permanent += w.0 * (iu * jv + iv * ju);
            let (ei, ej) = (off[i], off[j]);
            let sensitivity = ei[0] * jv
                + ei[1] * ju
                + ej[0] * iv
                + ej[1] * iu
                + 3.0 * (ei[0] * ej[1] + ei[1] * ej[0]);
            data += w.0 * sensitivity;
        }
    }
    let value = sum.0;
    // The double-double arithmetic: an operation of the product, the cross
    // product, the sum, and the weights' own representation, each within
    // `8 u^2` of the size of what it handles, summed over the terms;
    // `permanent` as computed is within a factor of two of the real one.
    // The value as an `f64` is off by the low half, at most `u |value|`. The
    // underflow term covers every product that falls below the range where
    // the error terms are exact, `eta` each.
    let arithmetic =
        (8.0 * terms + 64.0) * U * U * permanent + U * value.abs() + 32.0 * (terms + 1.0) * ETA;
    // The points' own errors moved the area by at most `data`, to first order
    // and with the second order added; its evaluation is within `1 + 4 (n + 8) u`.
    let moved = data * (1.0 + (4.0 * terms + 32.0) * U);
    SignedArea::new(value, (arithmetic + moved) * (1.0 + 8.0 * U))
}

/// How far the polygon through `joints` can be moved from the polygon through
/// the true joints, given each joint's error: `A(J + e) = A(J) + A(e) +
/// 1/2 sum e_k x (J_(k+1) - J_(k-1))`, indices modulo the count, `A` the area
/// of a polygon, for the first order, with the second order `A(e)` added by
/// its magnitudes.
fn polygon_shift(joints: &[Located<2>]) -> f64 {
    let n = joints.len();
    let mut moved = 0.0;
    for k in 0..n {
        let (before, here, after) = (joints[(k + n - 1) % n], joints[k], joints[(k + 1) % n]);
        let du = (after.at[0] - before.at[0]).abs() + after.off[0] + before.off[0];
        let dv = (after.at[1] - before.at[1]).abs() + after.off[1] + before.off[1];
        moved += here.off[0] * dv + here.off[1] * du;
        moved += 3.0 * (here.off[0] * after.off[1] + here.off[1] * after.off[0]);
    }
    // The evaluation of this sum, and the differences, rounds.
    0.5 * moved * (1.0 + (4.0 * n as f64 + 32.0) * U)
}

/// The smallest weight, beside the largest, that a rational curve may have,
/// `2^-500`: the pieces' areas divide by the square of the smallest weight.
const MIN_WEIGHT: f64 = 3.054936363499605e-151;

/// The pieces of a spline and where they meet, with the weights of each
/// control point when the curve is rational.
struct Pieces {
    points: Vec<Located<2>>,
    /// Each point's weight and the bound on its error; empty if polynomial.
    weights: Vec<[f64; 2]>,
}

impl NurbsCurve2 {
    /// The signed area between the curve and its chord, the straight line
    /// from its end back to its start: the area enclosed by the curve
    /// followed by that line. It is positive if the curve runs anticlockwise
    /// about the chord, with `u` to the right and `v` up, as for
    /// [`Circle2::chord_area`](geometry::Circle2::chord_area), and its bound
    /// covers the rounding of the arithmetic from the stored points, knots
    /// and weights: it does not cover [`evaluate`](geometry::Curve2::evaluate)
    /// putting a point a few ulps off.
    ///
    /// The curve is cut into Bézier pieces, and the area is that of the
    /// polygon through the joints plus the areas between each piece and its
    /// own chord. For a polynomial piece, which has equal weights, the area is
    /// worked out in closed form, in double-double arithmetic, so the bound is
    /// small next to the area: a few ulps of it for a single piece. For a
    /// rational piece it is integrated, by Gauss-Legendre rules on intervals
    /// that are halved until the remainder, bounded from the derivatives of
    /// the integrand, is small; if the weights are so far apart that the
    /// halving is cut short, the bound stays large and the area is not
    /// decided. The bound covers the rounding of the cuts, followed through
    /// each one.
    ///
    /// Fails with [`NurbsError::Overflow`] if the area or its bound is too
    /// large for an `f64`, which a curve of finite points can still give, and
    /// with [`NurbsError::WeightsTooFarApart`] if the weights are rational and
    /// the smallest is under `2^-500` of the largest rounded down to a power
    /// of two (so the ratio that fails is between `2^-501` and `2^-500`), or
    /// the largest is outside `[2^-973, 2^968)`: `2^-973` itself is accepted
    /// and `2^968` is not. Or the rounding of the cuts could move a weight
    /// past zero. A finite curve never fails with
    /// [`NurbsError::NonFinitePoint`].
    pub fn chord_area(&self) -> Result<SignedArea, NurbsError> {
        let weights = self.weights();
        let rational = weights.iter().any(|&w| w != weights[0]);
        let degree = self.degree();
        let table = weights_of(degree)?;
        let knots = self.knots().as_slice();
        let spans = (degree + 1..knots.len() - degree - 1)
            .filter(|&i| knots[i] != knots[i - 1])
            .count()
            + 1;
        let cut = if rational {
            self.rational_pieces(spans)?
        } else {
            self.polynomial_pieces(spans)
        };
        let pieces = &cut.points;

        let joints: Vec<Located<2>> = pieces.iter().step_by(degree).copied().collect();
        let mut area = if joints.len() > 2 {
            let corners: Vec<Point2> = joints
                .iter()
                .map(|p| Point2::new(p.at[0], p.at[1]))
                .collect();
            let polygon = SignedArea::polygon(&corners);
            let shift = polygon_shift(&joints);
            SignedArea::new(polygon.value(), (polygon.bound() + shift) * (1.0 + 8.0 * U))
        } else {
            // One piece: the polygon is a segment, of area exactly zero.
            SignedArea::ZERO
        };
        for (k, piece) in pieces.windows(degree + 1).step_by(degree).enumerate() {
            let one = if rational {
                let at = k * degree;
                rational_piece_area(piece, &cut.weights[at..=at + degree])?
            } else {
                piece_area(piece, &table)
            };
            area = area.plus(one);
        }
        if area.value().is_finite() && area.bound().is_finite() {
            Ok(area)
        } else {
            Err(NurbsError::Overflow)
        }
    }

    /// The Bézier points of a curve of equal weights, with the error of each.
    fn polynomial_pieces(&self, spans: usize) -> Pieces {
        let points = self.control_points();
        if spans == 1 {
            // Taken as they are: each difference from the first point is
            // exact in double-double.
            return Pieces {
                points: points.iter().map(|&p| exact(p)).collect(),
                weights: Vec::new(),
            };
        }
        // Measured from the first point, so a curve far from the origin
        // keeps its digits through the cuts.
        let origin = points[0];
        let near: Vec<Located<2>> = points
            .iter()
            .map(|p| {
                let (u, v) = (p.u - origin.u, p.v - origin.v);
                Located {
                    at: [u, v],
                    off: [U * u.abs() * (1.0 + 4.0 * U), U * v.abs() * (1.0 + 4.0 * U)],
                }
            })
            .collect();
        Pieces {
            points: extract(self.degree(), self.knots().as_slice(), &near),
            weights: Vec::new(),
        }
    }

    /// The Bézier points and weights of a rational curve. The weights are
    /// first scaled by a power of two so that the largest is in `[1, 2)`,
    /// which leaves the curve alone and changes nothing by rounding; the
    /// cuts are then made on the points times their weights, with the weights.
    fn rational_pieces(&self, spans: usize) -> Result<Pieces, NurbsError> {
        let weights = self.weights();
        let top = weights.iter().copied().fold(0.0, f64::max);
        let exponent = ((top.to_bits() >> 52) & 0x7ff) as i64;
        if !(50..=1990).contains(&exponent) {
            return Err(NurbsError::WeightsTooFarApart);
        }
        let scale = f64::from_bits(((2046 - exponent) as u64) << 52);
        let scaled: Vec<f64> = weights.iter().map(|&w| w * scale).collect();
        if scaled.iter().any(|&w| w < MIN_WEIGHT) {
            return Err(NurbsError::WeightsTooFarApart);
        }
        let points = self.control_points();
        if spans == 1 {
            return Ok(Pieces {
                points: points.iter().map(|&p| exact(p)).collect(),
                weights: scaled.iter().map(|&w| [w, 0.0]).collect(),
            });
        }
        let origin = points[0];
        let homogeneous: Vec<Located<3>> = points
            .iter()
            .zip(&scaled)
            .map(|(p, &w)| {
                let (u, v) = (p.u - origin.u, p.v - origin.v);
                // The difference and the product each round.
                let off = |x: f64| 3.0 * U * w * x.abs();
                Located {
                    at: [w * u, w * v, w],
                    off: [off(u), off(v), 0.0],
                }
            })
            .collect();
        let cut = extract(self.degree(), self.knots().as_slice(), &homogeneous);
        let mut out = Pieces {
            points: Vec::with_capacity(cut.len()),
            weights: Vec::with_capacity(cut.len()),
        };
        for h in cut {
            let (w, ew) = (h.at[2], h.off[2]);
            let lowest = w - ew;
            if lowest.is_nan() || lowest <= 0.0 || !w.is_finite() {
                return Err(NurbsError::WeightsTooFarApart);
            }
            // The point is the quotient; its error is that of the numerator
            // and of the weight, over the smallest the weight can be, and the
            // rounding of the division.
            let mut at = [0.0; 2];
            let mut off = [0.0; 2];
            for c in 0..2 {
                at[c] = h.at[c] / w;
                off[c] =
                    ((h.off[c] + at[c].abs() * ew) / lowest + U * at[c].abs()) * (1.0 + 8.0 * U);
            }
            out.points.push(Located { at, off });
            out.weights.push([w, ew]);
        }
        Ok(out)
    }
}

fn exact(p: Point2) -> Located<2> {
    Located {
        at: [p.u, p.v],
        off: [0.0, 0.0],
    }
}

fn weights_of(degree: usize) -> Result<Vec<Dd>, NurbsError> {
    // `None` cannot happen up to `MAX_DEGREE`; if it did, no weight would be
    // exact, and refusing is the safe answer.
    weights(degree).ok_or(NurbsError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_DEGREE;

    /// Every weight of every degree has integers below 2^53 once reduced,
    /// and the double-double ratio is the ratio to a hair.
    #[test]
    fn every_weight_is_a_ratio_of_exact_integers() {
        for d in 1..=MAX_DEGREE {
            let table = weights(d).expect("integers below 2^53");
            assert_eq!(table.len(), d * (d - 1) / 2);
            for &(hi, lo) in &table {
                assert!(hi > 0.0 && hi <= 1.0 / 3.0 + 1e-15, "{hi}");
                assert!(lo.abs() <= U * hi);
            }
        }
    }

    #[test]
    fn the_quadratic_weight_is_a_third() {
        let table = weights(2).unwrap();
        assert_eq!(table, vec![ratio(1, 3)]);
        assert_eq!(table[0].0, 1.0 / 3.0);
    }
}

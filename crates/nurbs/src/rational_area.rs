//! The area between a rational Bézier piece and its chord, with a bound.
//!
//! A piece of degree `d` with control points `P_i` and weights `w_i` is
//! `P(t) = N(t) / D(t)`. With `x_i = P_i - P_0`, `M(t) = sum w_i x_i B_i(t)` and
//! `D(t) = sum w_i B_i(t)`, the point measured from `P_0` is `M / D`, and the
//! area between the piece and its chord is
//!
//! `A = integral over [0, 1] of g(t) dt`, `g = (M x M') / (2 D^2)`,
//!
//! because `(M/D) x (M/D)' = (M x M') / D^2` (the term with `M x M` is zero).
//! `g` is analytic wherever `D` is not zero.
//!
//! The integral is taken with a 10-point Gauss-Legendre rule on intervals
//! `[a, b]` of length `h = 2^-k`, halved until the remainder is small. For
//! `g` analytic with `|g| <= G` on the disc of radius `rho` about the middle
//! `c` of an interval, the rule's error is, by the Cauchy estimate of
//! `g^(2n)` on a disc of radius `rho - h/2` about the point where it is taken,
//!
//! `K h G (h / (rho - h/2))^(2n)`, `K = (n!)^4 / ((2n + 1) ((2n)!)^2)`.
//!
//! A bound on `G` over the disc follows from the coefficients alone: each
//! Bernstein basis function is at most `C(m, i) r0^i r1^(m - i)` there, with
//! `r0 = c + rho` and `r1 = 1 - c + rho`, so every polynomial is at most the
//! same sum of the absolute values of its coefficients, and `|D|` is at least
//! `D(c) - rho` times the same bound on `D'`, while that stays positive.
//! Where a weight is far from the others the disc must be small, and the
//! halving goes deep; the depth and the number of intervals are capped, and
//! past the cap the remainder is simply large.

use crate::NurbsError;
use crate::chord_area::{Dd, ETA, Located, U, dd_add};
use geometry::SignedArea;

/// The points of the Gauss-Legendre rule.
const POINTS: usize = 10;

/// The positive nodes of the rule on `[-1, 1]`, and their weights; the
/// negative nodes are their negatives, with the same weights. Correctly
/// rounded from 60-digit Newton iterates.
const NODES: [f64; 5] = [
    0.9739065285171717,
    0.8650633666889845,
    0.6794095682990244,
    0.4333953941292472,
    0.14887433898163122,
];
const WEIGHTS: [f64; 5] = [
    0.06667134430868814,
    0.1494513491505806,
    0.21908636251598204,
    0.26926671930999635,
    0.29552422471475287,
];

/// The deepest halving: intervals of length `2^-50`, whose ends and middles
/// are still exact in an `f64`.
const MAX_DEPTH: u32 = 50;

/// The most intervals one piece is cut into.
const MAX_INTERVALS: usize = 1024;

/// The radii, in lengths of the interval, of the discs tried for the Cauchy
/// estimate, widest first: a wider disc gives a faster fall of the remainder
/// where the denominator allows it.
const RADII: [f64; 3] = [4.0, 2.0, 1.25];

/// How small the remainder must be, per unit length, in parts of the
/// integral of `|g|`: `2^-46`.
const TOLERANCE: f64 = 1.0 / 70_368_744_177_664.0;

const SIZE: usize = crate::MAX_DEGREE + 1;

/// `n u / (1 - n u)`, infinite if `n u >= 1`.
fn gamma(n: f64) -> f64 {
    let nu = n * U;
    if nu < 1.0 {
        nu / (1.0 - nu)
    } else {
        f64::INFINITY
    }
}

/// `2^-k` for `k` at most 1022.
fn half_to(k: u32) -> f64 {
    f64::from_bits((1023 - u64::from(k)) << 52)
}

/// `(n!)^4 / ((2n + 1) ((2n)!)^2)` for `n = 10`, from exact integers, with
/// the three roundings of the conversion and the division covered.
fn remainder_constant() -> f64 {
    const FACTORIAL_10: u128 = 3_628_800;
    const FACTORIAL_20: u128 = 2_432_902_008_176_640_000;
    let numerator = FACTORIAL_10 * FACTORIAL_10 * FACTORIAL_10 * FACTORIAL_10;
    let denominator = 21 * FACTORIAL_20 * FACTORIAL_20;
    numerator as f64 / denominator as f64 * (1.0 + 8.0 * U)
}

/// `C(m, i) s0^i s1^(m-i)` for `i` in `0 ..= m`, by the recurrence
/// `B_i^m = s1 B_i^(m-1) + s0 B_(i-1)^(m-1)`. For `s0, s1 >= 0` each value is
/// within `gamma(2 m)` of the true one, relatively.
fn basis(m: usize, s0: f64, s1: f64) -> [f64; SIZE] {
    let mut b = [0.0; SIZE];
    b[0] = 1.0;
    for k in 1..=m {
        for i in (0..=k).rev() {
            let below = if i > 0 { s0 * b[i - 1] } else { 0.0 };
            b[i] = s1 * b[i] + below;
        }
    }
    b
}

/// `sum coefficient_i * b_i` and `sum |coefficient_i| * b_i`.
fn dot(coefficients: impl Iterator<Item = f64>, b: &[f64]) -> (f64, f64) {
    let (mut value, mut size) = (0.0, 0.0);
    for (c, &b) in coefficients.zip(b) {
        value += c * b;
        size += c.abs() * b;
    }
    (value, size)
}

/// The coefficients that define the integrand: `M` and its derivative in
/// Bernstein form, and `D`.
struct Integrand {
    degree: usize,
    /// `w_i x_i`, per coordinate.
    c: Vec<[f64; 2]>,
    /// `d (c_(i+1) - c_i)`, the coefficients of `M'` of degree `d - 1`.
    dc: Vec<[f64; 2]>,
    w: Vec<f64>,
    /// `d (w_(i+1) - w_i)`, the coefficients of `D'`.
    dw: Vec<f64>,
    /// The relative error of one evaluation of a polynomial of these degrees
    /// at a point of `[0, 1]`: the basis, the sum, and `1 - t`.
    e: f64,
}

/// The integrand at one point, with a bound on its evaluation error.
struct Sample {
    g: f64,
    error: f64,
}

impl Integrand {
    /// `g(t)` for `t` in `(0, 1)`, with a bound on how far it is from the
    /// integrand that the stored coefficients define.
    fn sample(&self, t: f64) -> Sample {
        let d = self.degree;
        let e = self.e;
        let b = basis(d, t, 1.0 - t);
        let b1 = basis(d - 1, t, 1.0 - t);
        let (mu, au) = dot(self.c.iter().map(|c| c[0]), &b);
        let (mv, av) = dot(self.c.iter().map(|c| c[1]), &b);
        let (du, adu) = dot(self.dc.iter().map(|c| c[0]), &b1);
        let (dv, adv) = dot(self.dc.iter().map(|c| c[1]), &b1);
        let (den, _) = dot(self.w.iter().copied(), &b);
        let cross = mu * dv - mv * du;
        let size = au * adv + av * adu;
        // Each of the four polynomials is off by `e` of its absolute sum, so
        // the cross product by about `2 e` of `size`, and its own roundings
        // add `3 u` of it.
        let cross_error = (2.0 * e + 4.0 * U) * size * (1.0 + 2.0 * e);
        let low = den * (1.0 - e);
        let g = 0.5 * cross / (den * den);
        let error = 0.5 * (cross_error + cross.abs() * (2.0 * e + e * e)) / (low * low)
            * (1.0 + 4.0 * U)
            + 4.0 * U * g.abs();
        Sample { g, error }
    }

    /// A bound on `|g|` on the disc of radius `rho` about `c`, a point of
    /// `[0, 1]`, or `None` if the denominator is not shown to stay away from
    /// zero there.
    fn on_disc(&self, c: f64, rho: f64) -> Option<f64> {
        let d = self.degree;
        let e = self.e;
        let r0 = (c + rho) * (1.0 + 4.0 * U);
        let r1 = ((1.0 - c) + rho) * (1.0 + 4.0 * U);
        let b = basis(d, r0, r1);
        let b1 = basis(d - 1, r0, r1);
        let up = 1.0 + e;
        let upper_m = [
            dot(self.c.iter().map(|c| c[0]), &b).1 * up,
            dot(self.c.iter().map(|c| c[1]), &b).1 * up,
        ];
        let upper_dm = [
            dot(self.dc.iter().map(|c| c[0]), &b1).1 * up,
            dot(self.dc.iter().map(|c| c[1]), &b1).1 * up,
        ];
        let slope = dot(self.dw.iter().copied(), &b1).1 * up;
        let here = basis(d, c, 1.0 - c);
        let centre = dot(self.w.iter().copied(), &here).0 * (1.0 - e);
        let low = (centre - rho * slope * (1.0 + 4.0 * U)) * (1.0 - 4.0 * U);
        if low.is_nan() || low <= 0.0 {
            return None;
        }
        let top = 0.5 * (upper_m[0] * upper_dm[1] + upper_m[1] * upper_dm[0]);
        Some(top * (1.0 + 4.0 * U) / (low * low) * (1.0 + 4.0 * U))
    }

    /// The rule on the interval `[index, index + 1] * 2^-depth`.
    fn interval(&self, index: u64, depth: u32) -> Quad {
        let h = half_to(depth);
        let c = (2 * index + 1) as f64 * h * 0.5;
        let half = 0.5 * h;
        let (mut sum, mut mass, mut error) = (0.0, 0.0, 0.0);
        for j in 0..POINTS / 2 {
            let step = half * NODES[j];
            for t in [c - step, c + step] {
                let s = self.sample(t);
                sum += WEIGHTS[j] * s.g;
                mass += WEIGHTS[j] * s.g.abs();
                error += WEIGHTS[j] * s.error;
            }
        }
        let value = half * sum;
        let mass = half * mass;
        // The evaluations, the weights' own rounding, and the sums.
        let evaluation = half * error + (2.0 * POINTS as f64 + 8.0) * U * mass;
        // The remainder of the rule falls fastest on a wide disc in lengths
        // of the interval; the shift of the nodes by their rounding, a fixed
        // size, does best on the widest disc there is. Each takes its own.
        let mut remainder = f64::INFINITY;
        let mut moved = f64::INFINITY;
        let mut sup = f64::INFINITY;
        let near = RADII.iter().map(|kappa| kappa * h);
        let wide = (0..=11)
            .map(|j| 2.0 * half_to(j))
            .filter(|&r| r >= 1.25 * h);
        for rho in near.clone().chain(wide) {
            if let Some(g) = self.on_disc(c, rho) {
                let reach = rho - half;
                // The nodes are each off by at most `2 u`, along a slope of at
                // most `G / reach`.
                moved = moved.min(h * 2.0 * U * g / reach);
                sup = sup.min(g);
                if near.clone().any(|r| r == rho) {
                    let factor = (h / reach).powi(2 * POINTS as i32);
                    remainder = remainder.min(remainder_constant() * h * g * factor * (1.0 + 1e-9));
                }
            }
        }
        // The weights of the rule are rounded, too.
        let rounding = evaluation + moved + h * U * sup;
        Quad {
            value,
            mass,
            rounding: if rounding.is_finite() {
                rounding
            } else {
                f64::INFINITY
            },
            remainder,
        }
    }
}

/// The rule on one interval: its value, the integral of `|g|` it saw, and a
/// bound on its error in two parts. The `rounding` part is that of the
/// arithmetic and of the rule's own numbers, which halving the interval does
/// not reduce, since it falls with the length. The `remainder` is what the
/// rule leaves out, which falls much faster, and is infinite where no disc
/// was shown to be free of zeros of the denominator.
struct Quad {
    value: f64,
    mass: f64,
    rounding: f64,
    remainder: f64,
}

/// The area between a rational piece and its chord. `points` are the piece's
/// control points with their errors, and `weights` its weights with theirs,
/// the weights positive.
///
/// Fails with [`NurbsError::WeightsTooFarApart`] if the errors of the weights
/// leave one that may be zero.
pub(crate) fn rational_piece_area(
    points: &[Located<2>],
    weights: &[[f64; 2]],
) -> Result<SignedArea, NurbsError> {
    let degree = points.len() - 1;
    if degree == 1 {
        // A segment, however it is weighted.
        return Ok(SignedArea::ZERO);
    }
    let first = points[0];
    // `x_i = P_i - P_0` to the nearest `f64`, whose error and that of the two
    // points are the data's.
    let mut c = Vec::with_capacity(degree + 1);
    let mut radius = Vec::with_capacity(degree + 1);
    for (p, w) in points.iter().zip(weights) {
        let mut ci = [0.0; 2];
        let mut ri = [0.0; 2];
        for k in 0..2 {
            let x = p.at[k] - first.at[k];
            let ex = p.off[k] + first.off[k] + U * x.abs();
            ci[k] = w[0] * x;
            // The weight and the difference both off, and the product rounded.
            ri[k] = (w[1] * x.abs() + w[0] * ex + w[1] * ex + U * ci[k].abs()) * (1.0 + 8.0 * U);
        }
        c.push(ci);
        radius.push(ri);
    }
    let w: Vec<f64> = weights.iter().map(|w| w[0]).collect();
    let d = degree as f64;
    let dc: Vec<[f64; 2]> = c
        .windows(2)
        .map(|p| [d * (p[1][0] - p[0][0]), d * (p[1][1] - p[0][1])])
        .collect();
    let dw: Vec<f64> = w.windows(2).map(|p| d * (p[1] - p[0])).collect();
    if !c.iter().all(|c| c[0].is_finite() && c[1].is_finite()) {
        return Ok(SignedArea::new(f64::NAN, f64::INFINITY));
    }
    let integrand = Integrand {
        degree,
        c,
        dc,
        w,
        dw,
        e: gamma(6.0 * d + 12.0),
    };
    let moved = data_error(&integrand, &radius, weights)?;
    let mut area = integrate(&integrand);
    area = SignedArea::new(area.value(), (area.bound() + moved) * (1.0 + 8.0 * U));
    Ok(area)
}

/// How far the integrand can be, at any `t`, from the one made from the
/// stored coefficients, if every point and weight is within its error of
/// the stored one: its sup norm, which bounds the integral over `[0, 1]`.
///
/// Each of `M`, `M'` and `D` is a convex combination of its coefficients, so
/// a coefficient off by `r` moves it by at most `r`.
fn data_error(
    integrand: &Integrand,
    radius: &[[f64; 2]],
    weights: &[[f64; 2]],
) -> Result<f64, NurbsError> {
    let d = integrand.degree as f64;
    let mut r_m = [0.0_f64; 2];
    let mut r_dm = [0.0_f64; 2];
    let mut size_m = [0.0_f64; 2];
    let mut size_dm = [0.0_f64; 2];
    for k in 0..2 {
        for (i, r) in radius.iter().enumerate() {
            r_m[k] = r_m[k].max(r[k]);
            size_m[k] = size_m[k].max(integrand.c[i][k].abs());
            if i + 1 < radius.len() {
                r_dm[k] = r_dm[k].max(d * (r[k] + radius[i + 1][k]));
                size_dm[k] = size_dm[k].max(integrand.dc[i][k].abs());
            }
        }
        size_m[k] += r_m[k];
        size_dm[k] += r_dm[k];
    }
    let r_w = weights.iter().map(|w| w[1]).fold(0.0, f64::max);
    let low = weights.iter().map(|w| w[0]).fold(f64::INFINITY, f64::min) - r_w;
    let high = weights.iter().map(|w| w[0]).fold(0.0, f64::max) + r_w;
    if low.is_nan() || low <= 0.0 {
        return Err(NurbsError::WeightsTooFarApart);
    }
    let cross =
        r_m[0] * size_dm[1] + size_m[0] * r_dm[1] + r_m[1] * size_dm[0] + size_m[1] * r_dm[0];
    let top = size_m[0] * size_dm[1] + size_m[1] * size_dm[0];
    let moved = 0.5 * (cross / (low * low) + top * 2.0 * r_w * high / (low * low * low * low));
    Ok(moved * (1.0 + 16.0 * U))
}

/// The integral of `g` over `[0, 1]` with a bound: the rule on four equal
/// intervals, then each halved while its remainder is above the tolerance.
fn integrate(integrand: &Integrand) -> SignedArea {
    let mut work: Vec<(u64, u32, Quad)> =
        (0..4).map(|i| (i, 2, integrand.interval(i, 2))).collect();
    let seen: f64 = work.iter().map(|(_, _, q)| q.mass).sum();
    let tolerance = TOLERANCE * seen;
    let mut count = work.len();
    let mut sum: Dd = (0.0, 0.0);
    let (mut bound, mut mass) = (0.0, 0.0);
    while let Some((index, depth, quad)) = work.pop() {
        let length = half_to(depth);
        // Small next to the whole, or next to the rounding that the interval
        // has whatever its length.
        let small = quad.remainder.is_finite()
            && (quad.remainder <= tolerance * length || quad.remainder <= 0.25 * quad.rounding);
        if small || depth >= MAX_DEPTH || count + 2 > MAX_INTERVALS {
            sum = dd_add(sum, (quad.value, 0.0));
            bound += quad.remainder + quad.rounding;
            mass += quad.mass;
        } else {
            for child in [2 * index, 2 * index + 1] {
                work.push((child, depth + 1, integrand.interval(child, depth + 1)));
            }
            count += 2;
        }
    }
    let value = sum.0;
    // The sum of the intervals' values in double-double, and its last
    // rounding to an `f64`; the value of each interval is itself within the
    // bound counted for it.
    let adding = (3.0 * count as f64 + 8.0) * U * U * mass + U * value.abs() + ETA;
    SignedArea::new(value, (bound + adding) * (1.0 + 8.0 * U))
}

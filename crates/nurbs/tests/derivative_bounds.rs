//! Behavioural tests for `derivative_bounds` (curves in space and in the
//! plane) and `partial_bounds` (surfaces): a number at least as large as every
//! derivative's length, from control points alone.
//!
//! Oracles share nothing with the code under test:
//!
//! - dense sampling (10^4 to 10^5 points) through the `Curve`, `Curve2` and
//!   `Surface` traits, at every break from both sides;
//! - the spec's formula worked in exact rationals (Python `fractions`, the
//!   norms at 50 digits), pasted below with the data it came from;
//! - closed forms, such as the start derivative of a Bezier curve.
//!
//! Every comparison to a sampled value allows a relative slack of 1e-12, as
//! the bound holds "to rounding".

use geometry::{Curve, Curve2, Point2, Point3, Side, Surface};
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2, NurbsError, NurbsSurface};

const SLACK: f64 = 1e-12;

// ---- helpers ----

struct Rng(u64);

impl Rng {
    /// splitmix64, so the tests are deterministic and need no crate.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

fn kv(degree: usize, knots: &[f64]) -> KnotVector {
    KnotVector::new(degree, knots.to_vec()).unwrap()
}

fn pts3(p: &[[f64; 3]]) -> Vec<Point3> {
    p.iter().map(|&[x, y, z]| Point3::new(x, y, z)).collect()
}

fn curve(degree: usize, knots: &[f64], p: &[[f64; 3]], w: &[f64]) -> NurbsCurve {
    NurbsCurve::new(kv(degree, knots), pts3(p), w.to_vec()).unwrap()
}

fn curve2(degree: usize, knots: &[f64], p: &[[f64; 2]], w: &[f64]) -> NurbsCurve2 {
    let p = p.iter().map(|&[u, v]| Point2::new(u, v)).collect();
    NurbsCurve2::new(kv(degree, knots), p, w.to_vec()).unwrap()
}

fn surface(
    (pu, ku): (usize, &[f64]),
    (pv, kv_): (usize, &[f64]),
    p: &[[f64; 3]],
    w: &[f64],
) -> NurbsSurface {
    NurbsSurface::new(kv(pu, ku), kv(pv, kv_), pts3(p), w.to_vec()).unwrap()
}

/// Entry-wise `|a - b| <= 1e-12 * max(|a|, |b|)`, with a floor of 1e-13 of
/// the array's largest entry for entries that are zero or nearly so.
fn same<const N: usize>(a: [f64; N], b: [f64; N], what: &str) {
    let top = a
        .iter()
        .chain(b.iter())
        .fold(0.0_f64, |m, x| m.max(x.abs()));
    for k in 0..N {
        let allowed = SLACK * a[k].abs().max(b[k].abs()) + 1e-13 * top;
        assert!(
            (a[k] - b[k]).abs() <= allowed,
            "{what}: entry {k}: {} against {}",
            a[k],
            b[k]
        );
    }
}

fn scaled<const N: usize>(a: [f64; N], s: f64) -> [f64; N] {
    a.map(|x| x * s)
}

fn sample_parameters(start: f64, end: f64, n: usize) -> Vec<f64> {
    (0..=n)
        .map(|i| {
            if i == n {
                end
            } else {
                start + (end - start) * (i as f64 / n as f64)
            }
        })
        .collect()
}

/// The sides worth asking for at `t`: at the ends only the one that stays in
/// the domain, inside both if `both`.
fn sides_at(start: f64, end: f64, t: f64, both: bool) -> Vec<Side> {
    if t == start {
        vec![Side::After]
    } else if t == end {
        vec![Side::Before]
    } else if both {
        vec![Side::Before, Side::After]
    } else {
        vec![Side::After]
    }
}

/// Lengths of derivatives 0..=3 from the trait, at `t` seen from `side`.
fn curve_lengths(c: &NurbsCurve, t: f64, side: Side) -> [f64; 4] {
    let d = c.derivatives_from(t, 3, side).unwrap();
    let p = d.point();
    [
        (p.x * p.x + p.y * p.y + p.z * p.z).sqrt(),
        d.get(1).unwrap().length(),
        d.get(2).unwrap().length(),
        d.get(3).unwrap().length(),
    ]
}

fn curve2_lengths(c: &NurbsCurve2, t: f64, side: Side) -> [f64; 4] {
    let d = c.derivatives_from(t, 3, side).unwrap();
    let p = d.point();
    [
        p.u.hypot(p.v),
        d.get(1).unwrap().length(),
        d.get(2).unwrap().length(),
        d.get(3).unwrap().length(),
    ]
}

/// The largest length of each derivative over `n + 1` samples and both sides
/// of every break; also what `check_curve` below compares to.
fn sampled_max(c: &NurbsCurve, n: usize) -> [f64; 4] {
    let (a, b) = (c.domain().start(), c.domain().end());
    let breaks = c.breaks();
    let mut top = [0.0_f64; 4];
    let mut visit = |t: f64, both: bool| {
        for side in sides_at(a, b, t, both) {
            let l = curve_lengths(c, t, side);
            for k in 0..4 {
                top[k] = top[k].max(l[k]);
            }
        }
    };
    for t in sample_parameters(a, b, n) {
        visit(t, false);
    }
    for &t in &breaks {
        visit(t, true);
    }
    top
}

fn sampled_max2(c: &NurbsCurve2, n: usize) -> [f64; 4] {
    let (a, b) = (c.domain().start(), c.domain().end());
    let mut top = [0.0_f64; 4];
    let mut visit = |t: f64, both: bool| {
        for side in sides_at(a, b, t, both) {
            let l = curve2_lengths(c, t, side);
            for k in 0..4 {
                top[k] = top[k].max(l[k]);
            }
        }
    };
    for t in sample_parameters(a, b, n) {
        visit(t, false);
    }
    for &t in &c.breaks() {
        visit(t, true);
    }
    top
}

/// The bound is at least every sampled value, to the slack.
fn check_curve(c: &NurbsCurve, n: usize, what: &str) -> [f64; 4] {
    let bound = c.derivative_bounds().unwrap();
    let top = sampled_max(c, n);
    for k in 0..4 {
        assert!(
            top[k] <= bound[k] * (1.0 + SLACK),
            "{what}: order {k}: sampled {} over bound {}",
            top[k],
            bound[k]
        );
    }
    bound
}

fn check_curve2(c: &NurbsCurve2, n: usize, what: &str) -> [f64; 4] {
    let bound = c.derivative_bounds().unwrap();
    let top = sampled_max2(c, n);
    for k in 0..4 {
        assert!(
            top[k] <= bound[k] * (1.0 + SLACK),
            "{what}: order {k}: sampled {} over bound {}",
            top[k],
            bound[k]
        );
    }
    bound
}

/// All sixteen sampled maxima of the partials, on an `n x n` grid and both
/// sides of every break in each direction.
fn sampled_partials(s: &NurbsSurface, n: usize) -> [[f64; 4]; 4] {
    let (ud, vd) = (s.u_domain(), s.v_domain());
    let mut top = [[0.0_f64; 4]; 4];
    let mut visit = |u: f64, us: Side, v: f64, vs: Side| {
        let d = s.derivatives_from(u, v, 6, us, vs).unwrap();
        for (i, row) in top.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let len = if (i, j) == (0, 0) {
                    let p = d.point();
                    (p.x * p.x + p.y * p.y + p.z * p.z).sqrt()
                } else {
                    d.get(i, j).unwrap().length()
                };
                *cell = cell.max(len);
            }
        }
    };
    let list = |a: f64, b: f64, breaks: Vec<f64>| -> Vec<(f64, Vec<Side>)> {
        let mut out: Vec<(f64, Vec<Side>)> = sample_parameters(a, b, n)
            .into_iter()
            .map(|t| (t, sides_at(a, b, t, false)))
            .collect();
        out.extend(breaks.into_iter().map(|t| (t, sides_at(a, b, t, true))));
        out
    };
    let us = list(ud.start(), ud.end(), s.u_breaks());
    let vs = list(vd.start(), vd.end(), s.v_breaks());
    for (u, usides) in &us {
        for (v, vsides) in &vs {
            for &a in usides {
                for &b in vsides {
                    visit(*u, a, *v, b);
                }
            }
        }
    }
    top
}

fn check_surface(s: &NurbsSurface, n: usize, what: &str) -> [[f64; 4]; 4] {
    let bound = s.partial_bounds().unwrap();
    let top = sampled_partials(s, n);
    for i in 0..4 {
        for j in 0..4 {
            assert!(
                top[i][j] <= bound[i][j] * (1.0 + SLACK),
                "{what}: partial ({i}, {j}): sampled {} over bound {}",
                top[i][j],
                bound[i][j]
            );
        }
    }
    bound
}

fn flat(b: [[f64; 4]; 4]) -> [f64; 16] {
    let mut out = [0.0; 16];
    for i in 0..4 {
        for j in 0..4 {
            out[4 * i + j] = b[i][j];
        }
    }
    out
}

// ---- the shapes used ----

const BEZIER3: [f64; 8] = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
const BEZIER2: [f64; 6] = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

/// First hodograph point the largest at every order: see the exact test.
const CUBIC_POINTS: [[f64; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [4.0, 3.0, 0.0],
    [6.0, 3.0, 4.0],
    [7.0, 3.0, 4.0],
];

fn cubic() -> NurbsCurve {
    curve(3, &BEZIER3, &CUBIC_POINTS, &[1.0; 4])
}

/// The rational quadratic of the exact test.
fn rational_quadratic() -> NurbsCurve {
    curve(
        2,
        &BEZIER2,
        &[[0.0, 0.0, 0.0], [2.0, 3.0, 0.0], [4.0, 0.0, 0.0]],
        &[1.0, 0.5, 1.0],
    )
}

/// A quarter of the unit circle, exact: weights 1, sqrt(2)/2, 1.
fn quarter_circle() -> NurbsCurve {
    curve(
        2,
        &BEZIER2,
        &[[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
        &[1.0, 0.5_f64.sqrt(), 1.0],
    )
}

/// Two quadratic spans, uneven, polynomial.
fn two_span_quadratic() -> NurbsCurve {
    curve(
        2,
        &[0.0, 0.0, 0.0, 1.0, 3.0, 3.0, 3.0],
        &[
            [0.0, 0.0, 0.0],
            [3.0, 4.0, 0.0],
            [6.0, 0.0, 5.0],
            [9.0, 4.0, 0.0],
        ],
        &[1.0; 4],
    )
}

/// Rational cubic, two spans, uneven weights.
fn rational_cubic() -> NurbsCurve {
    curve(
        3,
        &[0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
        &[
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [3.0, 3.0, 1.0],
            [5.0, 1.0, 2.0],
            [6.0, 0.0, 0.0],
        ],
        &[1.0, 2.0, 0.5, 3.0, 1.0],
    )
}

/// Quadratic, with a double interior knot: C0 at t = 1, so the first
/// derivative jumps there.
fn c0_curve() -> NurbsCurve {
    curve(
        2,
        &[0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0],
        &[
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [2.0, 0.0, 1.0],
            [3.0, -2.0, 0.0],
            [4.0, 0.0, 2.0],
        ],
        &[1.0; 5],
    )
}

/// The same with weights, so the C0 knot is rational.
fn c0_rational_curve() -> NurbsCurve {
    curve(
        2,
        &[0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0],
        &[
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [2.0, 0.0, 1.0],
            [3.0, -2.0, 0.0],
            [4.0, 0.0, 2.0],
        ],
        &[1.0, 0.7, 2.0, 0.4, 1.5],
    )
}

/// Biquadratic, C1 in u (single interior knot) and C0 in v (double), with
/// weights from a generator: a generic rational surface.
fn generic_surface(seed: u64, wild: f64) -> NurbsSurface {
    let mut rng = Rng(seed);
    let (nu, nv) = (4, 5);
    let mut p = Vec::new();
    let mut w = Vec::new();
    for _ in 0..nu * nv {
        p.push([
            rng.range(-5.0, 5.0),
            rng.range(-5.0, 5.0),
            rng.range(-5.0, 5.0),
        ]);
        w.push(rng.range(1.0 / wild, wild));
    }
    surface(
        (2, &[0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0]),
        (2, &[0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0]),
        &p,
        &w,
    )
}

/// A quarter cylinder: the quarter circle in u, a line of length 2 in v.
fn quarter_cylinder() -> NurbsSurface {
    let q = 0.5_f64.sqrt();
    surface(
        (2, &BEZIER2),
        (1, &[0.0, 0.0, 1.0, 1.0]),
        &[
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 2.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 2.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 2.0],
        ],
        &[1.0, 1.0, q, q, 1.0, 1.0],
    )
}

/// A polynomial bicubic patch, integer net.
fn bicubic() -> NurbsSurface {
    let mut p = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            let (x, y) = (i as f64, j as f64);
            // Cubic in each index, so every third difference is non-zero.
            p.push([2.0 * x, 3.0 * y, x * x * x * y * y * y / 8.0 + x * y - x]);
        }
    }
    surface((3, &BEZIER3), (3, &BEZIER3), &p, &[1.0; 16])
}

// ---- exact values ----

#[test]
fn a_cubic_bezier_bound_is_its_start_hodograph_to_every_order() {
    // Control points (0,0,0), (4,3,0), (6,3,4), (7,3,4). Hodograph points,
    // by hand: order 1 is 3 (P(i+1) - P(i)) = (12,9,0), (6,0,12), (3,0,0):
    // first the longest, length 15. Order 2 is 6 (P(i+2) - 2P(i+1) + P(i)) =
    // 6 (-2,-3,4) and 6 (-1,0,-4): first the longest, 6 sqrt(29). Order 3 is
    // 6 (1,3,-8), length 6 sqrt(74). The largest |P| is sqrt(74), the last.
    let b = cubic().derivative_bounds().unwrap();
    same(
        b,
        [
            74.0_f64.sqrt(),
            15.0,
            6.0 * 29.0_f64.sqrt(),
            6.0 * 74.0_f64.sqrt(),
        ],
        "cubic",
    );
}

#[test]
fn when_the_first_hodograph_point_is_largest_the_bound_is_the_start_derivative() {
    // The same fact through the trait, which shares nothing with the bound.
    let c = cubic();
    let d = c.derivatives(0.0, 3).unwrap();
    let b = c.derivative_bounds().unwrap();
    for (k, &bk) in b.iter().enumerate().skip(1) {
        let at_start = d.get(k).unwrap().length();
        assert!(
            (bk - at_start).abs() <= SLACK * at_start,
            "order {k}: bound {bk} against |C^({k})(0)| {at_start}"
        );
    }
}

#[test]
fn a_quadratic_bezier_bound_is_its_start_derivative_at_orders_one_and_two() {
    // (0,0,0), (3,4,0), (6,0,0): C' (0) = 2 (3,4,0), C'' = 2 (P2 - 2P1 + P0)
    // = 2 (0,-8,0): lengths 10 and 16, constant second derivative.
    let c = curve(
        2,
        &BEZIER2,
        &[[0.0, 0.0, 0.0], [3.0, 4.0, 0.0], [6.0, 0.0, 0.0]],
        &[1.0; 3],
    );
    let b = c.derivative_bounds().unwrap();
    same([b[1], b[2], b[3]], [10.0, 16.0, 0.0], "quadratic");
}

#[test]
fn a_degree_one_polynomial_has_only_a_first_derivative() {
    // A line over [0, 2] from (0,0,0) to (6,8,0): C' = (3,4,0).
    let c = curve(
        1,
        &[0.0, 0.0, 2.0, 2.0],
        &[[0.0, 0.0, 0.0], [6.0, 8.0, 0.0]],
        &[1.0, 1.0],
    );
    assert_eq!(c.derivative_bounds().unwrap()[1..], [5.0, 0.0, 0.0]);
}

#[test]
fn bounds_equal_the_spec_formula_worked_in_rationals() {
    // Python `fractions`, the formula of the spec: weights over their
    // largest, shift to the midpoint of the box, hodograph by repeated
    // differencing, b_k = (a_k + sum C(k,i) omega_i b_(k-i)) / w_min; norms at
    // 50 digits. Data: the shapes in this file, named as the functions are.
    //
    // rational_quadratic: weights 1, 1/2, 1 over (0,0,0), (2,3,0), (4,0,0).
    same(
        rational_quadratic().derivative_bounds().unwrap(),
        [
            4.0,
            17.041594578792296,
            96.16637831516918,
            781.4974048365226,
        ],
        "rational_quadratic",
    );
    // two_span_quadratic, polynomial: knots 0 0 0 1 3 3 3.
    same(
        two_span_quadratic().derivative_bounds().unwrap(),
        [9.848857801796104, 10.0, 11.86966254317657, 0.0],
        "two_span_quadratic",
    );
    // rational_cubic: knots 0 0 0 0 1/2 1 1 1 1, weights 1 2 1/2 3 1.
    same(
        rational_cubic().derivative_bounds().unwrap(),
        [6.0, 1.44e+02, 7852.405882309075, 635040.8177688011],
        "rational_cubic",
    );
}

#[test]
fn the_surface_bound_equals_the_spec_formula_worked_in_rationals() {
    // As above, in two variables, all 16 entries. Net: 3 x 3, biquadratic
    // Bezier, point (i, j) = (2i, 3j, ij + i - j) at index 3i + j, weights
    // 1, 1/2, 1 / 1/2, 1/3, 1/2 / 1, 1/2, 1.
    let mut p = Vec::new();
    for i in 0..3 {
        for j in 0..3 {
            let (x, y) = (i as f64, j as f64);
            p.push([2.0 * x, 3.0 * y, x * y + x - y]);
        }
    }
    let third = 1.0 / 3.0;
    let w = [1.0, 0.5, 1.0, 0.5, third, 0.5, 1.0, 0.5, 1.0];
    let s = surface((2, &BEZIER2), (2, &BEZIER2), &p, &w);
    let expected = [
        [
            8.246211251235321,
            36.52119160011394,
            264.24020690810136,
            3035.543310974963,
        ],
        [
            37.501996307190254,
            273.1422156040133,
            3020.2198765679786,
            45252.55978420888,
        ],
        [
            271.1544724020821,
            3044.983156967119,
            45233.279385409944,
            845328.7154144248,
        ],
        [
            3115.4261851481633,
            45821.588429218355,
            849583.7852097108,
            18997972.328795172,
        ],
    ];
    same(flat(s.partial_bounds().unwrap()), flat(expected), "surface");
}

// ---- dense sampling ----

#[test]
fn the_bound_is_never_below_a_derivative_of_a_polynomial_curve() {
    for (name, c) in [
        ("cubic", cubic()),
        ("two_span_quadratic", two_span_quadratic()),
    ] {
        check_curve(&c, 50_000, name);
    }
}

#[test]
fn the_bound_is_never_below_a_derivative_of_a_rational_curve() {
    for (name, c) in [
        ("rational_quadratic", rational_quadratic()),
        ("rational_cubic", rational_cubic()),
    ] {
        check_curve(&c, 50_000, name);
    }
}

#[test]
fn the_bound_holds_on_a_quarter_circle() {
    let c = quarter_circle();
    let b = check_curve(&c, 100_000, "quarter circle");
    // |C(t)| <= 1 on the unit circle, and the control points reach sqrt(2).
    assert!(b[0] >= 1.0 * (1.0 - SLACK));
}

#[test]
fn the_bound_covers_both_sides_of_a_c0_knot() {
    for (name, c) in [("c0", c0_curve()), ("c0 rational", c0_rational_curve())] {
        let b = check_curve(&c, 50_000, name);
        // The oracle must have something to cover: the first derivative
        // differs across the knot.
        let before = c.derivatives_from(1.0, 3, Side::Before).unwrap();
        let after = c.derivatives_from(1.0, 3, Side::After).unwrap();
        let jump = (before.get(1).unwrap() - after.get(1).unwrap()).length();
        assert!(jump > 0.1, "{name}: no jump to test, {jump}");
        // Both one-sided values, orders 1 to 3, are under the bound.
        for (k, &bk) in b.iter().enumerate().skip(1) {
            for d in [&before, &after] {
                let l = d.get(k).unwrap().length();
                assert!(l <= bk * (1.0 + SLACK), "{name}: order {k}: {l} over {bk}");
            }
        }
    }
}

#[test]
fn the_bound_holds_for_random_curves_of_degree_one_to_five() {
    let mut rng = Rng(7);
    for case in 0..40 {
        let degree = 1 + case % 5;
        // Interior knots: 0 to 4 of them, each of multiplicity 1..=degree.
        let mut interior: Vec<f64> = Vec::new();
        let mut at = 0.0;
        for _ in 0..(case % 5) {
            at += rng.range(0.2, 1.5);
            let multiplicity = 1 + (rng.next() * degree as f64) as usize % degree;
            for _ in 0..multiplicity {
                interior.push(at);
            }
        }
        let end = at + rng.range(0.2, 1.5);
        let mut knots = vec![0.0; degree + 1];
        knots.extend(interior);
        knots.extend(vec![end; degree + 1]);
        let n = knots.len() - degree - 1;
        let p: Vec<[f64; 3]> = (0..n)
            .map(|_| {
                [
                    rng.range(-9.0, 9.0),
                    rng.range(-9.0, 9.0),
                    rng.range(-9.0, 9.0),
                ]
            })
            .collect();
        let rational = case % 2 == 1;
        let w: Vec<f64> = (0..n)
            .map(|_| if rational { rng.range(0.1, 4.0) } else { 1.0 })
            .collect();
        let c = curve(degree, &knots, &p, &w);
        check_curve(
            &c,
            10_000,
            &format!("random curve {case} (degree {degree})"),
        );
    }
}

#[test]
fn the_bound_holds_for_a_plane_curve_too() {
    let c = curve2(
        3,
        &[0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
        &[[0.0, 0.0], [1.0, 2.0], [3.0, 3.0], [5.0, 1.0], [6.0, 0.0]],
        &[1.0, 2.0, 0.5, 3.0, 1.0],
    );
    check_curve2(&c, 50_000, "plane rational cubic");
    let c0 = curve2(
        2,
        &[0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0],
        &[[0.0, 0.0], [1.0, 2.0], [2.0, 0.0], [3.0, -2.0], [4.0, 0.0]],
        &[1.0, 0.7, 2.0, 0.4, 1.5],
    );
    check_curve2(&c0, 50_000, "plane c0");
}

#[test]
fn a_plane_curve_has_the_bounds_of_the_same_curve_in_space() {
    let w = [1.0, 2.0, 0.5, 3.0, 1.0];
    let knots = [0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
    let plane = [[0.0, 0.0], [1.0, 2.0], [3.0, 3.0], [5.0, 1.0], [6.0, 0.0]];
    let space: Vec<[f64; 3]> = plane.iter().map(|&[u, v]| [u, v, 0.0]).collect();
    same(
        curve2(3, &knots, &plane, &w).derivative_bounds().unwrap(),
        curve(3, &knots, &space, &w).derivative_bounds().unwrap(),
        "plane against space",
    );
}

#[test]
fn the_bound_is_never_below_a_partial_of_a_generic_rational_surface() {
    // 100 x 100 grid, plus both sides of the C1 knot in u and the C0 knot in
    // v: all sixteen partials, orders up to 6 in total.
    for seed in [1, 2, 3] {
        check_surface(
            &generic_surface(seed, 2.5),
            100,
            &format!("generic seed {seed}"),
        );
    }
}

#[test]
fn the_bound_holds_for_a_surface_with_weights_far_apart() {
    check_surface(&generic_surface(11, 20.0), 100, "wild weights");
}

#[test]
fn the_bound_holds_for_a_quarter_cylinder_and_a_bicubic_patch() {
    check_surface(&quarter_cylinder(), 100, "quarter cylinder");
    check_surface(&bicubic(), 100, "bicubic");
}

#[test]
fn a_polynomial_surface_has_no_partial_above_its_degree() {
    // A bicubic patch with cubic third differences: the (3, 3) entry is a
    // mixed partial of the top order in both, and non-zero.
    let b = bicubic().partial_bounds().unwrap();
    assert!(b[3][3] > 0.0);
    // A bilinear patch: all of (2, j) and (i, 2) with i, j >= 2 vanish.
    let bilinear = surface(
        (1, &[0.0, 0.0, 1.0, 1.0]),
        (1, &[0.0, 0.0, 1.0, 1.0]),
        &[
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 3.0],
        ],
        &[1.0; 4],
    );
    let b = bilinear.partial_bounds().unwrap();
    for (i, row) in b.iter().enumerate() {
        for (j, &x) in row.iter().enumerate() {
            if i >= 2 || j >= 2 {
                assert_eq!(x, 0.0, "({i}, {j})");
            }
        }
    }
    // (1, 1) is the twist P11 - P10 - P01 + P00 = (0, 0, 1) here.
    assert!((b[1][1] - 1.0).abs() <= SLACK);
}

// ---- invariances ----

/// Dyadic data, so a translation by a power of two is exact.
fn dyadic_rational_curve() -> NurbsCurve {
    curve(
        3,
        &[0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
        &[
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [3.0, 3.0, 1.0],
            [5.0, 1.0, 2.0],
            [6.0, 0.0, 0.0],
        ],
        &[1.0, 2.0, 0.5, 3.0, 1.0],
    )
}

fn moved(c: &NurbsCurve, by: [f64; 3]) -> NurbsCurve {
    let p: Vec<[f64; 3]> = c
        .control_points()
        .iter()
        .map(|q| [q.x + by[0], q.y + by[1], q.z + by[2]])
        .collect();
    curve(c.degree(), c.knots().as_slice(), &p, c.weights())
}

fn scaled_points(c: &NurbsCurve, s: f64) -> NurbsCurve {
    let p: Vec<[f64; 3]> = c
        .control_points()
        .iter()
        .map(|q| [q.x * s, q.y * s, q.z * s])
        .collect();
    curve(c.degree(), c.knots().as_slice(), &p, c.weights())
}

fn scaled_weights(c: &NurbsCurve, f: f64) -> NurbsCurve {
    let w: Vec<f64> = c.weights().iter().map(|w| w * f).collect();
    let p: Vec<[f64; 3]> = c.control_points().iter().map(|q| [q.x, q.y, q.z]).collect();
    curve(c.degree(), c.knots().as_slice(), &p, &w)
}

#[test]
fn translating_the_control_points_leaves_the_derivative_bounds_alone() {
    // 2^20, -2^18, 2^19: exact in binary, so the points move without rounding.
    let by = [1_048_576.0, -262_144.0, 524_288.0];
    for (name, c) in [
        ("cubic", cubic()),
        ("two_span_quadratic", two_span_quadratic()),
        ("rational_cubic", dyadic_rational_curve()),
        ("c0 rational", c0_rational_curve()),
    ] {
        let a = c.derivative_bounds().unwrap();
        let b = moved(&c, by).derivative_bounds().unwrap();
        same([a[1], a[2], a[3]], [b[1], b[2], b[3]], name);
    }
}

#[test]
fn translating_a_surface_leaves_its_partial_bounds_alone_except_the_position() {
    let s = quarter_cylinder();
    let by = [1_048_576.0, -262_144.0, 524_288.0];
    let p: Vec<[f64; 3]> = s
        .control_points()
        .iter()
        .map(|q| [q.x + by[0], q.y + by[1], q.z + by[2]])
        .collect();
    let moved = surface(
        (s.u_degree(), s.u_knots().as_slice()),
        (s.v_degree(), s.v_knots().as_slice()),
        &p,
        s.weights(),
    );
    let (a, b) = (s.partial_bounds().unwrap(), moved.partial_bounds().unwrap());
    for i in 0..4 {
        for j in 0..4 {
            if (i, j) != (0, 0) {
                same([a[i][j]], [b[i][j]], &format!("({i}, {j})"));
            }
        }
    }
    // [0][0] is max |P|: it follows the points.
    assert!(b[0][0] > 1.0e6);
}

#[test]
fn scaling_all_weights_leaves_every_entry_alone() {
    for f in [1e-100, 1e100, 3.0, 0.125] {
        for (name, c) in [
            ("rational_cubic", rational_cubic()),
            ("quarter circle", quarter_circle()),
            ("c0 rational", c0_rational_curve()),
        ] {
            same(
                c.derivative_bounds().unwrap(),
                scaled_weights(&c, f).derivative_bounds().unwrap(),
                &format!("{name} x {f:e}"),
            );
        }
    }
}

#[test]
fn scaling_all_weights_of_a_surface_leaves_every_entry_alone() {
    let s = generic_surface(5, 2.5);
    for f in [1e-100, 1e100] {
        let w: Vec<f64> = s.weights().iter().map(|w| w * f).collect();
        let p: Vec<[f64; 3]> = s.control_points().iter().map(|q| [q.x, q.y, q.z]).collect();
        let t = surface(
            (s.u_degree(), s.u_knots().as_slice()),
            (s.v_degree(), s.v_knots().as_slice()),
            &p,
            &w,
        );
        same(
            flat(s.partial_bounds().unwrap()),
            flat(t.partial_bounds().unwrap()),
            &format!("x {f:e}"),
        );
    }
}

#[test]
fn scaling_the_points_scales_every_entry_by_the_magnitude() {
    for s in [2.5_f64, -3.0, 1e-3, 1e6, -1e-3] {
        for (name, c) in [
            ("cubic", cubic()),
            ("rational_cubic", rational_cubic()),
            ("quarter circle", quarter_circle()),
            ("c0 rational", c0_rational_curve()),
        ] {
            same(
                scaled(c.derivative_bounds().unwrap(), s.abs()),
                scaled_points(&c, s).derivative_bounds().unwrap(),
                &format!("{name} x {s:e}"),
            );
        }
    }
}

#[test]
fn scaling_a_surface_scales_every_partial_bound() {
    let s = generic_surface(9, 2.5);
    for f in [2.5_f64, -3.0, 1e-3, 1e6] {
        let p: Vec<[f64; 3]> = s
            .control_points()
            .iter()
            .map(|q| [q.x * f, q.y * f, q.z * f])
            .collect();
        let t = surface(
            (s.u_degree(), s.u_knots().as_slice()),
            (s.v_degree(), s.v_knots().as_slice()),
            &p,
            s.weights(),
        );
        same(
            scaled(flat(s.partial_bounds().unwrap()), f.abs()),
            flat(t.partial_bounds().unwrap()),
            &format!("x {f:e}"),
        );
    }
}

// ---- symmetry ----

#[test]
fn a_reversed_curve_has_the_same_bounds() {
    for (name, c) in [
        ("cubic", cubic()),
        ("two_span_quadratic", two_span_quadratic()),
        ("rational_cubic", rational_cubic()),
        ("quarter circle", quarter_circle()),
        ("c0 rational", c0_rational_curve()),
    ] {
        same(
            c.derivative_bounds().unwrap(),
            c.reversed().unwrap().derivative_bounds().unwrap(),
            name,
        );
    }
}

#[test]
fn a_reversed_plane_curve_has_the_same_bounds() {
    let c = curve2(
        2,
        &[0.0, 0.0, 0.0, 1.0, 3.0, 3.0, 3.0],
        &[[0.0, 0.0], [3.0, 4.0], [6.0, 0.0], [9.0, 4.0]],
        &[1.0, 2.0, 0.5, 1.0],
    );
    same(
        c.derivative_bounds().unwrap(),
        c.reversed().unwrap().derivative_bounds().unwrap(),
        "plane",
    );
}

#[test]
fn transposing_a_surface_net_swaps_the_two_indices() {
    for (name, s) in [
        ("generic", generic_surface(4, 2.5)),
        ("quarter cylinder", quarter_cylinder()),
        ("bicubic", bicubic()),
    ] {
        let (nu, nv) = (
            s.u_knots().control_point_count(),
            s.v_knots().control_point_count(),
        );
        let mut p = vec![[0.0; 3]; nu * nv];
        let mut w = vec![0.0; nu * nv];
        for i in 0..nu {
            for j in 0..nv {
                let q = s.control_points()[i * nv + j];
                p[j * nu + i] = [q.x, q.y, q.z];
                w[j * nu + i] = s.weights()[i * nv + j];
            }
        }
        let t = surface(
            (s.v_degree(), s.v_knots().as_slice()),
            (s.u_degree(), s.u_knots().as_slice()),
            &p,
            &w,
        );
        let (a, b) = (s.partial_bounds().unwrap(), t.partial_bounds().unwrap());
        for i in 0..4 {
            for j in 0..4 {
                same([a[i][j]], [b[j][i]], &format!("{name} ({i}, {j})"));
            }
        }
    }
}

// ---- dynamic range ----

#[test]
fn the_bound_holds_at_a_millimetre_scale_a_thousandth_and_a_million() {
    for s in [1e-3, 1.0, 1e6] {
        for (name, c) in [
            ("rational_cubic", rational_cubic()),
            ("quarter circle", quarter_circle()),
            ("c0 rational", c0_rational_curve()),
        ] {
            check_curve(&scaled_points(&c, s), 20_000, &format!("{name} x {s:e}"));
        }
    }
}

#[test]
fn a_small_curve_far_from_the_origin_keeps_its_bounds() {
    // A 1e-3 curve at 2^20 from the origin: the shift to the box's middle
    // keeps the small differences, which a bound taken from the absolute
    // coordinates would lose.
    let small = scaled_points(&cubic(), 1e-3);
    let far = moved(&small, [1_048_576.0, 1_048_576.0, 1_048_576.0]);
    // The input points are not exact now (2^20 + 1e-3 k rounds), so compare
    // with the curve actually stored, translated back exactly.
    let back = moved(&far, [-1_048_576.0, -1_048_576.0, -1_048_576.0]);
    let (a, b) = (
        far.derivative_bounds().unwrap(),
        back.derivative_bounds().unwrap(),
    );
    same([a[1], a[2], a[3]], [b[1], b[2], b[3]], "far against back");
}

#[test]
fn a_million_scale_surface_is_bounded_too() {
    let s = generic_surface(6, 2.5);
    let p: Vec<[f64; 3]> = s
        .control_points()
        .iter()
        .map(|q| [q.x * 1e6, q.y * 1e6, q.z * 1e6])
        .collect();
    let big = surface(
        (s.u_degree(), s.u_knots().as_slice()),
        (s.v_degree(), s.v_knots().as_slice()),
        &p,
        s.weights(),
    );
    check_surface(&big, 60, "1e6");
}

// ---- errors ----

#[test]
fn a_value_out_of_range_on_the_way_is_an_overflow() {
    // Differences of control points at +-1.7e308 are not finite.
    let c = curve(
        1,
        &[0.0, 0.0, 1.0, 1.0],
        &[[-1.7e308, 0.0, 0.0], [1.7e308, 0.0, 0.0]],
        &[1.0, 1.0],
    );
    assert_eq!(c.derivative_bounds(), Err(NurbsError::Overflow));
    let q = curve2(
        2,
        &BEZIER2,
        &[[-1.7e308, 0.0], [0.0, 0.0], [1.7e308, 0.0]],
        &[1.0; 3],
    );
    assert_eq!(q.derivative_bounds(), Err(NurbsError::Overflow));
    let s = surface(
        (1, &[0.0, 0.0, 1.0, 1.0]),
        (1, &[0.0, 0.0, 1.0, 1.0]),
        &[
            [-1.7e308, 0.0, 0.0],
            [-1.7e308, 1.0, 0.0],
            [1.7e308, 0.0, 0.0],
            [1.7e308, 1.0, 0.0],
        ],
        &[1.0; 4],
    );
    assert_eq!(s.partial_bounds(), Err(NurbsError::Overflow));
}

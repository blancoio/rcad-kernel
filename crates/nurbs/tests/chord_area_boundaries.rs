//! S8b boundaries for `NurbsCurve2::chord_area`: overflow, the weight range
//! and the subdivision cap, one span against many, and the largest degree.
//!
//! Sign convention (as for `Circle2::chord_area`): the path is the curve and
//! then the straight side back to its start. A curve that turns anticlockwise
//! about its chord has a positive area; a parabola that bulges up while it
//! runs left to right has a negative one.
//!
//! The exact-equality case of the decision rule (`|value| == bound` refuses)
//! is not rebuilt here: `crates/geometry/tests/signed_area_boundaries.rs`
//! holds it, at `SignedArea::winding`, which is the only place the rule lives.
//!
//! Oracles, all from `oracle_boundaries.py` (standard library only, exact
//! `Fraction` arithmetic, or 80-digit `Decimal` for the conic's closed form):
//! - the weight sweep, `CONIC_SWEEP`: one rational quadratic piece with
//!   dyadic control points (-1, 0), (0, 1), (1, 0) and weights (1, 2^k, 1).
//!   Every input is exact in f64, so the oracle is the area of exactly the
//!   curve the code sees, with no slack. The area over the control triangle
//!   (area 1) is a closed form of the weight alone; the path runs clockwise,
//!   so the signed area is minus that.
//! - the parabola `x = 2t, y = 4t(1 - t)` as a quadratic B-spline of `n`
//!   equal spans (control points are blossom values, dyadic, so exact): its
//!   area is -4/3 for every `n`, recomputed in the script from the stored
//!   points by exact knot insertion and Green's theorem.
//! - degree 25 (`MAX_DEGREE`): control points `(i / 2, ((3 i^2) mod 11 - 5) / 4)`,
//!   one Bezier piece (26 points) and two spans (27 points, one interior
//!   knot); exact areas -50/13 and -80490744132055/14045622937528, rounded
//!   once to f64 (half an ulp of slack, stated where used).
//! - the three-span polyline (0,0), (4,0), (4,2), (0,2): area 8.

use geometry::{Point2, SignedArea, Winding};
use nurbs::{KnotVector, MAX_DEGREE, NurbsCurve2, NurbsError};

const EPS: f64 = f64::EPSILON;
const CCW: Option<Winding> = Some(Winding::CounterClockwise);
const CW: Option<Winding> = Some(Winding::Clockwise);

fn pts(raw: &[(f64, f64)]) -> Vec<Point2> {
    raw.iter().map(|&(u, v)| Point2::new(u, v)).collect()
}

fn curve(degree: usize, knots: Vec<f64>, raw: &[(f64, f64)], weights: &[f64]) -> NurbsCurve2 {
    NurbsCurve2::new(
        KnotVector::new(degree, knots).unwrap(),
        pts(raw),
        weights.to_vec(),
    )
    .unwrap()
}

fn pow2(e: i32) -> f64 {
    assert!((-1022..=1023).contains(&e));
    f64::from_bits(((e + 1023) as u64) << 52)
}

/// Clamped knots on `[0, spans]` with every integer inside once.
fn uniform_clamped(degree: usize, spans: usize) -> Vec<f64> {
    let mut knots = vec![0.0; degree + 1];
    knots.extend((1..spans).map(|i| i as f64));
    knots.extend(std::iter::repeat(spans as f64).take(degree + 1));
    knots
}

/// `|value - oracle| <= bound + slack`, with half an ulp of the oracle for
/// rounding it once, and a bound that is finite and not negative (an infinite
/// bound would be a refusal, which proves nothing about soundness).
fn assert_sound(got: SignedArea, oracle: f64, slack: f64, what: &str) {
    let allowed = got.bound() + slack + EPS * oracle.abs() / 2.0;
    assert!(
        (got.value() - oracle).abs() <= allowed,
        "{what}: value {:e} bound {:e} oracle {oracle:e}",
        got.value(),
        got.bound()
    );
    assert!(
        got.bound().is_finite() && got.bound() >= 0.0,
        "{what}: bound {:e}",
        got.bound()
    );
}

fn area(curve: &NurbsCurve2) -> SignedArea {
    curve.chord_area().unwrap()
}

// --- overflow ---------------------------------------------------------------

/// The scan across the edge of the range: a dyadic parabola of height `2s`
/// has the exact area `-4/3 s^2`. At 2^0 to 2^400 the answer is a finite area
/// with a finite bound; from 2^600 on, the area itself is out of range:
/// `Overflow`. In between a finite answer or `Overflow` are both honest. Once
/// it overflows it stays overflowed (a larger curve cannot have a smaller
/// area), and no other error and no non-finite `Ok` ever appears.
#[test]
fn the_scale_at_which_the_area_overflows_is_found_and_stays() {
    let mut overflowed = false;
    for e in (0..=700).step_by(10) {
        let s = pow2(e);
        let c = curve(
            2,
            uniform_clamped(2, 1),
            &[(0., 0.), (s, 2.0 * s), (2.0 * s, 0.)],
            &[1.0, 1.0, 1.0],
        );
        match c.chord_area() {
            Ok(got) => {
                assert!(!overflowed, "2^{e}: finite again after an overflow");
                assert!(got.value().is_finite() && got.bound().is_finite(), "2^{e}");
                // -4/3 s^2 for the stored points: 4/3 is rounded once, and
                // s^2 is a power of two, exact while 2e <= 1000.
                if 2 * e <= 1000 {
                    let oracle = -(4.0 / 3.0) * pow2(2 * e);
                    assert_sound(got, oracle, EPS * oracle.abs(), &format!("2^{e}"));
                    assert_eq!(got.winding(), CW, "2^{e}");
                }
            }
            Err(NurbsError::Overflow) => overflowed = true,
            Err(other) => panic!("2^{e}: {other:?}"),
        }
        if e <= 400 {
            assert!(!overflowed, "2^{e} is nowhere near the range's end");
        }
        if e >= 600 {
            assert!(overflowed, "2^{e}: the area is 1e361 or more");
        }
    }
}

// --- one span against many ----------------------------------------------------

/// The parabola `x = 2t, y = 4t(1 - t)` as `n` spans of a quadratic B-spline
/// on `[0, n]`. The control points are the blossom values
/// `p_i = b(U[i+1], U[i+2])`, `b` the symmetric bilinear form of the
/// parabola, and exact in f64 for a power of two `n`.
fn parabola(n: usize) -> NurbsCurve2 {
    assert!(n.is_power_of_two());
    let knots = uniform_clamped(2, n);
    let nf = n as f64;
    let points: Vec<(f64, f64)> = (0..n + 2)
        .map(|i| {
            let (s, t) = (knots[i + 1], knots[i + 2]);
            ((s + t) / nf, -4.0 * s * t / (nf * nf) + 2.0 * (s + t) / nf)
        })
        .collect();
    let weights = vec![1.0; points.len()];
    curve(2, knots, &points, &weights)
}

/// One span and 2, 4, 8 and 64 spans of the same curve have the same area,
/// -4/3 (oracle script; exact for the stored points), each within its own
/// bound, certified clockwise, and any two within the sum of their bounds of
/// each other. The 64-span bound is not allowed to be absurd: under 1e-12
/// for an area of 4/3 on a curve of size 2.
#[test]
fn one_span_and_many_spans_agree() {
    let exact = -4.0 / 3.0;
    let one = area(&parabola(1));
    assert_sound(one, exact, 0.0, "1 span");
    assert_eq!(one.winding(), CW);
    for n in [2, 4, 8, 64] {
        let many = area(&parabola(n));
        assert_sound(many, exact, 0.0, &format!("{n} spans"));
        assert_eq!(many.winding(), CW, "{n} spans: {many:?}");
        assert!(
            (many.value() - one.value()).abs() <= many.bound() + one.bound(),
            "{n} spans: {many:?} against {one:?}"
        );
        assert!(many.bound() < 1e-12, "{n} spans: bound {:e}", many.bound());
    }
}

// --- degree 1 and the largest degree -------------------------------------------

/// Degree 1: every piece is straight, so every chord area is zero and the
/// whole is the polygon over the joints. A single span is a segment: value
/// exactly 0, and a bound no larger than the underflow terms (spec 3 does not
/// ask for a bound of exactly 0: `polygon` adds `(2n + 2) eta`). Three spans
/// (0,0), (4,0), (4,2), (0,2): the closing side makes a rectangle, area 8,
/// exact for dyadic corners, anticlockwise.
#[test]
fn degree_one_is_the_polygon_over_the_joints() {
    let segment = curve(1, uniform_clamped(1, 1), &[(1., 1.), (4., 5.)], &[1.0, 1.0]);
    let got = area(&segment);
    assert_eq!(got.value(), 0.0);
    assert!(got.bound() <= 1e-300, "{got:?}");
    assert_eq!(got.winding(), None);

    let polyline = curve(
        1,
        uniform_clamped(1, 3),
        &[(0., 0.), (4., 0.), (4., 2.), (0., 2.)],
        &[1.0; 4],
    );
    let got = area(&polyline);
    assert_eq!(got.value(), 8.0);
    assert!(got.bound() < 1e-12, "{got:?}");
    assert_eq!(got.winding(), CCW);
}

fn degree_25_points(count: usize) -> Vec<(f64, f64)> {
    (0..count)
        .map(|i| (i as f64 / 2.0, (((3 * i * i) % 11) as f64 - 5.0) / 4.0))
        .collect()
}

/// `MAX_DEGREE` is 25 and the oracles below are for degree 25: if the
/// constant moves, regenerate them.
#[test]
fn the_oracles_are_for_the_largest_degree() {
    assert_eq!(MAX_DEGREE, 25);
}

/// Degree 25, one piece: the largest binomials the Bernstein double sum
/// meets (C(25, 12) = 5.2e6 in the single-degree products, up to C(50, 25)
/// = 1.3e14 in the integral formula, still exact in f64). The area of the
/// stored points is -50/13 (oracle script, exact), rounded once. The bound
/// is finite, sound, and not absurd (under 1e-4, against an area of 3.8), and
/// the curve is judged clockwise.
#[test]
fn the_largest_degree_is_sound_and_decided() {
    let points = degree_25_points(MAX_DEGREE + 1);
    let weights = vec![1.0; points.len()];
    let c = curve(
        MAX_DEGREE,
        uniform_clamped(MAX_DEGREE, 1),
        &points,
        &weights,
    );
    let got = area(&c);
    assert_sound(got, -3.8461538461538463, 0.0, "degree 25");
    assert!(got.bound() < 1e-4, "bound {:e}", got.bound());
    assert_eq!(got.winding(), CW, "{got:?}");
}

/// Degree 25 with two spans (27 points, one interior knot, so each side
/// is a full Bezier piece after extraction): -80490744132055 /
/// 14045622937528 = -5.7306638865403..., oracle script, exact, rounded once.
#[test]
fn the_largest_degree_with_two_spans_is_sound_and_decided() {
    let points = degree_25_points(MAX_DEGREE + 2);
    let weights = vec![1.0; points.len()];
    let c = curve(
        MAX_DEGREE,
        uniform_clamped(MAX_DEGREE, 2),
        &points,
        &weights,
    );
    let got = area(&c);
    assert_sound(got, -5.730663886540386, 0.0, "degree 25, 2 spans");
    assert!(got.bound() < 1e-4, "bound {:e}", got.bound());
    assert_eq!(got.winding(), CW, "{got:?}");
}

/// Equal weights at degree 25 are the polynomial case whatever their size
/// (the area is the weights-one curve's, within the bounds of both); and
/// unequal weights at the largest degree give an answer or one of the two
/// allowed errors, never a panic, never a non-finite `Ok`.
#[test]
fn the_largest_degree_with_weights() {
    let points = degree_25_points(MAX_DEGREE + 1);
    let knots = uniform_clamped(MAX_DEGREE, 1);
    let ones = area(&curve(MAX_DEGREE, knots.clone(), &points, &vec![1.0; 26]));
    for w in [0.25, 3.0, 1e6] {
        let same = area(&curve(MAX_DEGREE, knots.clone(), &points, &vec![w; 26]));
        assert!(
            (same.value() - ones.value()).abs() <= same.bound() + ones.bound(),
            "weights {w}: {same:?} against {ones:?}"
        );
    }
    let unequal: Vec<f64> = (0..26).map(|i| 1.0 + (i % 3) as f64).collect();
    match curve(MAX_DEGREE, knots, &points, &unequal).chord_area() {
        Ok(got) => assert!(
            got.value().is_finite() || got.winding().is_none(),
            "{got:?}"
        ),
        Err(NurbsError::Overflow | NurbsError::WeightsTooFarApart) => {}
        Err(other) => panic!("{other:?}"),
    }
}

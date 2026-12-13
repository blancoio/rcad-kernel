//! S8a-1 boundaries for `SignedArea`: the threshold (`>` certifies, `<=`
//! refuses), zero and non-finite inputs, and the ends of the dynamic range.
//! NOT COMPILED until the API exists. Names are provisional (spec Q1).
//!
//! The decision rule (spec 1.1): `value > bound` is anticlockwise,
//! `-value > bound` is clockwise, everything else (`<=`, a NaN value, a
//! non-finite bound) is "too thin to judge", `None`.

use geometry::{Point2, SignedArea, Winding};

const CCW: Option<Winding> = Some(Winding::CounterClockwise);
const CW: Option<Winding> = Some(Winding::Clockwise);

fn p(u: f64, v: f64) -> Point2 {
    Point2::new(u, v)
}

fn points(corners: &[(f64, f64)]) -> Vec<Point2> {
    corners.iter().map(|&(u, v)| p(u, v)).collect()
}

fn next_up(x: f64) -> f64 {
    assert!(x.is_finite() && x > 0.0, "helper is for positive x");
    f64::from_bits(x.to_bits() + 1)
}

fn next_down(x: f64) -> f64 {
    assert!(x.is_finite() && x > 0.0, "helper is for positive x");
    f64::from_bits(x.to_bits() - 1)
}

/// 2^e as an f64, for e in -1022..=1023.
fn pow2(e: i32) -> f64 {
    assert!((-1022..=1023).contains(&e));
    f64::from_bits(((e + 1023) as u64) << 52)
}

// --- the threshold: `>` certifies, `<=` refuses (spec 5.2) ------------------

/// The bound is `b` in every row; the value sits exactly at it, one ulp over
/// it and one ulp under it, and the same three mirrored below zero. (Spec 5.2
/// writes "bound = 0" after the list of `b`; read here as the separate case
/// of the next two tests.)
#[test]
fn winding_certifies_strictly_above_the_bound() {
    for b in [1e-300, 1.0, 1e300] {
        let at = |value: f64| SignedArea::new(value, b).winding();
        assert_eq!(at(b), None, "value == bound refuses ({b:e})");
        assert_eq!(at(next_up(b)), CCW, "one ulp over certifies ({b:e})");
        assert_eq!(at(next_down(b)), None, "one ulp under refuses ({b:e})");
        assert_eq!(at(-b), None, "-value == bound refuses ({b:e})");
        assert_eq!(at(-next_up(b)), CW, "one ulp over, clockwise ({b:e})");
        assert_eq!(at(-next_down(b)), None, "one ulp under, clockwise ({b:e})");
    }
}

#[test]
fn zero_value_with_zero_bound_is_refused() {
    // `<=`, not `<`: an exact zero is never a sign, even with nothing to
    // blame on rounding.
    assert_eq!(SignedArea::new(0.0, 0.0).winding(), None);
    assert_eq!(SignedArea::new(-0.0, 0.0).winding(), None);
    assert_eq!(SignedArea::ZERO.winding(), None);
}

/// With bound 0 the rule is `value > 0`: the smallest subnormal, 2^-1074, is
/// already strictly over it. This is the bottom of the dynamic range, where
/// `>` and `>=` differ only at exactly zero (the test above).
#[test]
fn a_zero_bound_certifies_any_nonzero_value() {
    let tiny = f64::from_bits(1); // the smallest subnormal
    assert_eq!(SignedArea::new(tiny, 0.0).winding(), CCW);
    assert_eq!(SignedArea::new(-tiny, 0.0).winding(), CW);
}

/// A NaN compares false both ways, so `value > bound` and `-value > bound`
/// both fail and the rule refuses with no special case; an infinite bound
/// beats every finite value. The last row, inf against inf, is `>` on equal
/// values: refused, as at the threshold.
#[test]
fn nan_and_non_finite_bounds_refuse() {
    assert_eq!(SignedArea::new(f64::NAN, 0.0).winding(), None);
    assert_eq!(SignedArea::new(f64::NAN, 1.0).winding(), None);
    assert_eq!(SignedArea::new(1.0, f64::NAN).winding(), None);
    assert_eq!(SignedArea::new(-1.0, f64::NAN).winding(), None);
    assert_eq!(SignedArea::new(1e300, f64::INFINITY).winding(), None);
    assert_eq!(SignedArea::new(-1e300, f64::INFINITY).winding(), None);
    assert_eq!(
        SignedArea::new(f64::INFINITY, f64::INFINITY).winding(),
        None
    );
}

/// Past the range where products fit, the answer may be a refusal but never
/// the wrong way round, and nothing panics (spec 5.3, dynamic range).
#[test]
fn overflow_and_underflow_never_give_the_wrong_sign() {
    for k in [-540, -520, 520, 540] {
        let s = 2.0_f64.powi(k);
        let square = points(&[(0., 0.), (s, 0.), (s, s), (0., s)]);
        let forward = SignedArea::polygon(&square).winding();
        assert!(matches!(forward, None | CCW), "k = {k}: {forward:?}");
        let mut back = square.clone();
        back.reverse();
        let backward = SignedArea::polygon(&back).winding();
        assert!(matches!(backward, None | CW), "k = {k}: {backward:?}");
    }
}

/// The bound of a `plus` result is whatever the formula gives, so read it back
/// and test the threshold against that very number: a value exactly equal to
/// it is refused, one ulp over certifies, in both directions.
#[test]
fn a_value_equal_to_a_computed_bound_is_refused() {
    let sum = SignedArea::new(1.0, 0.25).plus(SignedArea::new(0.0, 0.125));
    let b = sum.bound();
    assert!(b > 0.0 && b.is_finite());
    assert_eq!(SignedArea::new(b, b).winding(), None);
    assert_eq!(SignedArea::new(next_up(b), b).winding(), CCW);
    assert_eq!(SignedArea::new(-b, b).winding(), None);
    assert_eq!(SignedArea::new(-next_up(b), b).winding(), CW);
}

/// Overflow in `plus` refuses: two finite areas whose sum is not finite give
/// an infinite value and an infinite bound, and `inf > inf` is false.
#[test]
fn a_sum_that_overflows_is_refused_whichever_way_it_goes() {
    let big = SignedArea::new(1.5e308, 0.0);
    assert_eq!(big.plus(big).winding(), None);
    assert_eq!(big.reversed().plus(big.reversed()).winding(), None);
    let with_inf_bound = SignedArea::new(1.0, f64::INFINITY);
    assert_eq!(
        with_inf_bound.plus(SignedArea::new(1e10, 0.0)).winding(),
        None
    );
}

/// A corner that is not finite gives a refusal, never a sign and never a
/// panic (spec 3, overflow).
#[test]
fn a_non_finite_corner_is_refused() {
    for bad in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let square = [p(0., 0.), p(1., 0.), p(1., 1.), p(0., 1.)];
        for at in 0..4 {
            let mut corners = square.to_vec();
            corners[at] = p(bad, corners[at].v);
            assert_eq!(
                SignedArea::polygon(&corners).winding(),
                None,
                "{bad} at {at}"
            );
            corners[at] = p(corners[at].u, bad);
            assert_eq!(
                SignedArea::polygon(&corners).winding(),
                None,
                "{bad} at {at}"
            );
        }
    }
}

/// Well inside the range ends (2^450 and 2^-450 for a square, area 2^900 and
/// 2^-900) the answer is certified, in both orders.
#[test]
fn well_inside_the_range_the_winding_is_certified() {
    for k in [-450, 450] {
        let s = pow2(k);
        let square = points(&[(0., 0.), (s, 0.), (s, s), (0., s)]);
        assert_eq!(SignedArea::polygon(&square).winding(), CCW, "k = {k}");
        let mut back = square.clone();
        back.reverse();
        assert_eq!(SignedArea::polygon(&back).winding(), CW, "k = {k}");
    }
}

/// At and past the ends (2^+-500, 2^+-520, 2^+-540, where products overflow or
/// underflow) an L shape, its reverse and its mirror are each the right way
/// round or refused: never wrong, never a panic.
#[test]
fn the_range_ends_never_give_the_wrong_sign_on_an_l_shape() {
    let l = [(0., 0.), (4., 0.), (4., 1.), (1., 1.), (1., 4.), (0., 4.)];
    for k in [-540, -520, -500, 500, 520, 540] {
        let s = 2.0_f64.powi(k);
        let ccw: Vec<_> = l.iter().map(|&(u, v)| p(u * s, v * s)).collect();
        let mirrored: Vec<_> = ccw.iter().map(|c| p(c.v, c.u)).collect();
        let mut back = ccw.clone();
        back.reverse();
        let right = |w: Option<Winding>, want| matches!(w, None) || w == want;
        assert!(right(SignedArea::polygon(&ccw).winding(), CCW), "k = {k}");
        assert!(right(SignedArea::polygon(&back).winding(), CW), "k = {k}");
        assert!(
            right(SignedArea::polygon(&mirrored).winding(), CW),
            "k = {k}"
        );
    }
}

/// A triangle whose area is below the smallest subnormal's order: whatever the
/// value rounds to, the sign is never the wrong one.
#[test]
fn a_vanishing_triangle_is_never_certified_the_wrong_way() {
    for k in -545..=-515 {
        let s = 2.0_f64.powi(k);
        let ccw = points(&[(0., 0.), (s, 0.), (0., s)]);
        let mut cw = ccw.clone();
        cw.reverse();
        assert!(
            matches!(SignedArea::polygon(&ccw).winding(), None | CCW),
            "k = {k}"
        );
        assert!(
            matches!(SignedArea::polygon(&cw).winding(), None | CW),
            "k = {k}"
        );
    }
}

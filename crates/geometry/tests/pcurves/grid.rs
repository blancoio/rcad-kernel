//! The angle grid: `ANGLE_GRID = 2^-47` and `on_angle_grid(a) =
//! (a / ANGLE_GRID).round() * ANGLE_GRID`, the rule that makes a closed
//! circle's p-curve span exactly one turn. The last two tests moved here from
//! `step/src/import/pcurves.rs` when STEP import started to call
//! `closed_form_pcurve` (see docs/test-changes.md).
//!
//! The rounding is half away from zero (`f64::round`). `<` and `<=` are stated
//! where a threshold appears. Expected values are derived in exact rational
//! arithmetic or with integers
//! below, never from `on_angle_grid` itself.

use geometry::{ANGLE_GRID, on_angle_grid};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Half a step, exact: a power of two.
const HALF: f64 = 0.5 * ANGLE_GRID;

/// `TAU` as a whole number of steps, exactly (see the test that shows it).
fn turn_steps() -> u64 {
    (TAU / ANGLE_GRID) as u64
}

// The step is 2^-47, definitionally: both sides are exact powers of two.
#[test]
fn the_step_is_two_to_the_minus_47() {
    assert_eq!(ANGLE_GRID, 1.0 / (1u64 << 47) as f64);
}

// TAU / ANGLE_GRID is an integer (884279719003555, from exact rationals: the
// quotient of two floats whose exponents differ by a fixed amount), so a
// turn is a whole number of steps, and an odd number: the f64 nearest pi is
// then exactly half a step off the grid (see `pi_is_a_tie`).
#[test]
fn a_turn_is_an_odd_whole_number_of_steps() {
    let steps = TAU / ANGLE_GRID;
    assert_eq!(steps, steps.round());
    assert_eq!(steps, 884_279_719_003_555.0);
    assert_eq!(turn_steps() % 2, 1);
    assert_eq!(turn_steps() as f64 * ANGLE_GRID, TAU);
}

#[test]
fn a_turn_is_its_own_image_either_way() {
    assert_eq!(on_angle_grid(TAU), TAU);
    assert_eq!(on_angle_grid(-TAU), -TAU);
}

// Half a step, to the float. `<` below it and `>=` at or over it: exactly half
// is on the upper side, so it rounds away from zero, and -half to -G.
//   0.5G           -> G
//   -0.5G          -> -G
//   (0.5G) one under -> 0
//   (0.5G) one over  -> G
#[test]
fn half_a_step_rounds_away_from_zero_and_a_float_either_side_goes_its_own_way() {
    assert_eq!(on_angle_grid(HALF), ANGLE_GRID);
    assert_eq!(on_angle_grid(-HALF), -ANGLE_GRID);
    assert_eq!(on_angle_grid(HALF.next_down()), 0.0);
    assert_eq!(on_angle_grid(HALF.next_up()), ANGLE_GRID);
    assert_eq!(on_angle_grid((-HALF).next_up()), 0.0);
    assert_eq!(on_angle_grid((-HALF).next_down()), -ANGLE_GRID);
}

// Not "ties to even": 1.5G goes to 2G and 2.5G to 3G (half-even would give 2G
// for both). All exact in f64.
#[test]
fn ties_go_away_from_zero_not_to_even() {
    for (k, up) in [(1.0, 2.0), (2.0, 3.0), (3.0, 4.0), (4.0, 5.0)] {
        let tie = (k + 0.5) * ANGLE_GRID;
        assert_eq!(on_angle_grid(tie), up * ANGLE_GRID, "k = {k}");
        assert_eq!(on_angle_grid(-tie), -up * ANGLE_GRID, "k = {k}");
        assert_eq!(on_angle_grid(tie.next_down()), k * ANGLE_GRID, "k = {k}");
        assert_eq!(on_angle_grid(tie.next_up()), up * ANGLE_GRID, "k = {k}");
    }
}

// The same three points, far from zero, where one float is much smaller than
// a step: 2 + G/2 is representable (G/2 is eight floats at 2), and its
// neighbours are the floats either side.
#[test]
fn a_tie_far_from_zero_is_decided_the_same_way() {
    let tie = 2.0 + HALF;
    assert_eq!(on_angle_grid(tie), 2.0 + ANGLE_GRID);
    assert_eq!(on_angle_grid(tie.next_down()), 2.0);
    assert_eq!(on_angle_grid(tie.next_up()), 2.0 + ANGLE_GRID);
    assert_eq!(on_angle_grid(-tie), -(2.0 + ANGLE_GRID));
    assert_eq!(on_angle_grid((-tie).next_up()), -2.0);
}

// The f64 nearest pi is TAU / 2: exactly (884279719003555 / 2) steps, a tie.
// It rounds away from zero to the step above: pi + G/2 = 3.1415926535897967
// (exact rationals); one float under goes down to
// 3.1415926535897896. An edge whose x axis lies along -x has this angle.
#[test]
fn pi_is_a_tie_and_rounds_away_from_zero() {
    assert_eq!(PI, TAU / 2.0);
    assert_eq!(on_angle_grid(PI), PI + HALF);
    assert_eq!(on_angle_grid(PI), 3.1415926535897967);
    assert_eq!(on_angle_grid(-PI), -3.1415926535897967);
    assert_eq!(on_angle_grid(PI.next_down()), PI - HALF);
    assert_eq!(on_angle_grid(PI.next_down()), 3.1415926535897896);
    assert_eq!(on_angle_grid(PI.next_up()), PI + HALF);
}

// pi/2 is three quarters of a step off the grid, not a tie: 1.5707963267948983.
#[test]
fn a_quarter_turn_goes_to_the_nearest_step() {
    assert_eq!(on_angle_grid(FRAC_PI_2), 1.5707963267948983);
    assert_eq!(on_angle_grid(-FRAC_PI_2), -1.5707963267948983);
}

#[test]
fn grid_values_and_zero_are_their_own_image_and_others_move_half_a_step_at_most() {
    for k in [-5i64, -1, 1, 3, 1 << 40] {
        let x = k as f64 * ANGLE_GRID;
        assert_eq!(on_angle_grid(x), x, "k = {k}");
        assert_eq!(on_angle_grid(on_angle_grid(x)), x, "k = {k}");
    }
    for x in [0.1, -0.7, 1.0, 2.9, -3.1, 6.0] {
        let y = on_angle_grid(x);
        assert!((y - x).abs() <= HALF, "{x}");
        assert_eq!(on_angle_grid(y), y, "{x}");
        assert_eq!(on_angle_grid(-x), -y, "{x}");
    }
}

// NaN in, NaN out; the infinities and the zeros keep what they are, sign
// included (`round` and the products keep it).
#[test]
fn what_is_not_a_finite_number_or_is_zero_keeps_its_value_and_sign() {
    assert!(on_angle_grid(f64::NAN).is_nan());
    assert_eq!(on_angle_grid(f64::INFINITY), f64::INFINITY);
    assert_eq!(on_angle_grid(f64::NEG_INFINITY), f64::NEG_INFINITY);
    assert_eq!(on_angle_grid(0.0), 0.0);
    assert!(on_angle_grid(0.0).is_sign_positive());
    assert_eq!(on_angle_grid(-0.0), 0.0);
    assert!(on_angle_grid(-0.0).is_sign_negative());
    // A float under half a step rounds to zero of its own sign.
    assert!(on_angle_grid(HALF.next_down()).is_sign_positive());
    assert!(on_angle_grid((-HALF).next_up()).is_sign_negative());
}

// --- Sums of grid values are exact while |o| + |a| + TAU < 64 -----------------
//
// Grid values and TAU (an odd number of steps) are multiples of 2^-47, and a
// sum of such multiples with magnitude under 64 has f64 spacing 2^-47 at most,
// so it is exact. The bound step's old comment gave, "under 32", was wrong:
// the bound is on the sum, and 64 is where the spacing doubles. 31.9 is
// only a convenient size, and `a = o = 31.5` is not exact.

#[test]
fn sums_of_grid_values_are_exact_near_32() {
    for a in [31.9, -31.9] {
        // 31.9 and -31.9 are already grid values (the oracle checks it).
        assert_eq!(on_angle_grid(a), a);
        let (t0, t1) = (a, a + TAU);
        assert_eq!(t1 - t0, TAU, "a = {a}");
        for o in [-25.5, -3.1, 0.7, 25.5] {
            let o = on_angle_grid(o);
            // |o| + |a| + TAU = 25.5 + 31.9 + 6.28 = 63.7 < 64 at the most.
            assert!(o.abs() + a.abs() + TAU < 64.0);
            assert_eq!((o + t1) - (o + t0), TAU, "a = {a}, o = {o}");
            assert_eq!((o - t0) - (o - t1), TAU, "a = {a}, o = {o}");
        }
    }
}

// One sum, built with integers (exact): the step count k + TAU's steps, with
// k + 884279719003555 = 2^53 - 1 giving a sum of 64 - G, under 64, which is
// exact; two steps further the sum is 64 + G, which is odd in units of G and
// needs a spacing of 2G: it rounds to 64 and the turn comes out a step short.
#[test]
fn one_sum_is_exact_just_under_64_and_not_just_over() {
    let k_under = (1u64 << 53) - 1 - turn_steps();
    let a = k_under as f64 * ANGLE_GRID;
    assert_eq!(on_angle_grid(a), a);
    assert!(a + TAU < 64.0);
    assert_eq!((a + TAU) - a, TAU);

    let b = (k_under + 2) as f64 * ANGLE_GRID;
    assert_eq!(on_angle_grid(b), b);
    assert!(b + TAU >= 64.0);
    assert_ne!((b + TAU) - b, TAU);
    // Short by exactly one step.
    assert_eq!((b + TAU) - b, TAU - ANGLE_GRID);
}

// The three-term form, at the bound the docs state. With a = 31.9 (31.9 / G
// is the integer `a_steps`) the identity needs |o| + |a| + TAU < 64.
// o_under makes the larger sum 64 - G (exact); o_over makes it 64 + G, which
// rounds to 64 and the first identity comes out a step short.
#[test]
fn the_three_term_sum_is_exact_just_under_64_and_not_just_over() {
    let a_steps = (31.9 / ANGLE_GRID) as u64;
    assert_eq!(a_steps as f64 * ANGLE_GRID, 31.9);
    let (t0, t1) = (31.9, 31.9 + TAU);

    let o_under = ((1u64 << 53) - 1 - a_steps - turn_steps()) as f64 * ANGLE_GRID;
    assert!(o_under + 31.9 + TAU < 64.0);
    assert_eq!((o_under + t1) - (o_under + t0), TAU);
    assert_eq!((o_under - t0) - (o_under - t1), TAU);

    let o_over = ((1u64 << 53) + 1 - a_steps - turn_steps()) as f64 * ANGLE_GRID;
    assert!(o_over + 31.9 + TAU >= 64.0);
    assert_ne!((o_over + t1) - (o_over + t0), TAU);
}

// The old claim, shown false: two values near 31.5 are each under 32
// and their sum with a turn is over 64, where the turn is not exact.
// (t + (t + TAU)) rounds: 31.5 + 37.78 = 69.28, spacing 2^-46, and TAU is an
// odd number of steps.
#[test]
fn two_values_under_32_are_not_enough() {
    let t = on_angle_grid(31.5);
    assert_eq!(t, 31.5);
    assert_ne!((t + (t + TAU)) - (t + t), TAU);
}

// Past 64 a single turn is lost for half the values. 58 is a grid value
// (58 + TAU = 64.28 is over 64): (58 + TAU) - 58 = 6.283185307179593 here,
// above TAU.
#[test]
fn past_64_a_turn_is_no_longer_exact() {
    let far = on_angle_grid(58.0);
    assert_eq!(far, 58.0);
    assert_eq!((far + TAU) - far, 6.283185307179593);
    assert_ne!((far + TAU) - far, TAU);
    // 57.7 + TAU is 63.98 < 64: exact.
    let near = on_angle_grid(57.7);
    assert_eq!((near + TAU) - near, TAU);
}

// ---- Moved from `step/src/import/pcurves.rs` -------------------------------------
//
// The two tests below were `a_turn_is_a_whole_number_of_grid_steps` and
// `grid_values_add_exactly` there. Their assertions are unchanged; only the
// names of the grid and its rounding are the public ones.

// `fit_turn` relies on a turn being a whole number of grid steps, which
// is a fact about the `f64` nearest 2π.
#[test]
fn a_turn_is_a_whole_number_of_grid_steps() {
    let steps = TAU / ANGLE_GRID;
    assert_eq!(steps, steps.round());
    assert_eq!(on_angle_grid(TAU), TAU);
}

// Sums of grid values are exact while |o| + |a| + TAU < 64 (see above), so
// a circle's p-curve spans exactly one turn.
#[test]
fn grid_values_add_exactly() {
    for a in [-3.0, -0.3, 0.0, 1e-9, 2.5, 3.1] {
        let t0 = on_angle_grid(a);
        let t1 = t0 + TAU;
        assert_eq!(t1 - t0, TAU);
        for o in [-3.1, -1.0, 0.7, 3.0] {
            let o = on_angle_grid(o);
            assert_eq!((o + t1) - (o + t0), TAU);
            assert_eq!((o - t0) - (o - t1), TAU);
        }
    }
}

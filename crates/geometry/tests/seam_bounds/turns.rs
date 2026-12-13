//! The whole turns that p-curves, holes and lone points are moved by.
//!
//! - The first p-curve of a loop is moved into `(-PI, PI]` from its own
//!   start, by `n = -ceil((s - PI) / TAU)` turns: exactly `PI` stays,
//!   exactly `-PI` goes up to `PI`.
//! - Each later one is moved by `round((target - s) / TAU)` turns, `round`
//!   being `f64::round`, half away from zero.
//! - A hole is moved by `ceil((L - l) / TAU)` turns, so that its lowest `u`
//!   is in `[L, L + TAU)` (`<=` at the bottom, `<` at the top).
//! - A lone point is moved by `ceil((L - p) / TAU)` turns, likewise.
//!
//! All the values are multiples of `ANGLE_GRID` below 64 (or `PI` itself,
//! moved by a turn), so the sums are exact.

use crate::fixtures::*;
use geometry::LoopPcurve;

const E: f64 = 1.0 / 1_099_511_627_776.0; // 2^-40
/// The lowest `u` of the outer loop in the hole and point tests.
const L: f64 = -3.5;

/// A tolerance so small that no gap or span in these tests is within it.
fn tiny() -> numeric::Tolerance {
    tol(pow2(-60))
}

fn lowest(p: &[LoopPcurve]) -> f64 {
    p.iter()
        .flat_map(|h| ends(h).map(|e| e.0))
        .fold(f64::INFINITY, f64::min)
}

// ---- The first p-curve ------------------------------------------------------

fn first_start(kind: Kind, origin: f64) -> f64 {
    let s = surface(kind, tiny());
    let (_, placed) = place_one(&*s, vec![arc(origin, 0.0, 1.0)], tiny());
    origin_u(&placed[0])
}

// `s = PI`: `s - PI = 0`, `ceil(0) = 0`, the start stays (`(-PI, PI]` is
// closed at the top).
#[test]
fn a_start_of_exactly_pi_stays() {
    for kind in KINDS {
        assert_eq!(first_start(kind, PI), PI, "{kind:?}");
    }
}

// `s = -PI`: `s - PI = -TAU` exactly, `ceil(-1) = -1`, `n = 1`, and
// `-PI + TAU = PI` exactly (the interval is open at the bottom).
#[test]
fn a_start_of_exactly_minus_pi_goes_up_to_pi() {
    for kind in KINDS {
        assert_eq!(first_start(kind, -PI), PI, "{kind:?}");
    }
}

// One step over `PI`: `(s - PI) / TAU = 7e-17`, `ceil` is 1, `n = -1`. The
// start is `PI.next_up() - TAU`, about `-PI`.
#[test]
fn a_start_one_step_over_pi_goes_down_to_about_minus_pi() {
    for kind in KINDS {
        let moved = first_start(kind, PI.next_up());
        assert_eq!(moved, PI.next_up() - TAU, "{kind:?}");
        assert!((moved + PI).abs() < 1e-15, "{kind:?}: {moved}");
        assert!(moved > -PI, "inside the interval");
    }
}

// One step under `PI` stays (`<= PI`).
#[test]
fn a_start_one_step_under_pi_stays() {
    for kind in KINDS {
        assert_eq!(
            first_start(kind, PI.next_down()),
            PI.next_down(),
            "{kind:?}"
        );
    }
}

// One step above `-PI` is inside `(-PI, PI]`: it stays. (In the formula
// `-ceil((s - PI) / TAU)`, `s - PI` rounds to `-TAU` here, so `ceil` gives
// -1 and an implementation that follows it blindly moves the start up past
// `PI`. The documented interval is what is tested.)
#[test]
fn a_start_one_step_above_minus_pi_stays() {
    for kind in KINDS {
        let s = (-PI).next_up();
        assert_eq!(first_start(kind, s), s, "{kind:?}");
    }
}

// One step below `-PI` is outside: it goes up one turn, to `PI.next_down()`
// (`-PI.next_up() + TAU`, exact).
#[test]
fn a_start_one_step_below_minus_pi_goes_up_a_turn() {
    for kind in KINDS {
        let s = -PI.next_up();
        assert_eq!(first_start(kind, s), PI.next_down(), "{kind:?}");
    }
}

// Several turns off: moved into the interval whole turns at a time.
#[test]
fn a_start_several_turns_off_is_moved_into_the_interval() {
    for kind in KINDS {
        for turns in [-3.0, -1.0, 1.0, 2.0] {
            let moved = first_start(kind, 1.0 + turns * TAU);
            assert!((moved - 1.0).abs() < 1e-14, "{kind:?} {turns}: {moved}");
        }
    }
}

// The start is where the halfedge begins as it is run. A p-curve run against
// its parameter that ends (in parameter) at 5 > PI starts at 5 and is moved
// down a turn, though its parameter start 1 is in the interval.
#[test]
fn the_first_start_is_the_start_as_the_halfedge_is_run() {
    for kind in KINDS {
        let s = surface(kind, tiny());
        let (_, placed) = place_one(&*s, vec![against(arc(1.0, 0.0, 4.0))], tiny());
        assert_eq!(origin_u(&placed[0]), 1.0 - TAU, "{kind:?}");
        // And one that runs from -2.5 to -4: the start -2.5 is inside, so it
        // does not move, though its parameter start -4 is outside.
        let (u, placed) = place_one(&*s, vec![against(arc(-4.0, 0.0, 1.5))], tiny());
        assert_eq!(origin_u(&placed[0]), -4.0, "{kind:?}");
        assert_eq!(u.0, (-4.0, -2.5), "{kind:?}");
    }
}

// ---- Round half away from zero ------------------------------------------

/// `A` ends at 0; `B` starts at `s`. Returns `B`'s start after placement.
fn second_start(kind: Kind, s: f64) -> f64 {
    let surf = surface(kind, tiny());
    let (_, placed) = place_one(&*surf, vec![arc(-1.0, 0.0, 1.0), arc(s, 0.0, 1.0)], tiny());
    assert_eq!(origin_u(&placed[0]), -1.0, "A is not moved");
    origin_u(&placed[1])
}

// `s = -PI`: `(0 - s) / TAU = 0.5` exactly; half away from zero is `+1`, so
// `B` starts at `-PI + TAU = PI`. (Half to even or half up would be 0.)
#[test]
fn half_a_turn_below_rounds_up_a_turn() {
    for kind in KINDS {
        assert_eq!(second_start(kind, -PI), PI, "{kind:?}");
    }
}

// `s = PI`: `(0 - s) / TAU = -0.5` exactly; away from zero is `-1`, so `B`
// starts at `PI - TAU = -PI`. (Half up would be 0.)
#[test]
fn half_a_turn_above_rounds_down_a_turn() {
    for kind in KINDS {
        assert_eq!(second_start(kind, PI), -PI, "{kind:?}");
    }
}

// One step either side of the half: `PI.next_down() / TAU` is just under
// 0.5 (round is 0) and `PI.next_up() / TAU` just over (round is 1).
#[test]
fn a_step_either_side_of_half_a_turn() {
    for kind in KINDS {
        assert_eq!(
            second_start(kind, PI.next_down()),
            PI.next_down(),
            "{kind:?}: -0.4999.. is 0"
        );
        assert_eq!(
            second_start(kind, PI.next_up()),
            PI.next_up() - TAU,
            "{kind:?}: -0.5000..1 is -1"
        );
        assert_eq!(
            second_start(kind, (-PI).next_up()),
            (-PI).next_up(),
            "{kind:?}: 0.4999.. is 0"
        );
        assert_eq!(
            second_start(kind, (-PI).next_down()),
            (-PI).next_down() + TAU,
            "{kind:?}: 0.5000..1 is 1"
        );
    }
}

// ---- Holes -------------------------------------------------------------------

/// The outer loop: from 0 down to `L`, at `v = 0`.
fn outer() -> Vec<LoopPcurve> {
    vec![pc((0.0, 0.0), (-1.0, 0.0), -L)]
}

/// A hole of one p-curve running down from `s0` to `l`, at `v = 0.5`.
fn hole(s0: f64, l: f64) -> Vec<LoopPcurve> {
    let h = pc((s0, 0.5), (-1.0, 0.0), s0 - l);
    assert_eq!(end_u(&h), l, "the hole's lowest is exact");
    vec![h]
}

// (start of the hole, its lowest `l`, whole turns it is moved by, why)
fn hole_cases() -> Vec<(f64, f64, f64, &'static str)> {
    vec![
        (0.0, L, 0.0, "l == L stays (<= at the bottom)"),
        (0.0, L - TAU, 1.0, "l == L - TAU moves up one turn, to L"),
        (0.0, L - E, 1.0, "l just under L moves up, to L + TAU - E"),
        (0.0, L - TAU - E, 2.0, "l just under L - TAU moves up two"),
        (
            0.0,
            L - TAU + E,
            1.0,
            "l just over L - TAU moves up one, to L + E",
        ),
        (
            3.0,
            L + TAU - E,
            0.0,
            "l just under L + TAU stays (< at the top)",
        ),
        (3.0, L + TAU, -1.0, "l == L + TAU moves down one, to L"),
        (0.0, L + E, 0.0, "l just over L stays"),
    ]
}

#[test]
fn a_hole_is_moved_so_that_its_lowest_is_in_l_to_l_plus_a_turn() {
    for kind in KINDS {
        let s = surface(kind, tiny());
        for (s0, l, k, why) in hole_cases() {
            let mut loops = vec![outer(), hole(s0, l)];
            let before = loops.clone();
            place(&*s, &mut loops, &mut vec![], tiny()).unwrap();
            assert_eq!(loops[0], before[0], "{kind:?}: the outer loop is not moved");
            assert_eq!(origin_u(&loops[1][0]), s0 + k * TAU, "{kind:?}: {why}");
            assert_eq!(lowest(&loops[1]), l + k * TAU, "{kind:?}: {why}");
            let low = lowest(&loops[1]);
            assert!((L..L + TAU).contains(&low), "{kind:?}: {why}: {low}");
            // Only `origin.u` moves.
            assert_eq!(loops[1][0].pcurve.origin().v, 0.5);
            assert_eq!(
                loops[1][0].pcurve.velocity(),
                before[1][0].pcurve.velocity()
            );
        }
    }
}

// An empty loop first does not count as the outer one: the first non-empty
// loop sets `L`.
#[test]
fn an_empty_loop_is_skipped_when_finding_l() {
    for kind in KINDS {
        let s = surface(kind, tiny());
        let mut loops = vec![vec![], outer(), vec![], hole(0.0, L - TAU)];
        place(&*s, &mut loops, &mut vec![], tiny()).unwrap();
        assert_eq!(origin_u(&loops[3][0]), TAU, "{kind:?}");
        assert!(loops[0].is_empty() && loops[2].is_empty());
    }
}

// `L` is the lowest of all the earlier loops after placement, not just the
// first: a second hole is placed against the lowest of the outer loop and the
// first hole (which has been moved).
#[test]
fn l_is_the_lowest_of_every_earlier_loop() {
    for kind in KINDS {
        let s = surface(kind, tiny());
        // The first hole goes down to `L - 1` (but its start, 0, is above
        // `L`, and its lowest below it): it moves up a turn, to
        // `L - 1 + TAU`. The outer loop still holds the lowest, `L`.
        let mut loops = vec![outer(), hole(0.0, L - 1.0), hole(0.0, L - TAU)];
        place(&*s, &mut loops, &mut vec![], tiny()).unwrap();
        assert_eq!(origin_u(&loops[1][0]), TAU, "{kind:?}");
        assert_eq!(origin_u(&loops[2][0]), TAU, "{kind:?}");
    }
}

// ---- Points ------------------------------------------------------------------

#[test]
fn a_lone_point_is_moved_so_that_it_is_in_l_to_l_plus_a_turn() {
    // (u, whole turns, high end of `u` after)
    let cases = [
        (L, 0.0, "p == L stays (<= at the bottom)"),
        (L - TAU, 1.0, "p == L - TAU moves up one turn, to L"),
        (L - E, 1.0, "p just under L moves up"),
        (L + E, 0.0, "p just over L stays"),
        (
            L + TAU - E,
            0.0,
            "p just under L + TAU stays (< at the top)",
        ),
        (L + TAU, -1.0, "p == L + TAU moves down one turn, to L"),
        (L + TAU + E, -1.0, "p just over L + TAU moves down"),
    ];
    for kind in KINDS {
        let s = surface(kind, tiny());
        for (p, k, why) in cases {
            let mut loops = vec![outer()];
            let mut points = vec![pt(p, 0.25)];
            let (u, v) = place(&*s, &mut loops, &mut points, tiny()).unwrap();
            let moved = p + k * TAU;
            assert_eq!(points, vec![pt(moved, 0.25)], "{kind:?}: {why}");
            assert!((L..L + TAU).contains(&moved), "{kind:?}: {why}");
            // The range holds the point and the loop; the point may raise the
            // top.
            assert_eq!(u, (L, moved.max(0.0)), "{kind:?}: {why}");
            assert_eq!(v, (0.0, 0.25), "{kind:?}: {why}");
        }
    }
}

// `L` is the lowest over all loops, holes included, and a point is placed
// after the holes.
#[test]
fn a_point_is_placed_against_the_lowest_of_all_loops() {
    for kind in KINDS {
        let s = surface(kind, tiny());
        // The hole's lowest ends at `L` after it is moved up a turn; the point
        // at `L - TAU` goes up exactly one turn too.
        let mut loops = vec![outer(), hole(0.0, L - TAU)];
        let mut points = vec![pt(L - TAU, 0.25), pt(L, 0.25)];
        place(&*s, &mut loops, &mut points, tiny()).unwrap();
        assert_eq!(points, vec![pt(L, 0.25), pt(L, 0.25)], "{kind:?}");
    }
}

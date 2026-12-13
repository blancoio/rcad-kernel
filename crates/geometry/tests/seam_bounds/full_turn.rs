//! A face of one turn: the plan's boundary cases, just under and just over,
//! on the cylinder and on the cone.
//!
//! Radius 1, so `slack = linear / 1.0 = linear` exactly. The excess is what
//! the function computes, `high - (low + TAU)`; the tolerance's linear part
//! is then set to that very number (the trick of
//! `step/tests/import_seam.rs`, `a_span_of_exactly_a_turn_plus_the_tolerance_is_refused`),
//! so the threshold is hit to the last bit.
//!
//! The excesses are powers of two (`2^-30`, `2^-40` and `2^-47`, which is
//! `ANGLE_GRID`), and `low = 0.5`. `TAU` is a multiple of `2^-47` and
//! `0.5 + TAU + 2^-30` is below 8, so every sum here is exact:
//! `high = 0.5 + TAU + e` and `end = 0.5 + TAU` are both `f64`s, and
//! `high - end = e` exactly. `start = floor(0.5 / ANGLE_GRID) * ANGLE_GRID`
//! is `0.5` (`0.5 / 2^-47 = 2^46`).
//!
//! The cone's widest rim is at `v = 0` with radius 1, and every p-curve
//! stays at `v <= 0`, so `rmax = 1 + 0 * tan(half_angle) = 1.0` exactly and
//! the cone's slack is `linear` too.

use crate::fixtures::*;
use geometry::{ANGLE_GRID, GeometryError, LoopPcurve, on_angle_grid};

const LOW: f64 = 0.5;
/// Where the two arcs meet.
const MID: f64 = 3.5;
const EXCESSES: [f64; 3] = [1.0 / 1_073_741_824.0, 1.0 / 1_099_511_627_776.0, ANGLE_GRID];

/// A single p-curve from `LOW` of this width, at `v = 0`.
fn one_arc(width: f64) -> Vec<LoopPcurve> {
    vec![arc(LOW, 0.0, width)]
}

/// Two arcs end to end, from `low` to `MID` and from `MID` to `low + width`
/// (exact for the widths used: every sum is below 8 and a multiple of 2^-50).
/// A p-curve can be moved back past the turn only if it does not itself span
/// the turn: moving a single arc that is wider than a turn would take its
/// start below `start`.
fn two_arcs(low: f64, width: f64) -> Vec<LoopPcurve> {
    let first = arc(low, 0.0, MID - low);
    let second = arc(MID, 0.0, low + width - MID);
    assert_eq!(end_u(&first), MID);
    assert_eq!(end_u(&second), low + width);
    vec![first, second]
}

/// `high - (low + TAU)`, as the function computes it, for this width.
fn excess_of(width: f64) -> f64 {
    let p = one_arc(width);
    end_u(&p[0]) - (start_u(&p[0]) + TAU)
}

#[test]
fn the_excesses_are_exact_by_construction() {
    // `0.5 + (TAU + e)` is exact, so the excess is `e` to the last bit.
    for e in EXCESSES {
        assert_eq!(excess_of(TAU + e), e);
        assert_eq!(excess_of(TAU - e), -e);
    }
    assert_eq!(excess_of(TAU), 0.0);
}

// ---- Exactly a turn -------------------------------------------------------

// The span is a turn to the last bit (`0 < slack`). `start` is on the grid
// and is `floor(low / ANGLE_GRID) * ANGLE_GRID`, never above `low`. The
// circle's p-curve of a closed circle spans `TAU` from a grid start, as here
// from `0.5`, `-1` and `-2`.
#[test]
fn exactly_a_turn_gives_a_start_on_the_grid() {
    for kind in KINDS {
        for low in [0.5, -1.0, -2.0] {
            let s = surface(kind, tol(1e-5));
            let (((u0, u1), (v0, v1)), placed) =
                place_one(&*s, vec![arc(low, 0.0, TAU)], tol(1e-5));
            assert_eq!((u0, u1), (low, low + TAU), "{kind:?} low {low}");
            assert_eq!((v0, v1), (0.0, 0.0));
            assert_eq!(
                u0 / ANGLE_GRID,
                (u0 / ANGLE_GRID).round(),
                "{kind:?}: on the grid"
            );
            let [a, b] = ends(&placed[0]);
            assert!(u0 <= a.0 && b.0 <= u1, "{kind:?} low {low}");
            assert_eq!(builds_over(kind, u0, u1, tol(1e-5)), Ok(()), "{kind:?}");
        }
    }
}

// A lowest end that is off the grid: `0.1 / 2^-47 = 14073748835532.8`
// (Python Fraction), so `start` is 14073748835532 steps, 5.7e-15 below `0.1`,
// and `end = start + TAU`. The second arc ends at `fl(0.1 + TAU)`, over
// `end` by less than a step, and is moved back by one step (`round(0.8)`); the
// first arc starts at `0.1`, above `start`, and stays. A single arc of a turn
// from `0.1` could not be fitted (moving it back would take its start below
// `start`), so the face is two.
#[test]
fn a_lowest_end_off_the_grid_gives_the_start_below_it() {
    let start = 14_073_748_835_532.0 * ANGLE_GRID;
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        let low = 0.1;
        let first = arc(low, 0.0, 2.9);
        let second = arc(end_u(&first), 0.0, 0.1 + TAU - end_u(&first));
        let ((u, _), placed) = place_one(&*s, vec![first, second], tol(1e-5));
        assert_eq!(u, (start, start + TAU), "{kind:?}");
        assert!(start < low && low - start < ANGLE_GRID);
        for p in &placed {
            let [a, b] = ends(p);
            assert!(u.0 <= a.0 && b.0 <= u.1, "{kind:?}");
        }
        assert_eq!(placed[0], first, "{kind:?}: the first arc is not moved");
        assert_eq!(builds_over(kind, u.0, u.1, tol(1e-5)), Ok(()), "{kind:?}");
    }
}

// ---- Just under the slack: a turn --------------------------------------

// `excess = slack.next_down()`: the tolerance's linear part is
// `e.next_up()`, so `|e| < slack` holds by the last bit (`<`). Over a turn
// the p-curve ends `e` past `end`, and is moved back.
#[test]
fn over_by_just_under_the_slack_is_exactly_one_turn() {
    for kind in KINDS {
        for e in EXCESSES {
            let linear = e.next_up();
            let s = surface(kind, tol(linear));
            let before = two_arcs(LOW, TAU + e);
            let ((u, _), placed) = place_one(&*s, before.clone(), tol(linear));
            assert_eq!(u, (LOW, LOW + TAU), "{kind:?} e {e:e}");
            // Not constant in `u`: moved by `on_angle_grid(end - high)`. `-e`
            // is a multiple of the grid, so that is `-e` exactly, and the end
            // is `end` to the last bit. The first arc is not past anything.
            let end = LOW + TAU;
            assert_eq!(on_angle_grid(end - (LOW + TAU + e)), -e);
            assert_eq!(placed[0], before[0], "{kind:?} e {e:e}");
            assert_eq!(origin_u(&placed[1]), MID - e, "{kind:?} e {e:e}");
            assert_eq!(end_u(&placed[1]), end, "{kind:?} e {e:e}");
            // Velocity and domain never change.
            assert_eq!(placed[1].pcurve.velocity(), before[1].pcurve.velocity());
            assert_eq!(
                geometry::Curve2::domain(&placed[1].pcurve),
                geometry::Curve2::domain(&before[1].pcurve)
            );
            assert_eq!(builds_over(kind, u.0, u.1, tol(linear)), Ok(()));
        }
    }
}

// `excess = -slack.next_down()`, under a turn (`<` on the absolute value).
// Nothing ends past `end`, so nothing moves.
#[test]
fn under_by_just_under_the_slack_is_exactly_one_turn() {
    for kind in KINDS {
        for e in EXCESSES {
            let linear = e.next_up();
            let s = surface(kind, tol(linear));
            let before = one_arc(TAU - e);
            let ((u, _), placed) = place_one(&*s, before.clone(), tol(linear));
            assert_eq!(u, (LOW, LOW + TAU), "{kind:?} e {e:e}");
            assert_eq!(placed, before, "{kind:?} e {e:e}: nothing moved");
            assert_eq!(builds_over(kind, u.0, u.1, tol(linear)), Ok(()));
        }
    }
}

// ---- Exactly the slack: left as it is ---------------------------------------

// `|excess| == slack` is not `< slack`: the span is left as it is. Over a
// turn the range is `(low, high)`, wider than `TAU`, and a surface built over
// it is refused with `ExceedsFullTurn`.
#[test]
fn over_by_exactly_the_slack_is_left_wider_than_a_turn() {
    for kind in KINDS {
        for e in EXCESSES {
            let s = surface(kind, tol(e));
            // Two arcs, so that a fit (which a `<=` would make) could move the
            // second one back and show.
            let before = two_arcs(LOW, TAU + e);
            assert_eq!(excess_of(TAU + e), e);
            let ((u, _), placed) = place_one(&*s, before.clone(), tol(e));
            assert_eq!(u, (LOW, LOW + TAU + e), "{kind:?} e {e:e}");
            assert!(u.1 > u.0 + TAU);
            assert_eq!(placed, before, "{kind:?} e {e:e}: nothing moved");
            assert_eq!(
                builds_over(kind, u.0, u.1, tol(e)),
                Err(GeometryError::ExceedsFullTurn {
                    domain: range(u.0, u.1)
                }),
                "{kind:?} e {e:e}"
            );
        }
    }
}

// `|excess| == slack`, under a turn: `(low, high)`, narrower than `TAU`, and
// a surface takes it.
#[test]
fn under_by_exactly_the_slack_is_left_narrower_than_a_turn() {
    for kind in KINDS {
        for e in EXCESSES {
            let s = surface(kind, tol(e));
            let before = one_arc(TAU - e);
            let ((u, _), placed) = place_one(&*s, before.clone(), tol(e));
            assert_eq!(u, (LOW, LOW + TAU - e), "{kind:?} e {e:e}");
            assert!(u.1 < u.0 + TAU);
            assert_eq!(placed, before);
            assert_eq!(builds_over(kind, u.0, u.1, tol(e)), Ok(()));
        }
    }
}

// ---- Just over the slack: left as it is ------------------------------------

// `|excess| > slack` by the last bit: the linear part is `e.next_down()`.
#[test]
fn over_the_slack_by_one_step_is_left_as_it_is() {
    for kind in KINDS {
        for e in EXCESSES {
            let linear = e.next_down();
            let s = surface(kind, tol(linear));
            for width in [TAU + e, TAU - e] {
                let before = two_arcs(LOW, width);
                let ((u, _), placed) = place_one(&*s, before.clone(), tol(linear));
                assert_eq!(u, (LOW, LOW + width), "{kind:?} e {e:e} width {width}");
                assert_eq!(placed, before);
            }
            assert_eq!(
                builds_over(kind, LOW, LOW + TAU + e, tol(linear)),
                Err(GeometryError::ExceedsFullTurn {
                    domain: range(LOW, LOW + TAU + e)
                })
            );
        }
    }
}

// ---- Fit-back ---------------------------------------------------------------

// A line of constant `u` that ends `e` past `end` is set to `end` exactly (a
// constant-`u` line is not translated by a computed amount); any other
// p-curve is moved by `on_angle_grid(end - high)`. The loop: a ruling up at
// `LOW`, two arcs to `LOW + TAU + e`, a ruling back down there. Heights stay at
// `v <= 0`, so the cone's `rmax` is 1.
#[test]
fn a_ruling_past_the_turn_is_set_to_the_end_exactly() {
    let e = pow2(-40);
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        let end = LOW + TAU;
        let high = LOW + TAU + e;
        let [first, second] = <[LoopPcurve; 2]>::try_from(two_arcs(LOW, TAU + e)).unwrap();
        let loop0 = vec![
            ruling(LOW, -0.5, 0.5),
            first,
            second,
            against(ruling(high, -0.5, 0.5)),
        ];
        let (((u0, u1), (v0, v1)), placed) = place_one(&*s, loop0.clone(), tol(1e-5));
        assert_eq!((u0, u1), (LOW, end), "{kind:?}");
        assert_eq!((v0, v1), (-0.5, 0.0), "{kind:?}");
        // The ruling: `origin.u == end` to the last bit, not `high + (end - high)`.
        assert_eq!(origin_u(&placed[3]), end, "{kind:?}");
        assert_eq!(placed[3].pcurve.velocity(), loop0[3].pcurve.velocity());
        assert_eq!(placed[3].forwards, loop0[3].forwards);
        // The second arc: by `on_angle_grid(end - high)`, which is `-e`.
        assert_eq!(
            origin_u(&placed[2]),
            MID + on_angle_grid(end - high),
            "{kind:?}"
        );
        assert_eq!(end_u(&placed[2]), end, "{kind:?}");
        // The first ruling and arc are past nothing: not moved.
        assert_eq!(placed[0], loop0[0], "{kind:?}");
        assert_eq!(placed[1], loop0[1], "{kind:?}");
    }
}

// The same, with a slope in `v` and a speed other than 1 along `u`: the move
// is of `origin.u` only, and the end lands on `end`. The second p-curve runs
// from `MID` to `LOW + TAU + e` at `velocity.u` of 2, 1 or 0.5; the widths
// are exact.
#[test]
fn a_sloped_and_a_fast_p_curve_is_moved_by_the_grid_amount() {
    let e = pow2(-40);
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        let end = LOW + TAU;
        for velocity in [(2.0, -0.25), (1.0, -0.25), (0.5, 0.0)] {
            let width = (LOW + TAU + e - MID) / velocity.0;
            let first = arc(LOW, 0.0, MID - LOW);
            let second = pc((MID, 0.0), velocity, width);
            assert_eq!(end_u(&second), LOW + TAU + e, "velocity {velocity:?}");
            let ((u, _), placed) = place_one(&*s, vec![first, second], tol(1e-5));
            assert_eq!(u, (LOW, end), "{kind:?} velocity {velocity:?}");
            let p = &placed[1];
            assert_eq!(origin_u(p), MID - e, "{kind:?} velocity {velocity:?}");
            assert_eq!(end_u(p), end, "{kind:?} velocity {velocity:?}");
            assert_eq!(p.pcurve.origin().v, 0.0, "only `u` moves");
            assert_eq!(p.pcurve.velocity(), second.pcurve.velocity());
            assert_eq!(placed[0], first);
        }
    }
}

// `end` is `start + TAU` with `start` on the grid. A first end that is not
// on the grid, `LOW + 2^-48` (half a step above `0.5`): `start` is `0.5`, so
// the p-curve from `LOW + 2^-48` to `end` exactly is inside the turn, and so
// is the same one with no lone point.
#[test]
fn a_p_curve_ending_on_the_end_needs_no_move() {
    let low = LOW + pow2(-48);
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        let before = vec![arc(low, 0.0, TAU - pow2(-48))];
        assert_eq!(end_u(&before[0]), LOW + TAU);
        let ((u, _), placed) = place_one(&*s, before.clone(), tol(1e-5));
        assert_eq!(u, (LOW, LOW + TAU), "{kind:?}");
        assert_eq!(placed, before, "{kind:?}");
    }
}

// A lone point past `end` cannot be fitted: it is in `[low, low + TAU)`, so
// it is not moved a turn, and it is above `end = 0.5 + TAU` (`start` is `0.5`,
// below `low = 0.5 + 2^-48`) by one step of `f64` (`2^-50`). So no fit: `(low,
// high)` with nothing moved. The point is `<=`-outside by one step; the same
// p-curve with no point does fit (`a_p_curve_ending_on_the_end_needs_no_move`).
//
// `ceil((low - p) / TAU)` must be 0: `(low - p) / TAU = -(1 - 4.2e-16)`, which
// is not rounded to -1 (steps below 1 are 1.1e-16), so the point stays.
#[test]
fn a_lone_point_past_the_end_prevents_the_fit() {
    let low = LOW + pow2(-48);
    let p = LOW + TAU + pow2(-50);
    assert!(p > LOW + TAU && p - low < TAU);
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        let mut loops = vec![vec![arc(low, 0.0, TAU - pow2(-48))]];
        let before = loops.clone();
        let mut points = vec![pt(p, 0.25)];
        let (u, v) = place(&*s, &mut loops, &mut points, tol(1e-5)).unwrap();
        assert_eq!(u, (low, p), "{kind:?}");
        assert_eq!(v, (0.0, 0.25), "{kind:?}");
        assert!(u.1 - u.0 < TAU);
        assert_eq!(loops, before, "{kind:?}: nothing moved");
        assert_eq!(
            points,
            vec![pt(p, 0.25)],
            "{kind:?}: the point is not moved"
        );
    }
}

// A lone point exactly on `end` fits (`<=`): the same loop and a point at
// `end`.
#[test]
fn a_lone_point_exactly_on_the_end_fits() {
    let low = LOW + pow2(-48);
    let end = LOW + TAU;
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        let mut loops = vec![vec![arc(low, 0.0, TAU - pow2(-48))]];
        let mut points = vec![pt(end, 0.25)];
        let (u, _) = place(&*s, &mut loops, &mut points, tol(1e-5)).unwrap();
        assert_eq!(u, (LOW, end), "{kind:?}");
        assert_eq!(points, vec![pt(end, 0.25)]);
    }
}

// The move back is all or nothing. The second arc ends `2^-40` past `end` and
// is moved back when alone (the first check below), but with the lone point
// one step past `end`, which does not fit, the move is undone and the range is
// `(low, high)` of the unmoved arcs.
#[test]
fn a_failed_fit_undoes_the_moves_back() {
    let e = pow2(-40);
    let low = LOW + pow2(-48);
    let p = LOW + TAU + pow2(-50);
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        // From `low` to `end + e`.
        let arcs = two_arcs(low, LOW + TAU + e - low);
        // Without the point the second arc is moved back by `e`.
        let (ranges, placed) = place_one(&*s, arcs.clone(), tol(1e-5));
        assert_eq!(ranges.0, (LOW, LOW + TAU), "{kind:?}");
        assert_eq!(origin_u(&placed[1]), MID - e);
        // With it, nothing moves.
        let mut loops = vec![arcs];
        let before = loops.clone();
        let mut points = vec![pt(p, 0.25)];
        let (u, _) = place(&*s, &mut loops, &mut points, tol(1e-5)).unwrap();
        assert_eq!(u, (low, LOW + TAU + e), "{kind:?}");
        assert_eq!(loops, before, "{kind:?}: the move back is undone");
        assert_eq!(points, vec![pt(p, 0.25)]);
    }
}

// A p-curve that ends past `end` by the whole slack or more is not a full
// turn at all; see the exact-slack tests. And one that ends below `end` by
// less than the slack is not moved: the same loop, ending `e` short of the
// turn, with the ruling at the end: nothing is moved up to the end.
#[test]
fn a_p_curve_short_of_the_end_is_not_extended() {
    let e = pow2(-40);
    for kind in KINDS {
        let s = surface(kind, tol(1e-5));
        let before = vec![
            ruling(LOW, -0.5, 0.5),
            arc(LOW, 0.0, TAU - e),
            against(ruling(LOW + TAU - e, -0.5, 0.5)),
        ];
        let ((u, _), placed) = place_one(&*s, before.clone(), tol(1e-5));
        assert_eq!(u, (LOW, LOW + TAU), "{kind:?}");
        assert_eq!(placed, before, "{kind:?}");
    }
}

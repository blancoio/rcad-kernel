//! The gap between one p-curve's end and the next one's start.
//!
//! The first p-curve `A` runs from `u = -1` to `u = 0` (both exact). The
//! second, `B`, starts at `s0 = -r`, so the gap `rest = target - s = 0 - s0`
//! is `r` to the last bit. It is snapped when `|r| < slack` (`<`, strictly):
//! a line of constant `u` gets `origin.u == 0.0` exactly, any other moves by
//! `on_angle_grid(r)`. At `|r| == slack` and over it, nothing moves.
//!
//! The thresholds are `slack.next_down()`, `slack` and `slack.next_up()`, on
//! both sides of zero. The cylinder's slack is `linear / radius`, the cone's
//! `linear / rmax`, `rmax` the largest `radius + v * tan(half_angle)` over
//! every p-curve end and every lone point.

use crate::fixtures::*;
use geometry::{ANGLE_GRID, LoopPcurve, Surface, on_angle_grid};
use numeric::Tolerance;

/// `A`, then `B` starting `r` short of `A`'s end, at height `v` and below.
/// `B` is a ruling downwards if `constant`, else a sloped line.
fn two(v: f64, r: f64, constant: bool) -> Vec<LoopPcurve> {
    let a = arc(-1.0, v, 1.0);
    let s0 = -r;
    let b = if constant {
        pc((s0, v), (0.0, -1.0), 0.25)
    } else {
        pc((s0, v), (1.0, -0.25), 1.0)
    };
    vec![a, b]
}

/// Places `two(v, r, constant)`, with these extra lone points, and checks `B`
/// against the rule: snapped if `|r| < slack`, else untouched.
fn check(
    surface: &dyn Surface,
    tolerance: Tolerance,
    slack: f64,
    v: f64,
    r: f64,
    constant: bool,
    points: Vec<geometry::Point2>,
) {
    let before = two(v, r, constant);
    let mut loops = vec![before.clone()];
    let mut points = points;
    let (u, _) = place(surface, &mut loops, &mut points, tolerance).unwrap();
    let after = &loops[0];
    let what = format!("r {r:e} slack {slack:e} constant {constant} v {v}");
    assert_eq!(after[0], before[0], "A is not moved: {what}");
    assert_eq!(u.0, -1.0, "{what}");
    let s0 = -r;
    let snapped = r.abs() < slack;
    if !snapped {
        assert_eq!(after[1], before[1], "not snapped: {what}");
    } else {
        // Only `origin.u` moves.
        assert_eq!(
            after[1].pcurve.velocity(),
            before[1].pcurve.velocity(),
            "{what}"
        );
        assert_eq!(
            after[1].pcurve.origin().v,
            before[1].pcurve.origin().v,
            "{what}"
        );
        if constant {
            // Set to the target, not `s0 + (0 - s0)`.
            assert_eq!(origin_u(&after[1]), 0.0, "{what}");
        } else {
            assert_eq!(origin_u(&after[1]), s0 + on_angle_grid(r), "{what}");
        }
    }
}

/// The three thresholds, on both sides, for both kinds of line.
fn sweep(surface: &dyn Surface, tolerance: Tolerance, slack: f64, v: f64) {
    for r in [slack.next_down(), slack, slack.next_up()] {
        for signed in [r, -r] {
            for constant in [false, true] {
                check(surface, tolerance, slack, v, signed, constant, vec![]);
            }
        }
    }
}

// ---- The cylinder ---------------------------------------------------------

// Radius 1, linear 2^-20: slack is 2^-20. One step under it (`<`) snaps;
// exactly at it (not `<`) and one step over do not.
#[test]
fn a_gap_just_under_the_slack_is_snapped_and_at_it_is_not() {
    let linear = pow2(-20);
    let t = tol(linear);
    let s = cylinder(1.0, t);
    sweep(&s, t, linear, 0.0);
}

// The snapped values, worked out by hand. `slack.next_down()` is
// `2^-20 - 2^-73`, and the nearest multiple of the grid (`2^-47`) is `2^-20`.
// For `r > 0`, `B` starts at `s0 = -r` and moves by `+2^-20`, so it starts at
// `2^-73`; for `r < 0` it starts at `r' = +g` and moves by `-2^-20`, to
// `-2^-73`. A ruling goes to 0 exactly.
#[test]
fn the_snapped_origin_is_worked_out_by_hand() {
    let linear = pow2(-20);
    let t = tol(linear);
    let s = cylinder(1.0, t);
    let g = linear.next_down();
    assert_eq!(g, pow2(-20) - pow2(-73));
    for (r, expected) in [(g, pow2(-73)), (-g, -pow2(-73))] {
        let (_, placed) = place_one(&s, two(0.0, r, false), t);
        assert_eq!(origin_u(&placed[1]), expected, "r {r:e}");
        assert_eq!(start_u(&placed[1]), expected, "the start moves with it");
        let (_, placed) = place_one(&s, two(0.0, r, true), t);
        assert_eq!(
            origin_u(&placed[1]),
            0.0,
            "r {r:e}: a ruling is set to the target"
        );
    }
}

// The slack is `linear / radius` bit for bit: radius 2 halves it, radius 0.5
// doubles it (both divisions are exact).
#[test]
fn the_slack_is_the_linear_tolerance_over_the_radius() {
    let linear = pow2(-20);
    let t = tol(linear);
    for radius in [2.0, 0.5, 4.0] {
        let s = cylinder(radius, t);
        sweep(&s, t, linear / radius, 0.0);
    }
}

// A gap that is a whole turn plus a snap: `B` starts a turn and `r` away. It
// is moved by whole turns first and then snapped on what is left, and ends
// as it would without the turn. `r` is a multiple of the grid so that `s0 +
// TAU` is exact: one step of the grid under the slack (`<`, snapped), and
// the slack itself (not snapped).
#[test]
fn a_gap_a_turn_off_is_snapped_on_the_rest_after_the_turn() {
    let linear = pow2(-20);
    let t = tol(linear);
    let s = cylinder(1.0, t);
    for r in [linear - ANGLE_GRID, linear] {
        let before = two(0.0, r, false);
        let mut off = before.clone();
        // One turn above: `s0 + TAU` is exact (multiples of 2^-47, below 64).
        let b = &off[1];
        off[1] = pc((origin_u(b) + TAU, 0.0), (1.0, -0.25), 1.0);
        let (_, placed) = place_one(&s, off, t);
        let (_, expected) = place_one(&s, before, t);
        assert_eq!(placed[1], expected[1], "r {r:e}");
    }
}

// ---- The cone -------------------------------------------------------------

/// `rmax` the way the spec has it: `radius + v * tan(half_angle)`.
fn radius_at(c: &geometry::Cone, v: f64) -> f64 {
    c.radius() + v * c.half_angle().tan()
}

// The widest rim at `v = 0` and every end at `v <= 0`: `rmax = 1` and the
// slack is `linear`, as on a cylinder of radius 1.
#[test]
fn a_cone_with_its_widest_rim_at_the_origin_has_the_slack_linear() {
    let linear = pow2(-20);
    let t = tol(linear);
    let c = cone(t);
    assert_eq!(radius_at(&c, 0.0), 1.0);
    sweep(&c, t, linear, 0.0);
}

// The widest rim at `v = 1`: `rmax = 1 + tan(half_angle)`, so the slack is
// `linear / rmax`, and the threshold moves with it.
#[test]
fn the_threshold_follows_the_widest_rim() {
    let linear = pow2(-20);
    let t = tol(linear);
    let c = cone(t);
    let rmax = radius_at(&c, 1.0);
    assert!(rmax > 1.5);
    sweep(&c, t, linear / rmax, 1.0);
}

// A gap of `0.8 * linear`: under the slack of the narrow face (`linear`),
// over that of the wide one (`linear / 1.546 = 0.647 linear`).
#[test]
fn the_same_gap_is_snapped_on_the_narrow_face_and_not_on_the_wide_one() {
    let linear = pow2(-20);
    let t = tol(linear);
    let c = cone(t);
    let r = 0.8 * linear;
    for constant in [false, true] {
        for (v, slack) in [(0.0, linear), (1.0, linear / radius_at(&c, 1.0))] {
            check(&c, t, slack, v, r, constant, vec![]);
        }
        let narrow = {
            let mut loops = vec![two(0.0, r, constant)];
            place(&c, &mut loops, &mut vec![], t).unwrap();
            loops
        };
        let wide = {
            let mut loops = vec![two(1.0, r, constant)];
            place(&c, &mut loops, &mut vec![], t).unwrap();
            loops
        };
        assert_ne!(
            narrow[0][1],
            two(0.0, r, constant)[1],
            "snapped on the narrow face"
        );
        assert_eq!(
            wide[0][1],
            two(1.0, r, constant)[1],
            "not snapped on the wide face"
        );
    }
}

// A lone point counts in `rmax`: the narrow face with a point at `v = 1` has
// the wide face's slack.
#[test]
fn a_lone_point_widens_the_rim() {
    let linear = pow2(-20);
    let t = tol(linear);
    let c = cone(t);
    let slack = linear / radius_at(&c, 1.0);
    for r in [slack.next_down(), slack, slack.next_up()] {
        for constant in [false, true] {
            check(&c, t, slack, 0.0, r, constant, vec![pt(-0.5, 1.0)]);
        }
    }
}

// `rmax` is signed and the largest end, not the radius at the first end: a
// face whose first p-curve is at `v = -0.25` (narrower) and whose second is
// at `v = 0` has `rmax = 1`.
#[test]
fn rmax_is_the_largest_over_all_the_ends() {
    let linear = pow2(-20);
    let t = tol(linear);
    let c = cone(t);
    for r in [linear.next_down(), linear, linear.next_up()] {
        let a = arc(-1.0, -0.25, 1.0);
        let b = pc((-r, 0.0), (1.0, 0.0), 1.0);
        let before = vec![a, b];
        let mut loops = vec![before.clone()];
        place(&c, &mut loops, &mut vec![], t).unwrap();
        let snapped = r < linear;
        assert_eq!(loops[0][1] != before[1], snapped, "r {r:e}");
    }
}

// The widest rim is at the far end of a p-curve, and nowhere else: `A` lies
// at `v = 0` (radius 1), and `B` climbs from `v = 0` to `v = 1` with its
// parameter, so only `B`'s end gives `rmax = 1 + tan(half_angle)`. The slack
// is `linear / rmax`: one step under it snaps, at it and one step over do
// not. With the end left out, `rmax` would be 1 and all three would snap.
#[test]
fn rmax_counts_the_far_end_of_a_p_curve() {
    let linear = pow2(-20);
    let t = tol(linear);
    let c = cone(t);
    let slack = linear / radius_at(&c, 1.0);
    for r in [slack.next_down(), slack, slack.next_up()] {
        for constant in [false, true] {
            let a = arc(-1.0, 0.0, 1.0);
            let s0 = -r;
            let b = if constant {
                pc((s0, 0.0), (0.0, 1.0), 1.0)
            } else {
                pc((s0, 0.0), (0.25, 1.0), 1.0)
            };
            let before = vec![a, b];
            let mut loops = vec![before.clone()];
            let (u, _) = place(&c, &mut loops, &mut vec![], t).unwrap();
            let what = format!("r {r:e} slack {slack:e} constant {constant}");
            assert_eq!(loops[0][0], before[0], "A is not moved: {what}");
            assert_eq!(u.0, -1.0, "{what}");
            if r < slack {
                let expected = if constant { 0.0 } else { s0 + on_angle_grid(r) };
                assert_eq!(origin_u(&loops[0][1]), expected, "snapped: {what}");
            } else {
                assert_eq!(loops[0][1], before[1], "not snapped: {what}");
            }
        }
    }
}

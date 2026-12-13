//! Rows 4 to 6: a line and a circle on a cylinder, and an ellipse on one. On
//! a cylinder `u` is the angle about the axis from the frame's x axis and `v`
//! the height. A ruling keeps its `u`; a circle about the axis keeps its `v`.
//!
//! Hand-worked values are exact. The angle of a circle's start is rounded to the
//! angle grid (`2^-47`), so the values quoted for rows 5 are grid values; a
//! ruling's angle is not rounded.

use crate::fixtures::*;
use geometry::{ClosedFormPcurve, PcurveError, Point2, Vector2, on_angle_grid};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const R: f64 = 2.0;

// Row 4. The point (2, 0, 1) is at angle 0, height 1, and the line climbs at 1.
#[test]
fn a_ruling_keeps_its_angle_and_climbs() {
    let c = cylinder(world(), R);
    let l = line([2.0, 0.0, 1.0], [0.0, 0.0, 1.0], range(0.0, 3.0));
    let found = exact(&l, &c);
    assert_same_path(&l, &found, &c, "ruling");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(0.0, 1.0));
    assert_eq!(found.velocity(), Vector2::new(0.0, 1.0));
}

// Angles of (0, 2), (-2, 0) and (0, -2) are pi/2, pi and -pi/2: the angle is
// in (-pi, pi], as `atan2` gives it (`atan2(2, 0)`
// is pi/2 to the bit and `atan2(0, -2)` is pi). A ruling that runs down has
// velocity -1. A ruling's angle is not on the grid, so these are the plain
// floats.
#[test]
fn the_angle_is_taken_in_minus_pi_to_pi() {
    let c = cylinder(world(), R);
    for (point, u) in [
        ([0.0, 2.0], FRAC_PI_2),
        ([-2.0, 0.0], PI),
        ([0.0, -2.0], -FRAC_PI_2),
    ] {
        let l = line(
            [point[0], point[1], -1.0],
            [0.0, 0.0, -1.0],
            range(0.0, 2.0),
        );
        let found = exact(&l, &c);
        assert_same_path(&l, &found, &c, "ruling");
        let found = line2(found);
        assert_eq!(found.origin(), Point2::new(u, -1.0));
        assert_eq!(found.velocity(), Vector2::new(0.0, -1.0));
    }
}

// Here the angle comes out of `atan2` as -0.0 unless it is corrected: the
// x axis is (-1, 0, 0), so the y axis is (0, -1, 0) and each product in the
// dot product of the offset (-2, 0, -1) with it is -0.0, as is their sum.
// The angle is made +0.0, so that a domain taken from it starts at 0.0.
#[test]
fn a_negative_zero_angle_is_made_zero() {
    let f = frame([0.0; 3], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]);
    let l = line([-2.0, 0.0, -1.0], [0.0, 0.0, 1.0], range(0.0, 1.0));
    let offset = l.origin() - f.origin();
    assert!(offset.dot(f.y_axis()).is_sign_negative());
    let found = line2(exact(&l, &cylinder(f, R)));
    assert_eq!(found.origin().u.to_bits(), 0.0_f64.to_bits());
}

// A cylinder whose axis is the model's x axis: x axis (0, 1, 0), y axis (0, 0, 1). The ruling
// through (3, 2, 0) is at angle 0, height 3; the one through (-1, 0, 2) is at
// angle pi/2 (the `atan2(2, 0)` of the oracle), height -1, and runs down.
#[test]
fn rulings_on_a_cylinder_with_permuted_axes() {
    let c = cylinder(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), R);
    let l = line([3.0, 2.0, 0.0], [1.0, 0.0, 0.0], range(0.0, 2.0));
    let found = exact(&l, &c);
    assert_same_path(&l, &found, &c, "ruling along x");
    assert_eq!(line2(found).origin(), Point2::new(0.0, 3.0));
    assert_eq!(line2(found).velocity(), Vector2::new(0.0, 1.0));
    let l = line([-1.0, 0.0, 2.0], [-1.0, 0.0, 0.0], range(0.0, 2.0));
    let found = exact(&l, &c);
    assert_same_path(&l, &found, &c, "ruling down x");
    assert_eq!(line2(found).origin(), Point2::new(FRAC_PI_2, -1.0));
    assert_eq!(line2(found).velocity(), Vector2::new(0.0, -1.0));
}

// A ruling on a placed cylinder, on its seam side and the other, with the
// frame turned over as well.
#[test]
fn a_ruling_on_a_tilted_cylinder_passes_both_oracles() {
    let f = tilted();
    for g in [f, reversed(&f)] {
        let c = cylinder(g, R);
        for u in [0.3_f64, -2.9, 3.1, 1.5] {
            let ring = g.x_axis() * u.cos() + g.y_axis() * u.sin();
            let o = g.origin() + ring * R + g.z_axis() * 0.5;
            let d = g.z_axis() * -2.0;
            let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(-1.0, 4.0));
            let found = exact(&l, &c);
            assert_same_path(&l, &found, &c, "tilted ruling");
            near(line2(found).origin().u, u, 1e-14, "u");
        }
    }
}

// A ruling's origin is the point at t = 0 whatever the domain, and the
// domain is the curve's.
#[test]
fn a_rulings_domain_is_kept_and_need_not_hold_zero() {
    let c = cylinder(world(), R);
    for (start, end) in [(2.0, 5.0), (-9.0, -7.0), (-1.0, 1.0)] {
        let l = line([2.0, 0.0, 1.0], [0.0, 0.0, 1.0], range(start, end));
        let found = exact(&l, &c);
        assert_same_path(&l, &found, &c, "ruling");
        assert_eq!(line2(found).origin(), Point2::new(0.0, 1.0));
        let mid = 0.5 * (start + end);
        assert_eq!(
            found.as_curve2().evaluate(mid).unwrap(),
            Point2::new(0.0, 1.0 + mid)
        );
    }
}

// Row 5. The circle at height 3 starts at the cylinder's x axis, so u = 0 and
// v = 3; it runs with u.
#[test]
fn a_circle_about_the_axis_keeps_its_height() {
    let c = cylinder(world(), R);
    let ring = circle(
        frame([0.0, 0.0, 3.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        R,
        FULL,
    );
    let found = exact(&ring, &c);
    assert_same_path(&ring, &found, &c, "ring");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(0.0, 3.0));
    assert_eq!(found.velocity(), Vector2::new(1.0, 0.0));
}

// With its axis down the circle's y axis is (0, -1, 0), so its point at t is
// the cylinder's at u = -t: velocity (-1, 0).
#[test]
fn a_circle_facing_against_the_axis_runs_against_u() {
    let c = cylinder(world(), R);
    let ring = circle(
        frame([0.0, 0.0, 3.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
        R,
        FULL,
    );
    let found = exact(&ring, &c);
    assert_same_path(&ring, &found, &c, "ring");
    assert_eq!(line2(found).origin(), Point2::new(0.0, 3.0));
    assert_eq!(line2(found).velocity(), Vector2::new(-1.0, 0.0));
}

// The p-curve's `u` origin is the angle of the circle's x axis on the grid.
// `Frame::new` turns the hint (cos a, sin a, 0) into an x axis whose `atan2` is
// `a` itself for each `a` below, and the grid
// value is `round(a / 2^-47) * 2^-47`, worked out exactly in rational
// arithmetic:
// - -3.0: q = -422212465065984 exactly, so -3.0 is on the grid;
// - -1.3: q = -182958734861926.40625, rounds to -182958734861926 (towards
//   zero, 0.09 of a step from a tie): -1.2999999999999972;
// - 0.0: q = 0;
// - 0.5: q = 70368744177664 = 2^46 exactly: 0.5;
// - 0.7: q = 98516241848729.59375, rounds up to 98516241848730:
//   0.7000000000000028;
// - 2.9: q = 408138716230451.1875, rounds down: 2.8999999999999986;
// - 3.1: q = 436286213901516.8125, rounds up: 3.1000000000000014.
// Every fraction is at least 0.09 of a step from a half, so an x axis one
// float away from these would give the same grid value.
#[test]
fn the_origin_is_the_circles_start_angle_on_the_grid() {
    let c = cylinder(world(), R);
    for (angle, on_grid) in [
        (-3.0, -3.0),
        (-1.3, -1.2999999999999972),
        (0.0, 0.0),
        (0.5, 0.5),
        (0.7, 0.7000000000000028),
        (2.9, 2.8999999999999986),
        (3.1, 3.1000000000000014),
    ] {
        let ring = circle(moved(&world(), 0.0, 0.0, 1.0, angle), R, FULL);
        let found = exact(&ring, &c);
        assert_eq!(
            line2(found).origin(),
            Point2::new(on_grid, 1.0),
            "angle {angle}"
        );
        assert_eq!(
            line2(found).origin().u,
            on_angle_grid(angle),
            "angle {angle}"
        );
        assert_same_path(&ring, &found, &c, "ring");
    }
}

// pi/2 is not on the grid ((pi/2) / 2^-47 =
// 884279719003555/4, so the nearest multiple is 884279719003556/4 steps):
// a circle whose x axis points along the cylinder's y axis starts at
// 1.5707963267948983, not at `FRAC_PI_2`. The cylinder's axis is the model's
// x axis here (permuted axes), the circle's frame is at (4, 0, 0) with x
// axis (0, 0, 1), which is the cylinder's y axis: height 4.
#[test]
fn a_quarter_turn_start_is_rounded_to_the_grid() {
    let c = cylinder(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), R);
    let ring = circle(
        frame([4.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        R,
        FULL,
    );
    let found = exact(&ring, &c);
    assert_same_path(&ring, &found, &c, "ring on x");
    assert_eq!(line2(found).origin(), Point2::new(1.5707963267948983, 4.0));
    assert_eq!(line2(found).velocity(), Vector2::new(1.0, 0.0));
    assert_ne!(line2(found).origin().u, FRAC_PI_2);
}

// A circle moved off the axis' origin and turned: height is its centre's
// along the axis, and a turn of its frame only moves where it starts.
#[test]
fn a_circle_on_a_tilted_cylinder_passes_both_oracles() {
    let f = tilted();
    let c = cylinder(f, R);
    for (z, turn, flip) in [(1.7, 1.1, false), (-2.0, -0.4, true), (0.0, 3.0, false)] {
        let base = moved(&f, 0.0, 0.0, z, turn);
        let g = if flip { reversed(&base) } else { base };
        let ring = circle(g, R, FULL);
        let found = exact(&ring, &c);
        assert_same_path(&ring, &found, &c, "tilted ring");
        near(line2(found).origin().v, z, 1e-13, "height");
        let expected_velocity = if flip { -1.0 } else { 1.0 };
        assert_eq!(
            line2(found).velocity(),
            Vector2::new(expected_velocity, 0.0)
        );
    }
}

// An arc is the same line with the arc's domain, and a domain need not hold
// 0: the line's origin is the angle at t = 0 all the same.
#[test]
fn an_arc_keeps_its_domain() {
    let c = cylinder(world(), R);
    for domain in [range(1.0, 2.5), range(-5.0, -4.0), range(3.0, 3.0 + TAU)] {
        let ring = circle(world(), R, domain);
        let found = exact(&ring, &c);
        assert_eq!(found.as_curve2().domain(), domain);
        assert_same_path(&ring, &found, &c, "arc");
        assert_eq!(line2(found).origin(), Point2::new(0.0, 0.0));
    }
}

// The second oracle takes any `u`: with a domain far from [0, 2 pi] the
// p-curve's `u` is well outside one turn, where `Surface::evaluate` would
// refuse it on a cylinder of the usual domain. The surface here is the
// definition, in plain `f64`. The arc [1000, 1000 + 2 pi] is at u near 1000,
// where the spacing of f64 is 1e-13: the oracle's bound still holds.
#[test]
fn a_u_outside_one_turn_passes_the_plain_oracle() {
    let f = tilted();
    let c = cylinder(f, R);
    for start in [3.0, -20.0, 100.0, 1000.0, -1000.0] {
        for flip in [false, true] {
            let base = moved(&f, 0.0, 0.0, 0.5, 0.8);
            let g = if flip { reversed(&base) } else { base };
            let ring = circle(g, R, range(start, start + TAU));
            let found = exact(&ring, &c);
            assert_domain(&ring, &found, "far arc");
            assert_plain_path(&ring, &found, &c, "far arc");
            let u = found.as_curve2().evaluate(start).unwrap().u;
            if start.abs() >= 20.0 {
                assert!(u.abs() > TAU, "u = {u}");
            }
        }
    }
}

// A closed circle, with its domain [a0, a0 + 2 pi] and a0 on the grid,
// spans exactly a turn in `u`: the p-curve at the end minus the p-curve at
// the start is TAU to the bit (grid values and TAU are multiples of 2^-47, so
// each sum is exact). With the circle facing
// against the axis the span is -TAU.
#[test]
fn a_closed_circle_spans_exactly_one_turn() {
    let c = cylinder(world(), R);
    let a0s = [
        0.0,
        0.5,
        -3.0,
        0.7000000000000028,
        -1.2999999999999972,
        25.0,
        31.9,
        -31.9,
    ];
    for turn in [0.0, 0.7, -3.0, 2.9] {
        for a0 in a0s {
            assert_eq!(on_angle_grid(a0), a0, "{a0} is on the grid");
            for (flip, span) in [(false, TAU), (true, -TAU)] {
                let base = moved(&world(), 0.0, 0.0, 1.0, turn);
                let g = if flip { reversed(&base) } else { base };
                let ring = circle(g, R, range(a0, a0 + TAU));
                let found = exact(&ring, &c);
                let p = found.as_curve2();
                let (start, end) = (p.evaluate(a0).unwrap().u, p.evaluate(a0 + TAU).unwrap().u);
                assert_eq!(end - start, span, "a0 = {a0}, turn = {turn}, flip = {flip}");
            }
        }
    }
}

// The cylinder's own seam: a whole circle on a cylinder placed anywhere.
#[test]
fn a_closed_circle_on_a_tilted_cylinder_spans_exactly_one_turn() {
    let f = tilted();
    let c = cylinder(f, R);
    for turn in [0.1, 1.9, -2.6] {
        let ring = circle(moved(&f, 0.0, 0.0, 2.0, turn), R, range(-3.0, -3.0 + TAU));
        let p = exact(&ring, &c);
        let q = p.as_curve2();
        let a0 = -3.0;
        assert_eq!(
            q.evaluate(a0 + TAU).unwrap().u - q.evaluate(a0).unwrap().u,
            TAU
        );
    }
}

// Row 6. An ellipse cut obliquely is a sinusoid in (u, v): nothing exact to
// give. The ellipse is the one a plane at 45 degrees cuts: radii R and R
// sqrt 2.
#[test]
fn an_oblique_ellipse_has_no_closed_form() {
    let c = cylinder(world(), R);
    let slope = std::f64::consts::FRAC_1_SQRT_2;
    let f = frame([0.0; 3], [0.0, -slope, slope], [1.0, 0.0, 0.0]);
    let e = ellipse(f, R, R * std::f64::consts::SQRT_2, FULL);
    assert_eq!(failure(&e, &c), PcurveError::NoClosedForm);
}

// Even one with equal radii: a circle seen as an ellipse is not guessed
// (so on a cylinder it is `NoClosedForm`, where on a plane it stays an
// `Ellipse2`).
#[test]
fn an_ellipse_with_equal_radii_is_still_an_ellipse() {
    let c = cylinder(world(), R);
    let e = ellipse(world(), R, R, FULL);
    assert_eq!(failure(&e, &c), PcurveError::NoClosedForm);
    assert!(matches!(
        exact(&e, &plane(world())),
        ClosedFormPcurve::Ellipse(_)
    ));
}

// An ellipse on a cylinder is "no closed form" whatever its position: level
// and about the axis (where a circle would be found), square to the axis
// (where a circle would be `CannotLie`), oblique, off the axis, and on a placed
// cylinder. A level line is the cylinder's own `CannotLie` (row 4), so the two
// answers differ.
#[test]
fn the_two_reasons_are_told_apart_on_a_cylinder() {
    let c = cylinder(world(), R);
    for f in [
        world(),
        frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        frame([0.0; 3], [0.0, -1.0, 1.0], [1.0, 0.0, 0.0]),
        frame([5.0, -7.0, 3.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    ] {
        let e = ellipse(f, R, 1.0, FULL);
        assert_eq!(failure(&e, &c), PcurveError::NoClosedForm, "{f:?}");
    }
    let placed = cylinder(tilted(), R);
    let e = ellipse(moved(&tilted(), 0.0, 0.0, 2.0, 0.4), R, 1.5, FULL);
    assert_eq!(failure(&e, &placed), PcurveError::NoClosedForm);
    let level = line([2.0, 0.0, 0.0], [0.0, 1.0, 0.0], range(0.0, 1.0));
    assert_eq!(failure(&level, &c), PcurveError::CannotLie);
}

// Rows 4 and 5 use no tolerance: the same answer whatever it is.
#[test]
fn the_tolerance_is_not_read_on_a_cylinder() {
    let f = tilted();
    let c = cylinder(f, R);
    let l = line([4.0, 6.0, 3.0], [0.3, 0.2, 1.0], range(0.0, 5.0));
    let ring = circle(moved(&f, 0.0, 0.0, 1.0, 0.3), R, FULL);
    for length in [1e-9, 1.0, 1e3] {
        assert_eq!(exact(&l, &c), exact_at(&l, &c, linear(length)));
        assert_eq!(exact(&ring, &c), exact_at(&ring, &c, linear(length)));
    }
}

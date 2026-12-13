//! Rows 7 to 9: a line (a ruling) and a circle on a cone, and an ellipse on
//! one. On a cone `u` is the angle about the axis, `v` the height along it,
//! and the radius is `r(v) = radius + v * tan(half_angle)` (it goes negative
//! past the apex). Every number below uses `tan = 3/4` (sine 3/5, cosine
//! 4/5), so a ruling's direction is (3, 0, 4) / 5.
//!
//! Hand-worked values are exact (rational arithmetic where they are rational).
//!
//! The same properties as `properties.rs` (orientation, rotation about the
//! axis, translation, dynamic range, domains not read, kind before position)
//! are stated for the cone at the end of this file.
//!
//! About the other nappe. A ruling that runs through the apex onto the other
//! nappe still has to satisfy `S(u, v) = C(t)`, and the plain oracle checks it.
//! If the end of the ruling that is farther from the axis is on the lower
//! nappe (`r(v) < 0` there), the angle of that end's off-axis vector is half a
//! turn off the right `u`. The code turns it round there, and the tests below
//! state the right `u`.

use crate::fixtures::*;
use crate::properties::{Disguised, Scribble, Sheet};
use geometry::{
    ClosedFormPcurve, Cone, PcurveError, Point2, Surface, Vector2, closed_form_pcurve,
    on_angle_grid,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const TAN: f64 = 0.75;

// Row 7. R = 2: the ruling from (2, 0, 0) along (3, 0, 4) reaches (5, 0, 4)
// at t = 5, where r(4) = 2 + 3 = 5. Angle 0, height 0, climbing 4/5 per unit:
// the unit direction of (3, 0, 4) is (0.6, 0, 0.8) to the bit
// so the climb is compared with `==`.
#[test]
fn a_ruling_keeps_its_angle_and_climbs_by_the_height() {
    let k = cone(world(), 2.0, TAN);
    let l = line([2.0, 0.0, 0.0], [3.0, 0.0, 4.0], range(0.0, 5.0));
    let found = exact(&l, &k);
    assert_same_path(&l, &found, &k, "ruling");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(0.0, 0.0));
    assert_eq!(found.velocity(), Vector2::new(0.0, 0.8));
}

// Running down: from (0, 5, 4) along (0, -3, -4) to (0, 2, 0). Angle pi/2
// (the point is on +y), height 4, velocity -4/5.
#[test]
fn a_ruling_running_down_has_a_negative_climb() {
    let k = cone(world(), 2.0, TAN);
    let l = line([0.0, 5.0, 4.0], [0.0, -3.0, -4.0], range(0.0, 5.0));
    let found = exact(&l, &k);
    assert_same_path(&l, &found, &k, "ruling down");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(FRAC_PI_2, 4.0));
    assert_eq!(found.velocity(), Vector2::new(0.0, -0.8));
}

// A cone on the model's x axis: x axis (0, 1, 0), y axis (0, 0, 1). The ruling from (0, 2, 0) along
// (4, 3, 0)/5 starts 2 from the axis and ends at (4, 5, 0), 5 from it: its
// angle is that of (0, 5, 0), which is 0, and its height is the start's, 0.
#[test]
fn a_ruling_on_a_cone_with_permuted_axes() {
    let k = cone(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 2.0, TAN);
    let l = line([0.0, 2.0, 0.0], [4.0, 3.0, 0.0], range(0.0, 5.0));
    let found = exact(&l, &k);
    assert_same_path(&l, &found, &k, "ruling along x");
    assert_eq!(line2(found).origin(), Point2::new(0.0, 0.0));
    assert_eq!(line2(found).velocity(), Vector2::new(0.0, 0.8));
}

// R = 0: the apex is the origin. The ruling that starts there along
// (-3, 0, 4) is on the -x side, angle pi: at its start the point has no angle
// of its own, so the angle comes from the end that is farther from the axis.
#[test]
fn a_ruling_that_starts_at_the_apex_takes_its_angle_from_its_far_end() {
    let k = cone(world(), 0.0, TAN);
    let l = line([0.0; 3], [-3.0, 0.0, 4.0], range(0.0, 5.0));
    let found = exact(&l, &k);
    assert_same_path(&l, &found, &k, "from the apex");
    assert_eq!(line2(found).origin(), Point2::new(PI, 0.0));
    // and the same for an apex off the model's origin, on a placed cone
    let f = tilted();
    let k = cone(f, 0.0, TAN);
    let e_r = f.x_axis() * 1.0_f64.cos() + f.y_axis() * 1.0_f64.sin();
    let d = e_r * 3.0 + f.z_axis() * 4.0;
    let o = f.origin();
    let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 5.0));
    let found = exact(&l, &k);
    assert_same_path(&l, &found, &k, "from the apex, placed");
    near(wrap(line2(found).origin().u - 1.0), 0.0, 1e-14, "u");
    near(line2(found).origin().v, 0.0, 1e-14, "v");
}

// The same ruling run towards the apex: the far end is its start.
#[test]
fn a_ruling_that_ends_at_the_apex_takes_its_angle_from_its_start() {
    let k = cone(world(), 0.0, TAN);
    let l = line([-3.0, 0.0, 4.0], [3.0, 0.0, -4.0], range(0.0, 5.0));
    let found = exact(&l, &k);
    assert_same_path(&l, &found, &k, "to the apex");
    assert_eq!(line2(found).origin(), Point2::new(PI, 4.0));
    assert_eq!(line2(found).velocity(), Vector2::new(0.0, -0.8));
}

// A ruling that runs through the apex onto the other nappe still
// satisfies `S(u, v) = C(t)`: `r(v)` goes negative. A cone cannot be built
// with its domain past the apex, so only the plain oracle takes it.
// The ruling from
// (6, 0, 8) towards the apex and on to (-3, 0, -4) starts 6 from the axis,
// farther than its end (3), on the upper nappe: angle 0, height 8.
#[test]
fn a_ruling_through_the_apex_from_the_upper_nappe_passes_the_plain_oracle() {
    let k = cone(world(), 0.0, TAN);
    let l = line([6.0, 0.0, 8.0], [-3.0, 0.0, -4.0], range(0.0, 15.0));
    let found = exact(&l, &k);
    assert_domain(&l, &found, "through the apex");
    assert_plain_path(&l, &found, &k, "through the apex");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(0.0, 8.0));
    assert_eq!(found.velocity(), Vector2::new(0.0, -0.8));
}

// The same line when the end that is farther from the axis is on the
// lower nappe: from (6, 0, -8) through the apex to (-3, 0, 4). At the start
// `r(-8) = -6`, so the point at angle 0 would be (-6, 0, -8): the angle that
// puts the start at (6, 0, -8) is pi. The ruling's `u` is half a
// turn from the angle of the off-axis vector of its farther end, so the test
// states `u` modulo a turn and asks for the oracle.
#[test]
fn a_ruling_through_the_apex_from_the_lower_nappe_passes_the_plain_oracle() {
    let k = cone(world(), 0.0, TAN);
    let l = line([6.0, 0.0, -8.0], [-3.0, 0.0, 4.0], range(0.0, 15.0));
    let found = exact(&l, &k);
    assert_domain(&l, &found, "from the lower nappe");
    assert_plain_path(&l, &found, &k, "from the lower nappe");
    let found = line2(found);
    near(wrap(found.origin().u - PI), 0.0, 1e-14, "u modulo a turn");
    assert_eq!(found.origin().v, -8.0);
    assert_eq!(found.velocity(), Vector2::new(0.0, 0.8));
}

// A ruling on the lower nappe alone: from (-3, 0, -4) to (-6, 0, -8), where
// `x = 0.75 v` with `v < 0` is at angle 0.
#[test]
fn a_ruling_wholly_on_the_lower_nappe_passes_the_plain_oracle() {
    let k = cone(world(), 0.0, TAN);
    let l = line([-3.0, 0.0, -4.0], [-3.0, 0.0, -4.0], range(0.0, 5.0));
    let found = exact(&l, &k);
    assert_domain(&l, &found, "lower nappe");
    assert_plain_path(&l, &found, &k, "lower nappe");
    let found = line2(found);
    near(wrap(found.origin().u), 0.0, 1e-14, "u modulo a turn");
    assert_eq!(found.origin().v, -4.0);
    assert_eq!(found.velocity(), Vector2::new(0.0, -0.8));
}

// A tie between the two ends of a ruling through the apex: from
// (3, 0, -4) to (-3, 0, 4), both 3 from the axis. The start is on the lower
// nappe, where `r(-4) = -3`: the point (3, 0, -4) is at angle pi, not 0. The
// height is the start's, -4.
#[test]
fn a_ruling_through_the_apex_with_equal_ends_passes_the_plain_oracle() {
    let k = cone(world(), 0.0, TAN);
    let l = line([3.0, 0.0, -4.0], [-3.0, 0.0, 4.0], range(0.0, 10.0));
    let found = exact(&l, &k);
    assert_plain_path(&l, &found, &k, "equal ends");
    let found = line2(found);
    near(wrap(found.origin().u - PI), 0.0, 1e-14, "u modulo a turn");
    assert_eq!(found.origin().v, -4.0);
    assert_eq!(found.velocity(), Vector2::new(0.0, 0.8));
}

// A ruling on a placed cone, either way round and from either end of the
// cone: each has to pass both oracles, and `u` is the ruling's own.
#[test]
fn a_ruling_on_a_tilted_cone_passes_both_oracles() {
    let f = tilted();
    for g in [f, reversed(&f)] {
        let k = cone(g, 2.0, TAN);
        for u in [0.4_f64, -2.5, 3.0] {
            let e_r = g.x_axis() * u.cos() + g.y_axis() * u.sin();
            let o = g.origin() + e_r * 2.0;
            let d = e_r * 3.0 + g.z_axis() * 4.0;
            let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 4.0));
            let found = exact(&l, &k);
            assert_same_path(&l, &found, &k, "tilted ruling");
            near(wrap(line2(found).origin().u - u), 0.0, 1e-14, "angle");
        }
    }
}

// A ruling's origin is the point at t = 0 whatever the domain.
#[test]
fn a_rulings_domain_is_kept_and_need_not_hold_zero() {
    let k = cone(world(), 2.0, TAN);
    for (start, end) in [(1.0, 5.0), (-3.0, -1.0), (0.5, 6.0)] {
        let l = line([2.0, 0.0, 0.0], [3.0, 0.0, 4.0], range(start, end));
        let found = exact(&l, &k);
        assert_same_path(&l, &found, &k, "ruling");
        assert_eq!(line2(found).origin(), Point2::new(0.0, 0.0));
        assert_eq!(found.as_curve2().domain(), range(start, end));
    }
}

// Row 8. R = 2, the circle at height 4 has radius 2 + 3 = 5: u = 0, v = 4,
// speed 1.
#[test]
fn a_circle_about_the_axis_keeps_its_height() {
    let k = cone(world(), 2.0, TAN);
    let ring = circle(
        frame([0.0, 0.0, 4.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        5.0,
        FULL,
    );
    let found = exact(&ring, &k);
    assert_same_path(&ring, &found, &k, "ring");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(0.0, 4.0));
    assert_eq!(found.velocity(), Vector2::new(1.0, 0.0));
}

// Facing against the axis it runs against u.
#[test]
fn a_circle_facing_against_the_axis_runs_against_u() {
    let k = cone(world(), 2.0, TAN);
    let ring = circle(
        frame([0.0, 0.0, 4.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
        5.0,
        FULL,
    );
    let found = exact(&ring, &k);
    assert_same_path(&ring, &found, &k, "ring");
    assert_eq!(line2(found).origin(), Point2::new(0.0, 4.0));
    assert_eq!(line2(found).velocity(), Vector2::new(-1.0, 0.0));
}

// On the cone whose axis is the model's x axis: the circle at (4, 0, 0) has
// radius 5. Its x axis (0, 1, 0) is the cone's x axis, so u = 0; with x axis
// (0, 0, 1) it is the cone's y axis, angle pi/2, which the grid moves to
// 1.5707963267948983 ((pi/2) / 2^-47 is a quarter off
// a whole number of steps).
#[test]
fn a_circle_on_a_cone_with_permuted_axes() {
    let k = cone(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 2.0, TAN);
    for (hint, u) in [
        ([0.0, 1.0, 0.0], 0.0),
        ([0.0, 0.0, 1.0], 1.5707963267948983),
    ] {
        let ring = circle(frame([4.0, 0.0, 0.0], [1.0, 0.0, 0.0], hint), 5.0, FULL);
        let found = exact(&ring, &k);
        assert_same_path(&ring, &found, &k, "ring along x");
        assert_eq!(line2(found).origin(), Point2::new(u, 4.0));
        assert_eq!(line2(found).velocity(), Vector2::new(1.0, 0.0));
    }
}

// A circle on a placed cone, either way round.
#[test]
fn a_circle_on_a_tilted_cone_passes_both_oracles() {
    let f = tilted();
    let k = cone(f, 2.0, TAN);
    for flip in [false, true] {
        let base = moved(&f, 0.0, 0.0, 3.0, -1.9);
        let g = if flip { reversed(&base) } else { base };
        let ring = circle(g, 2.0 + 3.0 * TAN, FULL);
        let found = exact(&ring, &k);
        assert_same_path(&ring, &found, &k, "tilted ring");
        near(line2(found).origin().v, 3.0, 1e-13, "height");
        assert_eq!(line2(found).velocity().u, if flip { -1.0 } else { 1.0 });
    }
}

// The domain is the circle's, and `u` is the angle at t = 0 even when the
// domain does not hold 0.
#[test]
fn an_arc_keeps_its_domain() {
    let k = cone(world(), 2.0, TAN);
    for domain in [range(1.0, 2.5), range(-5.0, -4.0), range(3.0, 3.0 + TAU)] {
        let ring = circle(
            frame([0.0, 0.0, 4.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            5.0,
            domain,
        );
        let found = exact(&ring, &k);
        assert_same_path(&ring, &found, &k, "arc");
        assert_eq!(found.as_curve2().domain(), domain);
    }
}

// The plain oracle takes any `u`, in or out of one turn: a ring of the
// cone with its arc at u near 20 and near -100.
#[test]
fn a_u_outside_one_turn_passes_the_plain_oracle() {
    let f = tilted();
    let k = cone(f, 2.0, TAN);
    for start in [-100.0, 20.0, 100.0] {
        let ring = circle(
            moved(&f, 0.0, 0.0, 3.0, 0.3),
            2.0 + 3.0 * TAN,
            range(start, start + TAU),
        );
        let found = exact(&ring, &k);
        assert_domain(&ring, &found, "far arc");
        assert_plain_path(&ring, &found, &k, "far arc");
    }
}

// A closed circle on a cone, with domain [a0, a0 + 2 pi] and a0 on the
// grid, spans exactly a turn in `u`, to the bit, as on a cylinder (a turn is
// a whole number of steps and each sum is exact below 64).
// Facing against the axis it spans -TAU.
#[test]
fn a_closed_circle_spans_exactly_one_turn() {
    let k = cone(world(), 2.0, TAN);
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
                let base = moved(&world(), 0.0, 0.0, 4.0, turn);
                let g = if flip { reversed(&base) } else { base };
                let ring = circle(g, 5.0, range(a0, a0 + TAU));
                let found = exact(&ring, &k);
                let p = found.as_curve2();
                let (start, end) = (p.evaluate(a0).unwrap().u, p.evaluate(a0 + TAU).unwrap().u);
                assert_eq!(end - start, span, "a0 = {a0}, turn = {turn}, flip = {flip}");
            }
        }
    }
    // The start itself, for the one angle the old cone test quoted:
    let ring = circle(moved(&world(), 0.0, 0.0, 4.0, 0.7), 5.0, FULL);
    assert_eq!(line2(exact(&ring, &k)).origin().u, 0.7000000000000028);
}

// Row 9. An ellipse is cut obliquely from a cone: a sinusoid in (u, v). Even
// one with equal radii (10) is not taken for a circle, and the answer does not
// depend on its position: about the axis, edge-on, oblique, off the axis.
#[test]
fn an_ellipse_has_no_closed_form_on_a_cone() {
    let k = cone(world(), 2.0, TAN);
    for f in [
        world(),
        frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        frame([0.0; 3], [0.0, -1.0, 1.0], [1.0, 0.0, 0.0]),
        frame([5.0, -7.0, 3.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    ] {
        for (rx, ry) in [(2.0, 3.0), (2.0, 2.0)] {
            let e = ellipse(f, rx, ry, FULL);
            assert_eq!(failure(&e, &k), PcurveError::NoClosedForm, "{f:?}");
        }
    }
    let placed = cone(tilted(), 2.0, TAN);
    let e = ellipse(moved(&tilted(), 0.0, 0.0, 2.0, 0.4), 4.0, 1.5, FULL);
    assert_eq!(failure(&e, &placed), PcurveError::NoClosedForm);
    assert!(matches!(
        exact(&ellipse(world(), 2.0, 2.0, FULL), &plane(world())),
        ClosedFormPcurve::Ellipse(_)
    ));
}

// Row 8's circle is `CannotLie` where its axis is square to the cone's, and
// row 9's ellipse is not: the kind decides first.
#[test]
fn the_two_reasons_are_told_apart_on_a_cone() {
    let k = cone(world(), 2.0, TAN);
    let square = frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert_eq!(
        failure(&circle(square, 1.0, FULL), &k),
        PcurveError::CannotLie
    );
    assert_eq!(
        failure(&ellipse(square, 2.0, 1.0, FULL), &k),
        PcurveError::NoClosedForm
    );
    let level = line([2.0, 0.0, 0.0], [0.0, 1.0, 0.0], range(0.0, 1.0));
    assert_eq!(failure(&level, &k), PcurveError::CannotLie);
}

// Rows 7 and 8 use the tolerance only for the ruling's on-axis test: a
// tolerance under the distance of the ruling's ends from the axis (2 and 5)
// changes nothing, and none changes a circle.
#[test]
fn the_tolerance_does_not_change_a_result_it_does_not_decide() {
    let f = tilted();
    let k = cone(f, 2.0, TAN);
    let e_r = f.x_axis() * 0.5_f64.cos() + f.y_axis() * 0.5_f64.sin();
    let o = f.origin() + e_r * 2.0;
    let d = e_r * 3.0 + f.z_axis() * 4.0;
    let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 5.0));
    let ring = circle(moved(&f, 0.0, 0.0, 4.0, 0.3), 5.0, FULL);
    for length in [1e-9, 1e-5, 1e-3, 1.0] {
        assert_eq!(
            exact(&l, &k),
            exact_at(&l, &k, linear(length)),
            "{length:e}"
        );
    }
    for length in [1e-9, 1.0, 1e3] {
        assert_eq!(
            exact(&ring, &k),
            exact_at(&ring, &k, linear(length)),
            "{length:e}"
        );
    }
}

// ---- Properties, on the cone ---------------------------------------------------

// Turning the cone's frame over (z and y negated) negates `u` and `v` in
// the formulas of row 8 and flips the velocity's sign. It does not map the
// cone to itself, unlike a plane or a cylinder: the radius would then grow
// with `-v`, so the curve of the original cone is not on the new one and the
// oracles do not apply to this pair. The statement is about the numbers only.
#[test]
fn turning_a_cone_over_negates_both_coordinates_of_a_ring() {
    let f = world();
    let (k, r) = (cone(f, 2.0, TAN), cone(reversed(&f), 2.0, TAN));
    let ring = circle(moved(&f, 0.0, 0.0, 4.0, 0.9), 5.0, FULL);
    let (a, b) = (line2(exact(&ring, &k)), line2(exact(&ring, &r)));
    near(a.origin().u, -b.origin().u, 1e-14, "start");
    assert_eq!(a.origin().v, -b.origin().v);
    assert_eq!(a.velocity().u, -b.velocity().u);
    assert_eq!(a.velocity().v, 0.0);
    assert_eq!(b.velocity().v, 0.0);
}

// Turning the circle's frame over flips the velocity's sign, and a line run
// backwards does the same for a ruling, keeping the origin.
#[test]
fn turning_the_curve_over_flips_the_velocity() {
    let f = world();
    let k = cone(f, 2.0, TAN);
    let base = moved(&f, 0.0, 0.0, 4.0, 0.4);
    let (up, down) = (circle(base, 5.0, FULL), circle(reversed(&base), 5.0, FULL));
    let (a, b) = (line2(exact(&up, &k)), line2(exact(&down, &k)));
    assert_eq!(a.velocity().u, 1.0);
    assert_eq!(b.velocity().u, -1.0);
    assert_eq!(a.origin().v, b.origin().v);
    near(a.origin().u, b.origin().u, 1e-14, "u");
    let there = line([2.0, 0.0, 0.0], [3.0, 0.0, 4.0], range(0.0, 1.0));
    let back = line([2.0, 0.0, 0.0], [-3.0, 0.0, -4.0], range(0.0, 1.0));
    let (a, b) = (line2(exact(&there, &k)), line2(exact(&back, &k)));
    assert_eq!(a.origin().v, b.origin().v);
    assert_eq!(a.velocity().v, -b.velocity().v);
}

// Turning the cone's frame by `a` about its axis moves every `u` by `-a`
// (mod a turn) and leaves `v` and the velocity alone. A ring's `u` is on the
// grid, half a step (3.6e-15) out either way; 1e-13 covers that and the
// frame's rounding.
#[test]
fn turning_a_cone_about_its_axis_shifts_u_and_not_v() {
    let f = tilted();
    for a in [0.3, -1.1, 2.0, 3.0] {
        let turned = moved(&f, 0.0, 0.0, 0.0, a);
        let ring = circle(moved(&f, 0.0, 0.0, 3.0, 0.7), 2.0 + 3.0 * TAN, FULL);
        let (p, q) = (
            line2(exact(&ring, &cone(f, 2.0, TAN))),
            line2(exact(&ring, &cone(turned, 2.0, TAN))),
        );
        near(
            wrap(p.origin().u - q.origin().u - a),
            0.0,
            1e-13,
            "u of a ring",
        );
        near(p.origin().v, q.origin().v, 1e-13, "v of a ring");
        assert_eq!(p.velocity(), q.velocity());
        let e_r = f.x_axis() * 1.2_f64.cos() + f.y_axis() * 1.2_f64.sin();
        let o = f.origin() + e_r * 2.0;
        let d = e_r * 3.0 + f.z_axis() * 4.0;
        let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 4.0));
        let (p, q) = (
            line2(exact(&l, &cone(f, 2.0, TAN))),
            line2(exact(&l, &cone(turned, 2.0, TAN))),
        );
        near(
            wrap(p.origin().u - q.origin().u - a),
            0.0,
            1e-13,
            "u of a ruling",
        );
        near(p.origin().v, q.origin().v, 1e-13, "v of a ruling");
        assert_eq!(p.velocity().u, q.velocity().u);
        near(p.velocity().v, q.velocity().v, 1e-15, "climb");
    }
}

// Moving curve and cone together by one vector changes nothing but
// rounding (the shift is of order 1e3, where f64 is spaced 1e-13: 1e-11).
#[test]
fn moving_curve_and_cone_together_changes_nothing() {
    let by = [1e3, -2e3, 5e2];
    let f = tilted();
    let g = shifted(&f, by);
    let e_r = f.x_axis() * 0.7_f64.cos() + f.y_axis() * 0.7_f64.sin();
    let o = f.origin() + e_r * 2.0;
    let d = e_r * 3.0 + f.z_axis() * 4.0;
    let l1 = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 4.0));
    let l2 = line(
        [o.x + by[0], o.y + by[1], o.z + by[2]],
        [d.x, d.y, d.z],
        range(0.0, 4.0),
    );
    let (a, b) = (
        line2(exact(&l1, &cone(f, 2.0, TAN))),
        line2(exact(&l2, &cone(g, 2.0, TAN))),
    );
    near(a.origin().u, b.origin().u, 1e-11, "row 7 u");
    near(a.origin().v, b.origin().v, 1e-11, "row 7 v");
    near(a.velocity().v, b.velocity().v, 1e-14, "row 7 climb");
    let r1 = circle(moved(&f, 0.0, 0.0, 3.0, 0.4), 2.0 + 3.0 * TAN, FULL);
    let r2 = circle(moved(&g, 0.0, 0.0, 3.0, 0.4), 2.0 + 3.0 * TAN, FULL);
    let (a, b) = (
        line2(exact(&r1, &cone(f, 2.0, TAN))),
        line2(exact(&r2, &cone(g, 2.0, TAN))),
    );
    near(a.origin().u, b.origin().u, 1e-11, "row 8 u");
    near(a.origin().v, b.origin().v, 1e-11, "row 8 v");
    assert_eq!(a.velocity(), b.velocity());
    assert_same_path(
        &l2,
        &exact(&l2, &cone(g, 2.0, TAN)),
        &cone(g, 2.0, TAN),
        "moved ruling",
    );
}

// Sizes from 1e-3 mm to 1e6 mm and offsets to 1e6, as the cylinder: both
// oracles within `1e-12 * max(1, L)`. The cone's radius at v = 0 is the size.
#[test]
fn the_dynamic_range_of_the_design_holds_on_a_cone() {
    for size in [1e-3, 1.0, 1e3, 1e6] {
        for offset in [0.0, 1e3, 1e6, -1e6] {
            let f = frame(
                [offset, -offset, offset / 2.0],
                [1.0, 2.0, 3.0],
                [1.0, 0.0, 0.0],
            );
            let what = format!("size {size:e}, offset {offset:e}");
            let k = cone(f, size, TAN);
            let ring = circle(
                moved(&f, 0.0, 0.0, size / 3.0, 0.7),
                size + size / 3.0 * TAN,
                FULL,
            );
            assert_same_path(&ring, &exact(&ring, &k), &k, &format!("ring, {what}"));
            let e_r = f.x_axis() * 0.4_f64.cos() + f.y_axis() * 0.4_f64.sin();
            let o = f.origin() + e_r * size;
            let d = e_r * 0.6 + f.z_axis() * 0.8;
            let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, size));
            assert_same_path(&l, &exact(&l, &k), &k, &format!("ruling, {what}"));
        }
    }
}

// Two cones that differ only in their domains give `==` results.
#[test]
fn the_surface_domain_is_not_read() {
    let wide = cone(world(), 2.0, TAN);
    let narrow = Cone::new(
        world(),
        2.0,
        TAN.atan(),
        range(0.0, 1.0),
        range(0.0, 1.0),
        tol(),
    )
    .unwrap();
    let far = Cone::new(
        world(),
        2.0,
        TAN.atan(),
        range(-5.0, -4.0),
        range(1e5, 1e6),
        tol(),
    )
    .unwrap();
    let ring = circle(
        frame([0.0, 0.0, 4.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        5.0,
        FULL,
    );
    let l = line([2.0, 0.0, 0.0], [3.0, 0.0, 4.0], range(0.0, 5.0));
    for other in [&narrow, &far] {
        assert_eq!(exact(&ring, &wide), exact(&ring, other));
        assert_eq!(exact(&l, &wide), exact(&l, other));
    }
}

// Kind before position, on a cone: an unknown curve is `NoClosedForm`,
// and a line or circle in a position the cone refuses, on an unknown
// surface, is too.
#[test]
fn kind_is_decided_before_position_on_a_cone() {
    let k = cone(world(), 2.0, TAN);
    let surface: &dyn Surface = &k;
    for domain in [range(0.0, 1.0), range(-5.0, -4.0), FULL] {
        assert_eq!(
            closed_form_pcurve(&Scribble(domain), surface, tol()),
            Err(PcurveError::NoClosedForm)
        );
    }
    let level = line([2.0, 0.0, 0.0], [0.0, 1.0, 0.0], range(0.0, 1.0));
    assert_eq!(failure(&level, &k), PcurveError::CannotLie);
    assert_eq!(
        closed_form_pcurve(&level, &Sheet, tol()),
        Err(PcurveError::NoClosedForm)
    );
    let result = closed_form_pcurve(&Disguised(level), &k, tol());
    assert_eq!(result, Err(PcurveError::NoClosedForm));
}

// A circle on a cone is a `Line2`, never a `Circle2`, for any placement of
// the circle.
#[test]
fn a_circle_on_a_cone_is_always_a_line() {
    let k = cone(world(), 2.0, TAN);
    for axis in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
        let ring = circle(frame([0.0, 0.0, 4.0], axis, [1.0, 0.0, 0.0]), 5.0, FULL);
        assert!(matches!(exact(&ring, &k), ClosedFormPcurve::Line(_)));
    }
}

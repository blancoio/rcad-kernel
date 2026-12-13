//! Rows 1 to 3: a line, a circle and an ellipse on a plane. On a plane `u`
//! and `v` are distances along the frame's x and y axes, so each shape keeps
//! its kind.
//!
//! Hand-worked values are exact (rational arithmetic where the answer is
//! rational). Where a test
//! says "to the bit" the value is the f64 nearest the exact one and every step
//! of the closed form is a correctly rounded operation on such values; where
//! it compares to 1e-15 the exact answer is not a float.
//!
//! No relation in this file is transitive: a p-curve relates one curve to one
//! surface, so there is nothing to chain.

use crate::fixtures::*;
use geometry::{ClosedFormPcurve, Point2, Vector2, Winding};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

// Row 1. The plane's origin is (1, 2, 3), so the line's point (4, 6, 3) is at
// (3, 4). The direction (3, 4, 0) has length 5, so
// the velocity is (3/5, 4/5): `normalized` scales by 4 to (0.75, 1, 0), whose
// length is exactly 1.25, and 0.75 / 1.25 and 1 / 1.25 are the floats nearest
// 0.6 and 0.8, which the literals are. The domain is the curve's.
#[test]
fn a_line_on_a_plane_is_a_line() {
    let p = plane(frame([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    let l = line([4.0, 6.0, 3.0], [3.0, 4.0, 0.0], range(0.0, 5.0));
    let found = exact(&l, &p);
    assert_same_path(&l, &found, &p, "line");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(3.0, 4.0));
    assert_eq!(found.velocity(), Vector2::new(0.6, 0.8));
}

// A plane whose axes are permuted, so that every dot product is exact:
// x axis (0, 1, 0), y
// axis (0, 0, 1), origin (1, 1, 1). The point (1, 3, 4) is at (2, 3); the
// direction (0, 3, 4)/5 is (0.6, 0.8) in the plane's axes.
#[test]
fn a_line_on_a_plane_with_permuted_axes() {
    let f = frame([1.0, 1.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let p = plane(f);
    let l = line([1.0, 3.0, 4.0], [0.0, 3.0, 4.0], range(0.0, 2.0));
    let found = exact(&l, &p);
    assert_same_path(&l, &found, &p, "permuted line");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(2.0, 3.0));
    assert_eq!(found.velocity(), Vector2::new(0.6, 0.8));
}

// The x axis is (0, 1, 0), so the y axis is z cross x = (-1, 0, 0). The
// point (2, 3, 0) is at (3, -2), and a step along +x is a step of -1 in v.
#[test]
fn the_plane_frame_decides_which_way_u_and_v_run() {
    let p = plane(frame([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]));
    let l = line([2.0, 3.0, 0.0], [1.0, 0.0, 0.0], range(0.0, 4.0));
    let found = exact(&l, &p);
    assert_same_path(&l, &found, &p, "rotated plane");
    let found = line2(found);
    assert_eq!(found.origin(), Point2::new(3.0, -2.0));
    assert_eq!(found.velocity(), Vector2::new(0.0, -1.0));
}

// The line's parameter is zero somewhere outside its domain, and the p-curve
// shares it: the origin is the point at t = 0, not at the start of the domain
// (4). The domain is the curve's, whether or not it holds 0.
#[test]
fn a_lines_origin_is_the_point_at_zero_and_its_domain_is_kept() {
    let p = plane(world());
    for (start, end) in [(2.0, 3.0), (-5.0, -4.0), (-1.0, 1.0), (1e3, 1e3 + 1.0)] {
        let l = line([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], range(start, end));
        let found = exact(&l, &p);
        assert_same_path(&l, &found, &p, "domain");
        assert_eq!(line2(found).origin(), Point2::new(1.0, 0.0));
        assert_eq!(found.as_curve2().domain(), range(start, end));
        let mid = 0.5 * (start + end);
        assert_eq!(
            found.as_curve2().evaluate(mid).unwrap(),
            Point2::new(1.0, mid)
        );
    }
}

// Any placement, both ways round: a line in a tilted plane, whose frame is
// aligned with no model axis, through points either side of the origin.
#[test]
fn a_line_in_a_tilted_plane_passes_both_oracles() {
    let f = tilted();
    for g in [f, reversed(&f)] {
        let p = plane(g);
        for (a, b) in [(1.0, 2.0), (-3.0, 0.5), (40.0, -25.0)] {
            let o = g.origin() + g.x_axis() * a + g.y_axis() * b;
            let d = g.x_axis() * 0.3 + g.y_axis() * -0.7;
            let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(-4.0, 6.0));
            assert_same_path(&l, &exact(&l, &p), &p, "tilted line");
        }
    }
}

// Row 2. Seen from above, the circle at (2, 3) of radius 2 runs
// anticlockwise from (4, 3): centre (2, 3), start (2, 0).
#[test]
fn a_circle_facing_the_normal_is_anticlockwise() {
    let p = plane(world());
    let c = circle(
        frame([2.0, 3.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        2.0,
        range(0.0, PI),
    );
    let found = exact(&c, &p);
    assert_same_path(&c, &found, &p, "circle");
    let found = circle2(found);
    assert_eq!(found.centre(), Point2::new(2.0, 3.0));
    assert_eq!(found.start(), Vector2::new(2.0, 0.0));
    assert_eq!(found.winding(), Winding::CounterClockwise);
}

// With its axis down the circle's y axis is (0, -1, 0):
// it runs clockwise from the same start.
#[test]
fn a_circle_facing_away_is_clockwise() {
    let p = plane(world());
    let c = circle(
        frame([2.0, 3.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
        2.0,
        FULL,
    );
    let found = exact(&c, &p);
    assert_same_path(&c, &found, &p, "circle");
    let found = circle2(found);
    assert_eq!(found.centre(), Point2::new(2.0, 3.0));
    assert_eq!(found.start(), Vector2::new(2.0, 0.0));
    assert_eq!(found.winding(), Winding::Clockwise);
}

// The circle's x axis is (0, 1, 0), so it starts at the top: start (0, 2).
#[test]
fn the_start_is_the_circles_own_x_axis() {
    let p = plane(world());
    let c = circle(
        frame([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        2.0,
        range(0.0, FRAC_PI_2),
    );
    let found = exact(&c, &p);
    assert_same_path(&c, &found, &p, "quarter");
    let found = circle2(found);
    assert_eq!(found.start(), Vector2::new(0.0, 2.0));
    assert_eq!(found.centre(), Point2::new(0.0, 0.0));
}

// Permuted axes: the plane has origin (1, 1, 1), x axis
// (0, 1, 0), y axis (0, 0, 1). The circle's centre (1, 5, 2) is at (4, 1); its
// x axis (0, 0, 1) is the plane's y, so the start is (0, 3); its y axis is
// (0, -1, 0), the plane's -x. Facing +1 turns it anticlockwise, and with its
// axis turned over (facing -1) clockwise, from the same centre and start.
#[test]
fn a_circle_on_a_plane_with_permuted_axes_both_ways_round() {
    let p = plane(frame([1.0, 1.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
    for (axis, winding) in [
        ([1.0, 0.0, 0.0], Winding::CounterClockwise),
        ([-1.0, 0.0, 0.0], Winding::Clockwise),
    ] {
        let c = circle(frame([1.0, 5.0, 2.0], axis, [0.0, 0.0, 1.0]), 3.0, FULL);
        let found = exact(&c, &p);
        assert_same_path(&c, &found, &p, "permuted circle");
        let found = circle2(found);
        assert_eq!(found.centre(), Point2::new(4.0, 1.0));
        assert_eq!(found.start(), Vector2::new(0.0, 3.0));
        assert_eq!(found.winding(), winding);
    }
}

// The plane's origin counts: a plane at (1, 2, 3) sees a circle centred at
// (4, 6, 3) at (3, 4).
#[test]
fn the_centre_is_taken_from_the_planes_origin() {
    let p = plane(frame([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    let c = circle(
        frame([4.0, 6.0, 3.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        2.0,
        range(-3.0, -1.0),
    );
    let found = exact(&c, &p);
    assert_same_path(&c, &found, &p, "offset plane");
    assert_eq!(circle2(found).centre(), Point2::new(3.0, 4.0));
    assert_eq!(circle2(found).start(), Vector2::new(0.0, 2.0));
    assert_eq!(found.as_curve2().domain(), range(-3.0, -1.0));
}

// Any placement, either way round, any turn of the circle's own frame, and
// domains of every kind: an arc, a whole turn, one not holding 0.
#[test]
fn a_circle_in_a_tilted_plane_passes_both_oracles() {
    let f = tilted();
    let p = plane(f);
    for (turn, flip) in [(0.0, false), (0.9, false), (-2.2, true), (3.0, true)] {
        for domain in [FULL, range(1.0, 2.5), range(-7.0, -4.0)] {
            let base = moved(&f, 1.5, -2.5, 0.0, turn);
            let g = if flip { reversed(&base) } else { base };
            let c = circle(g, 2.5, domain);
            let found = exact(&c, &p);
            assert_same_path(&c, &found, &p, "tilted circle");
            let w = circle2(found).winding();
            assert_eq!(w == Winding::Clockwise, flip);
        }
    }
}

// Row 3. The plane is z = 5, so the centre (1, 1, 5) is at (1, 1). The
// ellipse's x axis is (0, 1, 0) and its y axis z cross x = (-1, 0, 0): start is
// 3 * (0, 1) = (0, 3) and quarter 2 * (-1, 0) = (-2, 0).
#[test]
fn start_and_quarter_are_the_images_of_the_ellipses_axes() {
    let p = plane(frame([0.0, 0.0, 5.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
    let e = ellipse(
        frame([1.0, 1.0, 5.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        3.0,
        2.0,
        FULL,
    );
    let found = exact(&e, &p);
    assert_same_path(&e, &found, &p, "ellipse");
    let found = ellipse2(found);
    assert_eq!(found.centre(), Point2::new(1.0, 1.0));
    assert_eq!(found.start(), Vector2::new(0.0, 3.0));
    assert_eq!(found.quarter(), Vector2::new(-2.0, 0.0));
}

// With its axis down the ellipse's y axis is (0, -1, 0): start (3, 0),
// quarter (0, -2). Nothing here says "clockwise": an
// `Ellipse2` carries its turn in the order of its two vectors.
#[test]
fn an_ellipse_facing_away_has_its_quarter_turned() {
    let p = plane(world());
    let e = ellipse(
        frame([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
        3.0,
        2.0,
        FULL,
    );
    let found = exact(&e, &p);
    assert_same_path(&e, &found, &p, "flipped ellipse");
    let found = ellipse2(found);
    assert_eq!(found.start(), Vector2::new(3.0, 0.0));
    assert_eq!(found.quarter(), Vector2::new(0.0, -2.0));
}

// Permuted axes again: the ellipse on the
// permuted plane of the circle test has x axis (0, 0, 1) -> start 3 * (0, 1),
// y axis (0, -1, 0) -> quarter 2 * (-1, 0).
#[test]
fn an_ellipse_on_a_plane_with_permuted_axes() {
    let p = plane(frame([1.0, 1.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
    let e = ellipse(
        frame([1.0, 5.0, 2.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        3.0,
        2.0,
        range(-1.0, TAU - 1.0),
    );
    let found = exact(&e, &p);
    assert_same_path(&e, &found, &p, "permuted ellipse");
    let found = ellipse2(found);
    assert_eq!(found.centre(), Point2::new(4.0, 1.0));
    assert_eq!(found.start(), Vector2::new(0.0, 3.0));
    assert_eq!(found.quarter(), Vector2::new(-2.0, 0.0));
}

// Equal radii stay an `Ellipse2`: nothing recognises a circle.
#[test]
fn an_ellipse_with_equal_radii_stays_an_ellipse() {
    let p = plane(world());
    for radius in [2.0, 1e-3, 1e4] {
        let e = ellipse(world(), radius, radius, FULL);
        let found = exact(&e, &p);
        assert!(matches!(found, ClosedFormPcurve::Ellipse(_)), "{found:?}");
        assert_same_path(&e, &found, &p, "equal radii");
        assert_eq!(ellipse2(found).start(), Vector2::new(radius, 0.0));
        assert_eq!(ellipse2(found).quarter(), Vector2::new(0.0, radius));
    }
}

// The domain is the ellipse's and the angle is kept: at t the p-curve is
// (cos t, 4 sin t), so a partial arc keeps its own parameters. The values are
// not floats (cos 1.25), so 1e-15, one rounding of a product of order one.
#[test]
fn an_ellipse_arc_keeps_its_domain_and_its_angles() {
    let p = plane(world());
    for domain in [range(0.5, 2.0), range(-3.0, -1.5), range(10.0, 12.0)] {
        let e = ellipse(world(), 1.0, 4.0, domain);
        let found = exact(&e, &p);
        assert_same_path(&e, &found, &p, "arc");
        assert_eq!(found.as_curve2().domain(), domain);
        let t = 0.5 * (domain.start() + domain.end());
        let at = found.as_curve2().evaluate(t).unwrap();
        near(at.u, t.cos(), 1e-15, "u");
        near(at.v, 4.0 * t.sin(), 1e-15, "v");
    }
}

// Any placement, either way round, a domain holding no zero.
#[test]
fn an_ellipse_in_a_tilted_plane_passes_both_oracles() {
    let f = tilted();
    let p = plane(f);
    for (turn, flip) in [(0.0, false), (1.1, false), (-2.0, true)] {
        let base = moved(&f, -3.0, 4.0, 0.0, turn);
        let g = if flip { reversed(&base) } else { base };
        for domain in [range(-1.0, TAU - 1.0), range(4.0, 5.5)] {
            let e = ellipse(g, 3.0, 1.5, domain);
            assert_same_path(&e, &exact(&e, &p), &p, "tilted ellipse");
        }
    }
}

// A line, a circle and an ellipse give a `Line2`, a `Circle2` and an
// `Ellipse2`, and nothing else.
#[test]
fn each_shape_gives_its_own_kind() {
    let p = plane(world());
    let l = line([0.0; 3], [1.0, 0.0, 0.0], range(0.0, 1.0));
    assert!(matches!(exact(&l, &p), ClosedFormPcurve::Line(_)));
    let c = circle(world(), 1.0, FULL);
    assert!(matches!(exact(&c, &p), ClosedFormPcurve::Circle(_)));
    let e = ellipse(world(), 2.0, 1.0, FULL);
    assert!(matches!(exact(&e, &p), ClosedFormPcurve::Ellipse(_)));
}

// Far from the origin the second oracle sees the same shapes: a plane 5000
// away, and a circle on it, 4000 across.
#[test]
fn shapes_far_from_the_origin_pass_the_oracle() {
    let f = frame([5000.0, -3000.0, 40.0], [1.0, 1.0, 2.0], [0.0, 1.0, 0.0]);
    let p = plane(f);
    let c = circle(
        moved(&f, 9000.0, 7000.0, 0.0, 0.2),
        4000.0,
        range(-10.0, -4.0),
    );
    assert_same_path(&c, &exact(&c, &p), &p, "far circle");
}

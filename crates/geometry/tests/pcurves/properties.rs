//! Properties the design states, on the rows of parts 1a and 1b (plane and
//! cylinder): orientation symmetry, rotation about the axis, translation,
//! dynamic range, domains not read, kind before position, and the grid's
//! idempotence and oddness. The cone's own copies are in `cone.rs`.
//!
//! Transitivity: no relation here is transitive, except the two the grid has
//! by construction. A p-curve relates one curve to one surface, never three
//! things; "agrees to rounding" is not transitive; and the symmetries compose
//! only to within rounding. The two that hold exactly are idempotence
//! (`on_angle_grid(on_angle_grid(a)) == on_angle_grid(a)`) and oddness
//! (`on_angle_grid(-a) == -on_angle_grid(a)`), tested to the bit below.

use crate::fixtures::*;
use geometry::{
    ANGLE_GRID, BoundingBox, Curve, CurveDerivatives, Cylinder, GeometryError, Line,
    ParameterRange, PcurveError, Plane, Point3, Surface, SurfaceDerivatives, Vector3, Winding,
    closed_form_pcurve, on_angle_grid,
};
use std::any::Any;
use std::f64::consts::TAU;

// ---- Idempotence and oddness of the grid ------------------------------------

/// A fixed pseudo-random sequence in `[-1, 1)`, so that the test is the same
/// every run.
fn sequence(count: usize) -> Vec<f64> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    (0..count)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 11) as f64) / ((1_u64 << 52) as f64) - 1.0
        })
        .collect()
}

// Rounding to the grid twice is rounding once, and rounding a negative
// is the negative of rounding the positive, to the bit, across the range of
// angles a domain may reach (`ParameterRange::MAX_ANGLE` = 8192) and across
// the small ones, ties included.
#[test]
fn the_grid_is_idempotent_and_odd() {
    let mut values = vec![
        0.0,
        0.5 * ANGLE_GRID,
        1.5 * ANGLE_GRID,
        (0.5 * ANGLE_GRID).next_down(),
        (0.5 * ANGLE_GRID).next_up(),
        ANGLE_GRID,
        TAU,
        std::f64::consts::PI,
        std::f64::consts::FRAC_PI_2,
        1e-300,
        5e-324,
        8192.0,
    ];
    for x in sequence(2000) {
        values.extend([x, x * 8192.0, x * 1e-3, x * 1e-9, x * 1e-15]);
    }
    for a in values {
        let g = on_angle_grid(a);
        assert_eq!(
            on_angle_grid(g).to_bits(),
            g.to_bits(),
            "idempotent at {a:e}"
        );
        let h = on_angle_grid(-a);
        assert_eq!(h.to_bits(), (-g).to_bits(), "odd at {a:e}");
        // and it is a multiple of the step
        assert_eq!((g / ANGLE_GRID).fract(), 0.0, "on the grid at {a:e}");
    }
}

// Idempotence on the exact corners: a turn, half a step either side of a tie,
// the signs of zero and the non-numbers.
#[test]
fn the_grid_fixes_its_own_points_and_the_special_values() {
    assert_eq!(on_angle_grid(TAU), TAU);
    assert_eq!((TAU / ANGLE_GRID).fract(), 0.0);
    assert_eq!(on_angle_grid(0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(on_angle_grid(-0.0).to_bits(), (-0.0_f64).to_bits());
    assert!(on_angle_grid(f64::NAN).is_nan());
    assert_eq!(on_angle_grid(f64::INFINITY), f64::INFINITY);
    assert_eq!(on_angle_grid(f64::NEG_INFINITY), f64::NEG_INFINITY);
    // Half a step goes away from zero (`f64::round`), on either side of 0.
    assert_eq!(on_angle_grid(0.5 * ANGLE_GRID), ANGLE_GRID);
    assert_eq!(on_angle_grid(-0.5 * ANGLE_GRID), -ANGLE_GRID);
    assert_eq!(on_angle_grid((0.5 * ANGLE_GRID).next_down()), 0.0);
    assert_eq!(on_angle_grid((0.5 * ANGLE_GRID).next_up()), ANGLE_GRID);
}

// Grid values add exactly while the sum is under 64 (where the spacing of f64
// is still 2^-47): so the sums a seam makes stay on the grid.
// "Each under 32" would not do: 31.5 + 31.5 + TAU
// is over 64 and the identity fails there; this test stays under the bound.
#[test]
fn grid_values_add_exactly_under_the_bound() {
    for a in [-31.9, -3.1, -1e-9, 0.0, 0.7, 2.9, 31.9] {
        for b in [-25.5, -0.37 * a, 0.0, 0.7, 25.5] {
            let (g, h) = (on_angle_grid(a), on_angle_grid(b));
            assert!(g.abs() + h.abs() + TAU < 64.0);
            assert_eq!(on_angle_grid(g + h), g + h, "{a} + {b}");
            assert_eq!(((g + h) / ANGLE_GRID).fract(), 0.0);
            assert_eq!((h + (g + TAU)) - (h + g), TAU, "{a}, {b}");
        }
    }
}

// ---- Orientation symmetry ----------------------------------------------------

// Turning the surface frame over (its z and y axes negated, x kept)
// reflects a plane in its x axis: `v` of every point is negated, `u` is
// unchanged; the winding of a circle that faced the axis is now against it.
// On the model's own axes every product is exact, so `==`.
#[test]
fn turning_a_plane_over_negates_v_and_flips_a_circles_winding() {
    let f = world();
    let (p, q) = (plane(f), plane(reversed(&f)));
    // Row 1.
    let l = line([4.0, 6.0, 0.0], [3.0, 1.0, 0.0], range(0.0, 5.0));
    let (a, b) = (line2(exact(&l, &p)), line2(exact(&l, &q)));
    assert_eq!(a.origin().u, b.origin().u);
    assert_eq!(a.origin().v, -b.origin().v);
    assert_eq!(a.velocity().u, b.velocity().u);
    assert_eq!(a.velocity().v, -b.velocity().v);
    assert_same_path(&l, &exact(&l, &q), &q, "turned over, row 1");
    // Row 2.
    let c = circle(moved(&f, 1.0, 2.0, 0.0, 0.4), 2.0, FULL);
    let (a, b) = (circle2(exact(&c, &p)), circle2(exact(&c, &q)));
    assert_eq!(a.winding(), Winding::CounterClockwise);
    assert_eq!(b.winding(), Winding::Clockwise);
    assert_eq!(a.centre().u, b.centre().u);
    assert_eq!(a.centre().v, -b.centre().v);
    assert_eq!(a.start().u, b.start().u);
    assert_eq!(a.start().v, -b.start().v);
    assert_same_path(&c, &exact(&c, &q), &q, "turned over, row 2");
    // Row 3.
    let e = ellipse(moved(&f, 1.0, 2.0, 0.0, 0.4), 3.0, 2.0, FULL);
    let (a, b) = (ellipse2(exact(&e, &p)), ellipse2(exact(&e, &q)));
    assert_eq!(a.centre().v, -b.centre().v);
    assert_eq!(a.start().u, b.start().u);
    assert_eq!(a.start().v, -b.start().v);
    assert_eq!(a.quarter().u, b.quarter().u);
    assert_eq!(a.quarter().v, -b.quarter().v);
    assert_same_path(&e, &exact(&e, &q), &q, "turned over, row 3");
}

// The same on a placed plane, where the axes are rounded when the frame is
// turned over: equal to rounding.
#[test]
fn turning_a_tilted_plane_over_negates_v() {
    let f = tilted();
    let (p, q) = (plane(f), plane(reversed(&f)));
    let o = f.origin() + f.x_axis() * 4.0 + f.y_axis() * 6.0;
    let d = f.x_axis() * 3.0 + f.y_axis() * 1.0;
    let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 5.0));
    let (a, b) = (line2(exact(&l, &p)), line2(exact(&l, &q)));
    near(a.origin().u, b.origin().u, 1e-13, "u");
    near(a.origin().v, -b.origin().v, 1e-13, "v");
    near(a.velocity().u, b.velocity().u, 1e-15, "du");
    near(a.velocity().v, -b.velocity().v, 1e-15, "dv");
    assert_same_path(&l, &exact(&l, &q), &q, "reversed");
    let c = circle(moved(&f, 1.0, 2.0, 0.0, 0.4), 2.0, FULL);
    let (a, b) = (circle2(exact(&c, &p)), circle2(exact(&c, &q)));
    assert_eq!(a.winding(), Winding::CounterClockwise);
    assert_eq!(b.winding(), Winding::Clockwise);
    near(a.start().u, b.start().u, 1e-15, "start u");
    near(a.start().v, -b.start().v, 1e-15, "start v");
}

// Turning the cylinder's frame over negates `u` (its y axis is reversed) and
// `v` (its z axis is): the ruling at 0.9 rad is at -0.9 rad, and a circle
// that ran with `u` now runs against it. (Angles at exactly pi are left out:
// atan2 of a signed zero gives -pi there.)
#[test]
fn turning_a_cylinder_over_negates_both_coordinates() {
    let f = world();
    let (c, r) = (cylinder(f, 2.0), cylinder(reversed(&f), 2.0));
    let (x, y) = (2.0 * 0.9_f64.cos(), 2.0 * 0.9_f64.sin());
    // Row 4.
    let l = line([x, y, 1.0], [0.0, 0.0, 1.0], range(0.0, 3.0));
    let (a, b) = (line2(exact(&l, &c)), line2(exact(&l, &r)));
    near(a.origin().u, 0.9, 1e-15, "u");
    near(b.origin().u, -0.9, 1e-15, "u turned over");
    assert_eq!(a.origin().v, 1.0);
    assert_eq!(b.origin().v, -1.0);
    assert_eq!(a.velocity().v, -b.velocity().v);
    assert_same_path(&l, &exact(&l, &r), &r, "turned over, row 4");
    // Row 5.
    let ring = circle(moved(&f, 0.0, 0.0, 1.0, 0.9), 2.0, FULL);
    let (a, b) = (line2(exact(&ring, &c)), line2(exact(&ring, &r)));
    near(a.origin().u, -b.origin().u, 1e-14, "start");
    assert_eq!(a.origin().v, -b.origin().v);
    assert_eq!(a.velocity().u, -b.velocity().u);
    assert_same_path(&ring, &exact(&ring, &r), &r, "turned over, row 5");
}

// Turning the circle's own frame over (x kept): the winding flips on a plane,
// the velocity's sign on a cylinder, and the p-curve still lies on the
// surface. On a plane the start and centre do not move.
#[test]
fn turning_the_circles_frame_over_flips_the_direction() {
    let f = world();
    let base = moved(&f, 1.0, 2.0, 0.0, 0.4);
    let (p, c) = (plane(f), cylinder(f, 2.0));
    let (up, down) = (circle(base, 2.0, FULL), circle(reversed(&base), 2.0, FULL));
    let (a, b) = (circle2(exact(&up, &p)), circle2(exact(&down, &p)));
    assert_eq!(a.winding(), Winding::CounterClockwise);
    assert_eq!(b.winding(), Winding::Clockwise);
    assert_eq!(a.centre(), b.centre());
    near(a.start().u, b.start().u, 1e-15, "start u");
    near(a.start().v, b.start().v, 1e-15, "start v");
    assert_same_path(&down, &exact(&down, &p), &p, "circle turned over");
    let ring = moved(&f, 0.0, 0.0, 0.5, 0.4);
    let (up, down) = (circle(ring, 2.0, FULL), circle(reversed(&ring), 2.0, FULL));
    let (a, b) = (line2(exact(&up, &c)), line2(exact(&down, &c)));
    assert_eq!(a.velocity().u, 1.0);
    assert_eq!(b.velocity().u, -1.0);
    assert_eq!(a.origin().v, b.origin().v);
    near(a.origin().u, b.origin().u, 1e-14, "u");
    assert_same_path(&down, &exact(&down, &c), &c, "ring turned over");
}

// The ellipse's frame turned over: its start is the same and its quarter is
// the opposite, so that it turns the other way (row 3).
#[test]
fn turning_the_ellipses_frame_over_negates_its_quarter() {
    let f = world();
    let p = plane(f);
    let base = moved(&f, 1.0, -2.0, 0.0, 0.6);
    let (up, down) = (
        ellipse(base, 3.0, 2.0, FULL),
        ellipse(reversed(&base), 3.0, 2.0, FULL),
    );
    let (a, b) = (ellipse2(exact(&up, &p)), ellipse2(exact(&down, &p)));
    assert_eq!(a.centre(), b.centre());
    near(a.start().u, b.start().u, 1e-15, "start u");
    near(a.start().v, b.start().v, 1e-15, "start v");
    near(a.quarter().u, -b.quarter().u, 1e-15, "quarter u");
    near(a.quarter().v, -b.quarter().v, 1e-15, "quarter v");
    assert_same_path(&down, &exact(&down, &p), &p, "ellipse turned over");
}

// A line run the other way keeps its origin and negates its velocity
// (rows 1 and 4): the direction's sign is the only thing that changed.
#[test]
fn a_line_run_backwards_negates_its_velocity() {
    let (p, c) = (plane(tilted()), cylinder(tilted(), 2.0));
    let f = tilted();
    let o = f.origin() + f.x_axis() * 1.5 + f.y_axis() * 0.5;
    let d = f.x_axis() * 0.3 + f.y_axis() * -0.7;
    let there = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 1.0));
    let back = line([o.x, o.y, o.z], [-d.x, -d.y, -d.z], range(0.0, 1.0));
    let (a, b) = (line2(exact(&there, &p)), line2(exact(&back, &p)));
    assert_eq!(a.origin(), b.origin());
    assert_eq!(a.velocity().u, -b.velocity().u);
    assert_eq!(a.velocity().v, -b.velocity().v);
    let ring = f.origin() + (f.x_axis() * 0.4_f64.cos() + f.y_axis() * 0.4_f64.sin()) * 2.0;
    let up = line(
        [ring.x, ring.y, ring.z],
        [f.z_axis().x, f.z_axis().y, f.z_axis().z],
        range(0.0, 1.0),
    );
    let down = line(
        [ring.x, ring.y, ring.z],
        [-f.z_axis().x, -f.z_axis().y, -f.z_axis().z],
        range(0.0, 1.0),
    );
    let (a, b) = (line2(exact(&up, &c)), line2(exact(&down, &c)));
    assert_eq!(a.origin(), b.origin());
    assert_eq!(a.velocity().v, -b.velocity().v);
    assert_eq!(a.velocity().u, 0.0);
    assert_eq!(b.velocity().u, 0.0);
}

// ---- Rotation about the axis ---------------------------------------------------

// Turning the cylinder's frame by `a` about its axis moves every `u` by
// `-a` (mod a turn) and leaves `v` and the velocity alone. A ruling's `u` is
// not rounded; a circle's is on the grid, so it is out by up to half a step
// (3.6e-15) as well: 1e-13 covers both, and the frame's rounding.
#[test]
fn turning_a_cylinder_about_its_axis_shifts_u_and_not_v() {
    let f = tilted();
    for a in [0.3, -1.1, 2.0, 3.0] {
        let turned = moved(&f, 0.0, 0.0, 0.0, a);
        // Row 5.
        let ring = circle(moved(&f, 0.0, 0.0, 1.5, 0.7), 2.0, FULL);
        let (p, q) = (
            line2(exact(&ring, &cylinder(f, 2.0))),
            line2(exact(&ring, &cylinder(turned, 2.0))),
        );
        near(
            wrap(p.origin().u - q.origin().u - a),
            0.0,
            1e-13,
            "u of a ring",
        );
        near(p.origin().v, q.origin().v, 1e-13, "v of a ring");
        assert_eq!(p.velocity(), q.velocity());
        // Row 4.
        let o = f.origin() + (f.x_axis() * 1.2_f64.cos() + f.y_axis() * 1.2_f64.sin()) * 2.0;
        let l = line(
            [o.x, o.y, o.z],
            [f.z_axis().x, f.z_axis().y, f.z_axis().z],
            range(0.0, 2.0),
        );
        let (p, q) = (
            line2(exact(&l, &cylinder(f, 2.0))),
            line2(exact(&l, &cylinder(turned, 2.0))),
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

// ---- Translation -------------------------------------------------------------

// Moving curve and surface together by one vector changes nothing but
// rounding. The shift is of order 1e3, where the spacing of f64 is 1e-13, so
// an offset taken from two rounded positions is out by 1e-12 or so, an angle
// on a radius-2 cylinder by 5e-13: the bound is 1e-11.
#[test]
fn moving_curve_and_surface_together_changes_nothing() {
    let by = [1e3, -2e3, 5e2];
    let f = tilted();
    let g = shifted(&f, by);
    // Row 1.
    let o = f.origin() + f.x_axis() * 1.0 + f.y_axis() * 2.0;
    let d = f.x_axis() * 0.3 + f.y_axis() * 0.5;
    let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, 3.0));
    let l2 = line(
        [o.x + by[0], o.y + by[1], o.z + by[2]],
        [d.x, d.y, d.z],
        range(0.0, 3.0),
    );
    let (a, b) = (line2(exact(&l, &plane(f))), line2(exact(&l2, &plane(g))));
    near(a.origin().u, b.origin().u, 1e-11, "row 1 u");
    near(a.origin().v, b.origin().v, 1e-11, "row 1 v");
    near(a.velocity().u, b.velocity().u, 1e-14, "row 1 du");
    near(a.velocity().v, b.velocity().v, 1e-14, "row 1 dv");
    assert_same_path(&l2, &exact(&l2, &plane(g)), &plane(g), "row 1 moved");
    // Row 2.
    let c1 = circle(moved(&f, 1.0, 2.0, 0.0, 0.4), 2.0, FULL);
    let c2 = circle(moved(&g, 1.0, 2.0, 0.0, 0.4), 2.0, FULL);
    let (a, b) = (
        circle2(exact(&c1, &plane(f))),
        circle2(exact(&c2, &plane(g))),
    );
    near(a.centre().u, b.centre().u, 1e-11, "row 2 centre u");
    near(a.centre().v, b.centre().v, 1e-11, "row 2 centre v");
    near(a.start().u, b.start().u, 1e-14, "row 2 start u");
    near(a.start().v, b.start().v, 1e-14, "row 2 start v");
    assert_eq!(a.winding(), b.winding());
    // Row 3.
    let e1 = ellipse(moved(&f, -1.0, 2.0, 0.0, 1.4), 3.0, 1.5, FULL);
    let e2 = ellipse(moved(&g, -1.0, 2.0, 0.0, 1.4), 3.0, 1.5, FULL);
    let (a, b) = (
        ellipse2(exact(&e1, &plane(f))),
        ellipse2(exact(&e2, &plane(g))),
    );
    near(a.centre().u, b.centre().u, 1e-11, "row 3 centre u");
    near(a.quarter().v, b.quarter().v, 1e-14, "row 3 quarter v");
    // Rows 4 and 5.
    let k1 = circle(moved(&f, 0.0, 0.0, 1.0, 0.4), 2.0, FULL);
    let k2 = circle(moved(&g, 0.0, 0.0, 1.0, 0.4), 2.0, FULL);
    let (a, b) = (
        line2(exact(&k1, &cylinder(f, 2.0))),
        line2(exact(&k2, &cylinder(g, 2.0))),
    );
    near(a.origin().u, b.origin().u, 1e-11, "row 5 u");
    near(a.origin().v, b.origin().v, 1e-11, "row 5 v");
    assert_eq!(a.velocity(), b.velocity());
    let p1 = f.origin() + (f.x_axis() * 1.1_f64.cos() + f.y_axis() * 1.1_f64.sin()) * 2.0;
    let r1 = line(
        [p1.x, p1.y, p1.z],
        [f.z_axis().x, f.z_axis().y, f.z_axis().z],
        range(0.0, 2.0),
    );
    let r2 = line(
        [p1.x + by[0], p1.y + by[1], p1.z + by[2]],
        [f.z_axis().x, f.z_axis().y, f.z_axis().z],
        range(0.0, 2.0),
    );
    let (a, b) = (
        line2(exact(&r1, &cylinder(f, 2.0))),
        line2(exact(&r2, &cylinder(g, 2.0))),
    );
    near(a.origin().u, b.origin().u, 1e-11, "row 4 u");
    near(a.origin().v, b.origin().v, 1e-11, "row 4 v");
}

// ---- Dynamic range -----------------------------------------------------------

// Sizes from a micron-scale 1e-3 mm to a kilometre (1e6 mm), offsets up
// to a kilometre (design.md's dynamic range): on every row the plan's oracle
// and the plain one hold within `1e-12 * max(1, L)`, `L` the largest
// coordinate of the case. Part of the error is the angle grid: half a step of
// 3.6e-15 rad on a radius of 1e6 is 3.6e-9, far under the bound there (1e-6).
#[test]
fn the_dynamic_range_of_the_design_holds() {
    for size in [1e-3, 1.0, 1e3, 1e6] {
        for offset in [0.0, 1e3, 1e6, -1e6] {
            let f = frame(
                [offset, -offset, offset / 2.0],
                [1.0, 2.0, 3.0],
                [1.0, 0.0, 0.0],
            );
            let what = format!("size {size:e}, offset {offset:e}");
            // On a plane: a line, a circle, an ellipse.
            let p = plane(f);
            let o = f.origin() + f.x_axis() * (size / 2.0) + f.y_axis() * (size / 3.0);
            let d = f.x_axis() * 0.3 + f.y_axis() * 0.4;
            let l = line([o.x, o.y, o.z], [d.x, d.y, d.z], range(0.0, size));
            assert_same_path(&l, &exact(&l, &p), &p, &format!("line, {what}"));
            let c = circle(moved(&f, size / 2.0, size / 4.0, 0.0, 0.7), size, FULL);
            assert_same_path(&c, &exact(&c, &p), &p, &format!("circle, {what}"));
            let e = ellipse(moved(&f, size / 2.0, 0.0, 0.0, 0.3), size, size / 2.0, FULL);
            assert_same_path(&e, &exact(&e, &p), &p, &format!("ellipse, {what}"));
            // On a cylinder: a ring and a ruling.
            let cy = cylinder(f, size);
            let ring = circle(moved(&f, 0.0, 0.0, size / 3.0, 0.7), size, FULL);
            assert_same_path(&ring, &exact(&ring, &cy), &cy, &format!("ring, {what}"));
            let q = f.origin()
                + (f.x_axis() * 0.4_f64.cos() + f.y_axis() * 0.4_f64.sin()) * size
                + f.z_axis() * (size / 3.0);
            let z = f.z_axis();
            let ruling = line([q.x, q.y, q.z], [z.x, z.y, z.z], range(0.0, size));
            assert_same_path(
                &ruling,
                &exact(&ruling, &cy),
                &cy,
                &format!("ruling, {what}"),
            );
        }
    }
}

// ---- Domains are not read ------------------------------------------------------

// Two surfaces that differ only in their domains give results that are
// `==`, row by row: a plane of any rectangle, a cylinder of any `u` and `v`
// range, even one that cannot hold the p-curve.
#[test]
fn the_surface_domain_is_not_read() {
    let f = frame([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let planes = [
        plane(f),
        Plane::new(f, range(0.0, 1.0), range(0.0, 1.0), tol()).unwrap(),
        Plane::new(f, range(-1e6, -1e5), range(1e5, 1e6), tol()).unwrap(),
    ];
    let l = line([4.0, 6.0, 3.0], [3.0, 4.0, 0.0], range(0.0, 5.0));
    let c = circle(f, 2.0, FULL);
    let e = ellipse(f, 2.0, 1.0, FULL);
    for p in &planes[1..] {
        assert_eq!(exact(&l, &planes[0]), exact(&l, p));
        assert_eq!(exact(&c, &planes[0]), exact(&c, p));
        assert_eq!(exact(&e, &planes[0]), exact(&e, p));
    }
    let cylinders = [
        cylinder(world(), 2.0),
        Cylinder::new(world(), 2.0, range(0.0, 1.0), range(0.0, 1.0), tol()).unwrap(),
        Cylinder::new(world(), 2.0, range(-5.0, -4.0), range(1e5, 1e6), tol()).unwrap(),
    ];
    let ring = circle(moved(&world(), 0.0, 0.0, 1.0, 0.7), 2.0, FULL);
    let ruling = line([2.0, 0.0, 0.0], [0.0, 0.0, 1.0], range(0.0, 1.0));
    for k in &cylinders[1..] {
        assert_eq!(exact(&ring, &cylinders[0]), exact(&ring, k));
        assert_eq!(exact(&ruling, &cylinders[0]), exact(&ruling, k));
    }
}

// ---- Kind before position ------------------------------------------------------

/// A curve this crate does not know. Evaluating it fails, so that a function
/// which looked at its points would not answer `NoClosedForm`.
pub struct Scribble(pub ParameterRange);

impl Curve for Scribble {
    fn domain(&self) -> ParameterRange {
        self.0
    }
    fn evaluate(&self, _: f64) -> Result<Point3, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn derivatives(&self, _: f64, _: usize) -> Result<CurveDerivatives, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A line this crate cannot tell from its own: it holds a `Line` and answers
/// for it, but is a type of its own.
pub struct Disguised(pub Line);

impl Curve for Disguised {
    fn domain(&self) -> ParameterRange {
        self.0.domain()
    }
    fn evaluate(&self, t: f64) -> Result<Point3, GeometryError> {
        self.0.evaluate(t)
    }
    fn derivatives(&self, t: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        self.0.derivatives(t, order)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.0.bounding_box()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A surface this crate does not know.
pub struct Sheet;

impl Surface for Sheet {
    fn u_domain(&self) -> ParameterRange {
        ParameterRange::FULL_TURN
    }
    fn v_domain(&self) -> ParameterRange {
        ParameterRange::FULL_TURN
    }
    fn evaluate(&self, _: f64, _: f64) -> Result<Point3, GeometryError> {
        Ok(Point3::new(0.0, 0.0, 0.0))
    }
    fn derivatives(&self, _: f64, _: f64, _: usize) -> Result<SurfaceDerivatives, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn normal(&self, _: f64, _: f64) -> Result<Vector3, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Err(GeometryError::Overflow)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

// The curve's kind is decided before its position: a curve of a type the
// table does not name is `NoClosedForm` on a plane and on a cylinder, whatever
// its domain, and whether or not it can even be evaluated.
#[test]
fn an_unknown_curve_is_no_closed_form_on_every_surface() {
    let (flat, round) = (plane(world()), cylinder(world(), 2.0));
    let surfaces: [&dyn Surface; 3] = [&flat, &round, &Sheet];
    for domain in [range(0.0, 1.0), range(-5.0, -4.0), FULL] {
        for s in surfaces {
            let result = closed_form_pcurve(&Scribble(domain), s, tol());
            assert_eq!(result, Err(PcurveError::NoClosedForm));
        }
    }
    // A line in all but its type is still not one.
    let l = line([0.0; 3], [1.0, 0.0, 0.0], range(0.0, 1.0));
    let result = closed_form_pcurve(&Disguised(l), &plane(world()), tol());
    assert_eq!(result, Err(PcurveError::NoClosedForm));
}

// The surface's kind is decided before the curve's position: on a surface
// of a type the table does not name, a line along the normal of a plane
// (`CannotLie` there), a line level round a cylinder, a circle square to the
// axis, an ellipse edge-on, and the ones the table could answer are all
// `NoClosedForm`.
#[test]
fn an_unknown_surface_is_no_closed_form_whatever_the_curves_position() {
    let along = line([0.0; 3], [0.0, 0.0, 1.0], range(0.0, 1.0));
    let level = line([2.0, 0.0, 0.0], [0.0, 1.0, 0.0], range(0.0, 1.0));
    let square = circle(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 1.0, FULL);
    let flat = ellipse(
        frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        2.0,
        1.0,
        FULL,
    );
    let fine = circle(world(), 1.0, FULL);
    // The curves are `CannotLie` (or a closed form) on the surfaces that follow.
    assert_eq!(failure(&along, &plane(world())), PcurveError::CannotLie);
    assert_eq!(
        failure(&level, &cylinder(world(), 2.0)),
        PcurveError::CannotLie
    );
    assert_eq!(failure(&square, &plane(world())), PcurveError::CannotLie);
    assert_eq!(failure(&flat, &plane(world())), PcurveError::CannotLie);
    let curves: [&dyn Curve; 5] = [&along, &level, &square, &flat, &fine];
    for c in curves {
        assert_eq!(
            closed_form_pcurve(c, &Sheet, tol()),
            Err(PcurveError::NoClosedForm)
        );
    }
}

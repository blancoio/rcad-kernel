//! P4-15 part b: `end_derivatives_from_surface`, the end derivatives of a loft
//! taken from the surface it continues, at either end.
//!
//! Oracles (spec "Oracles"):
//!
//! - Beside a sphere (equator and other latitudes), a cylinder and a plane the
//!   helper returns the exact vectors of part a, to rounding: there `W * D`
//!   lies in the section's space, so the square Greville solve is exact. The
//!   cases are run at both ends: `First` with the neighbour's `v` domain
//!   `[phi0 - 1, phi0]`, `Last` with `[phi0, phi0 + 1]`.
//! - `HELPER_BOUND = 4e-12 R`, from the conditioning of the solve times the
//!   rounding of the partials. The collocation matrix of a 9-point quadratic
//!   basis at its Greville sites has a condition number `kappa` below 30 (for
//!   degree 2 de Boor's bound is of order 10; 30 leaves room for the circle's
//!   double knots). Each row `W D` carries the rounding of `sin`, `cos` and of
//!   the circle's rational derivatives, at most `8 eps` relative to
//!   `|D| <= sqrt(2) lambda R` (the corner control points are `sqrt(2) R` from
//!   the axis). The solve multiplies that by `kappa` and `T = c / w` by
//!   `1 / w_min = sqrt(2)`: `30 * 8 * sqrt(2) * sqrt(2) lambda R eps = 240
//!   lambda R eps`, which is `120 eps R = 2.7e-14 R` at `lambda = 1/2`. The
//!   bound allows 150 times that, because the growth of the banded
//!   elimination was not measured; it is relative to `R`, so the
//!   dynamic-range test uses the same constant.
//! - Linearity in `across` is exact for a power of two (scaling by `2^n` is
//!   exact in floating point and the solve is the same matrix), so it is
//!   checked bit for bit. The negated `across` with the neighbour on the other
//!   side gives `-T1` and the same `T2`; the sphere's partials do not depend on
//!   the side, so these are bit for bit too (`-0.0 == 0.0` counts as equal).
//! - A loft built from the helper's vectors leaves the neighbour with the same
//!   points (`gap <= 1e-12` of the model's size), the same normals (own
//!   direct measurement) and the same normal curvature (`curvature_mismatch`,
//!   task 29), within part a's `angle_bound` / `curvature_bound`. At the `Last`
//!   end the measure is local (`v = 1`). `tangent_mismatch` (P4-6) is not in
//!   this stack: its version of these lofts is the held file.
//! - On a general NURBS neighbour the mismatches are measured and printed
//!   (`--nocapture`), not asserted to a design bound: the numbers go to the
//!   owner.
//!
//! Exact expected values: the equator's, the cylinder's and the plane's are
//! dyadic rationals (`T1 = lambda R z`, `T2 = -lambda^2 P`, `L axis`, `a e_u +
//! b e_v`), written out; the others involve `sin` and `cos`, which
//! exact rational arithmetic does not have, so they come from the closed forms
//! of `ends_common::sphere_vectors`.
//!
//! Written before the implementation; public API only; names provisional.

use crate::common;
use crate::ends_common;

use common::*;
use construct::{
    EndDerivatives, LoftEnd, LoftEnds, LoftOptions, end_derivatives_from_surface, loft_with_ends,
};
use ends_common::*;
use geometry::{
    BoundarySide, Curve2, Cylinder, Line2, NormalScale, ParameterRange, PathSide, Plane, Point2,
    Surface, Vector2, Vector3, curvature_mismatch,
};
use nurbs::{AngleMap, KnotVector, NurbsCurve, NurbsSurface};
use std::f64::consts::TAU;

/// See the module comment.
const HELPER_BOUND: f64 = 4e-12 * R;
/// The model's size in the loft tests.
const SIZE: f64 = 4.0;

#[track_caller]
fn assert_rows(got: &[Vec<Vector3>], want: &[Vector3], bound: f64, what: &str) {
    assert_eq!(got.len(), 1, "{what}: one segment");
    assert_eq!(
        got[0].len(),
        want.len(),
        "{what}: one vector per control point"
    );
    for (i, (g, w)) in got[0].iter().zip(want).enumerate() {
        assert!(
            diff_length(*g, *w) <= bound,
            "{what}: vector {i}: {g:?} vs {w:?}"
        );
    }
}

#[track_caller]
fn assert_all(rows: &[Vec<Vector3>], want: [f64; 3], bound: f64, what: &str) {
    for (s, row) in rows.iter().enumerate() {
        for (i, t) in row.iter().enumerate() {
            assert_vector(*t, want, bound, &format!("{what}: segment {s}, vector {i}"));
        }
    }
}

fn same_bits(a: Vector3, b: Vector3) -> bool {
    a.x.to_bits() == b.x.to_bits()
        && a.y.to_bits() == b.y.to_bits()
        && a.z.to_bits() == b.z.to_bits()
}

fn scale_rows(rows: &[Vec<Vector3>], k: f64) -> Vec<Vec<Vector3>> {
    rows.iter()
        .map(|r| r.iter().map(|t| *t * k).collect())
        .collect()
}

fn mirror(t: Vector3) -> Vector3 {
    v(t.x, t.y, -t.z)
}

// ---- the sphere ----

/// The `v` domain of a neighbour sphere that meets a section at latitude `phi0`
/// at `end`, when the loft goes where `sign * LAMBDA` points in `v`: the
/// neighbour lies on the other side of the section.
fn neighbour_range(end: LoftEnd, sign: f64, phi0: f64) -> ParameterRange {
    let below = (end == LoftEnd::First) == (sign > 0.0);
    if below {
        range(phi0 - 1.0, phi0)
    } else {
        range(phi0, phi0 + 1.0)
    }
}

/// The circle at latitude `phi` of the sphere of radius `r` through `eq` (an
/// equator of that radius).
fn latitude_r(eq: &NurbsCurve, r: f64, phi: f64) -> NurbsCurve {
    let points = eq
        .control_points()
        .iter()
        .map(|q| p(q.x * phi.cos(), q.y * phi.cos(), r * phi.sin()))
        .collect();
    spline_curve(
        eq.degree(),
        eq.knots().as_slice().to_vec(),
        points,
        eq.weights().to_vec(),
    )
}

/// `sphere_vectors` for radius `r`: the same closed forms.
fn vectors_r(eq: &NurbsCurve, r: f64, phi0: f64) -> (Vec<Vector3>, Vec<Vector3>) {
    let (sn, cs) = phi0.sin_cos();
    let first = eq
        .control_points()
        .iter()
        .map(|q| v(-sn * q.x, -sn * q.y, r * cs) * LAMBDA)
        .collect();
    let second = eq
        .control_points()
        .iter()
        .map(|q| v(cs * q.x, cs * q.y, r * sn) * (-LAMBDA * LAMBDA))
        .collect();
    (first, second)
}

fn latitude_path(eq: &NurbsCurve, phi0: f64) -> Line2 {
    let dom = eq.domain();
    Line2::new(Point2::new(dom.start(), phi0), Vector2::new(1.0, 0.0), dom).unwrap()
}

/// The helper beside the sphere of radius `r` at latitude `phi0`, the loft going
/// along `across_v` in `v`.
fn sphere_helper(
    r: f64,
    phi0: f64,
    end: LoftEnd,
    across_v: f64,
    curvature: bool,
) -> EndDerivatives {
    let eq = circle_curve(unit_frame_at(0.0), r, range(0.0, TAU));
    let sign = if across_v > 0.0 { 1.0 } else { -1.0 };
    let sphere = Sphere::new(
        eq.clone(),
        p(0.0, 0.0, 0.0),
        r,
        neighbour_range(end, sign, phi0),
    );
    let path = latitude_path(&eq, phi0);
    end_derivatives_from_surface(
        end,
        &[latitude_r(&eq, r, phi0)],
        &sphere,
        &[&path as &dyn Curve2],
        Vector2::new(0.0, across_v),
        curvature,
        tolerance(),
    )
    .unwrap()
}

fn helper_on_sphere(phi0: f64, end: LoftEnd, curvature: bool) -> EndDerivatives {
    sphere_helper(R, phi0, end, LAMBDA, curvature)
}

const ENDS: [LoftEnd; 2] = [LoftEnd::First, LoftEnd::Last];

#[test]
fn the_helper_gives_the_exact_vectors_beside_the_sphere_at_the_equator() {
    let eq = equator();
    for end in ENDS {
        let got = helper_on_sphere(0.0, end, true);
        // At the equator T1 = lambda R z everywhere, and T2 = -lambda^2 P_i:
        // dyadic, so exact.
        for t in &got.first[0] {
            assert_vector(*t, [0.0, 0.0, LAMBDA * R], HELPER_BOUND, "lambda R z");
        }
        for (t, q) in got.second.expect("second asked for")[0]
            .iter()
            .zip(eq.control_points())
        {
            let want = [-LAMBDA * LAMBDA * q.x, -LAMBDA * LAMBDA * q.y, 0.0];
            assert_vector(*t, want, HELPER_BOUND, &format!("{end:?}: -lambda^2 P"));
        }
    }
}

#[test]
fn the_helper_gives_the_exact_vectors_at_other_latitudes_at_both_ends() {
    let eq = equator();
    for end in ENDS {
        for phi0 in [0.0, 0.3, -0.7, 1.2] {
            let got = helper_on_sphere(phi0, end, true);
            let (t1, t2) = sphere_vectors(&eq, phi0);
            let what = format!("{end:?} at {phi0}");
            assert_rows(&got.first, &t1, HELPER_BOUND, &format!("T1 {what}"));
            assert_rows(
                &got.second.expect("second"),
                &t2,
                HELPER_BOUND,
                &format!("T2 {what}"),
            );
        }
    }
}

#[test]
fn without_curvature_the_helper_gives_no_second_derivative_and_the_same_tangent() {
    let eq = equator();
    for end in ENDS {
        for phi0 in [0.0, 0.3, -0.7] {
            let got = helper_on_sphere(phi0, end, false);
            assert!(got.second.is_none(), "{end:?} at {phi0}");
            let (t1, _) = sphere_vectors(&eq, phi0);
            assert_rows(&got.first, &t1, HELPER_BOUND, "T1");
            // With curvature the first vectors are the same to the bound.
            let with = helper_on_sphere(phi0, end, true);
            assert_rows(&with.first, &got.first[0], 2.0 * HELPER_BOUND, "same T1");
        }
    }
}

// ---- the cylinder ----

/// A cylinder of radius `R` on `v` in `[-1, 0]` (`First`) or `[0, 1]` (`Last`),
/// its angle path and the circle section at `v = 0`.
fn cylinder_beside(end: LoftEnd) -> (Cylinder, AnglePath, NurbsCurve) {
    let circle0 = circle(unit_frame_at(0.0), R, range(0.0, TAU));
    let s0 = NurbsCurve::from_circle(&circle0).unwrap();
    let v_domain = match end {
        LoftEnd::First => range(-1.0, 0.0),
        LoftEnd::Last => range(0.0, 1.0),
    };
    let cylinder = Cylinder::new(
        unit_frame_at(0.0),
        R,
        range(0.0, TAU),
        v_domain,
        tolerance(),
    )
    .unwrap();
    let path = AnglePath::new(s0.clone(), AngleMap::from_circle(&circle0), R, 0.0);
    (cylinder, path, s0)
}

fn cylinder_helper(end: LoftEnd, length: f64) -> (EndDerivatives, NurbsCurve) {
    let (cylinder, path, s0) = cylinder_beside(end);
    let got = end_derivatives_from_surface(
        end,
        std::slice::from_ref(&s0),
        &cylinder,
        &[&path as &dyn Curve2],
        Vector2::new(0.0, length),
        true,
        tolerance(),
    )
    .unwrap();
    (got, s0)
}

#[test]
fn the_helper_gives_the_axis_times_l_and_zero_beside_a_cylinder() {
    for end in ENDS {
        for length in [2.0, 0.5, 8.0] {
            let (got, s0) = cylinder_helper(end, length);
            let count = s0.control_points().len();
            assert_rows(
                &got.first,
                &vec![v(0.0, 0.0, length); count],
                4e-12 * length,
                &format!("{end:?}: T1 = L axis"),
            );
            assert_rows(
                &got.second.unwrap(),
                &vec![Vector3::ZERO; count],
                4e-12 * length * length,
                &format!("{end:?}: T2 = 0"),
            );
        }
    }
}

// ---- a plane with a slanted across and joined segments ----

/// One segment of a polyline: its start `(x, y)`, its end `(x, y)`, and its
/// parameter range `[a, b]`.
type Piece = ((f64, f64), (f64, f64), f64, f64);

/// Segments of a polyline in the plane `z = 0` (`u = x`, `v = y`), with the
/// parameters `[a, b]` of each, as curves and as paths on the plane
/// (`p(t) = origin + t velocity`). All values are dyadic, so the paths meet the
/// curves exactly (checked with Python's `fractions` while writing: segment `k`
/// has `velocity = (p1 - p0) / (b - a)` and `origin = p0 - a velocity`, every
/// one a dyadic rational).
fn plane_pieces(spec: &[Piece]) -> (Plane, Vec<NurbsCurve>, Vec<Line2>) {
    let plane = Plane::new(
        unit_frame_at(0.0),
        range(-1.0, 4.0),
        range(-1.0, 3.0),
        tolerance(),
    )
    .unwrap();
    let mut section = Vec::new();
    let mut paths = Vec::new();
    for &((x0, y0), (x1, y1), a, b) in spec {
        section.push(line_curve(p(x0, y0, 0.0), p(x1, y1, 0.0), a, b));
        let vel = Vector2::new((x1 - x0) / (b - a), (y1 - y0) / (b - a));
        paths.push(
            Line2::new(
                Point2::new(x0 - a * vel.u, y0 - a * vel.v),
                vel,
                range(a, b),
            )
            .unwrap(),
        );
    }
    (plane, section, paths)
}

fn two_pieces() -> (Plane, Vec<NurbsCurve>, Vec<Line2>) {
    plane_pieces(&[
        ((0.0, 0.0), (1.0, 0.5), 0.0, 1.0),
        ((1.0, 0.5), (2.0, 1.0), 3.0, 5.0),
    ])
}

fn three_pieces() -> (Plane, Vec<NurbsCurve>, Vec<Line2>) {
    plane_pieces(&[
        ((0.0, 0.0), (1.0, 0.5), 0.0, 1.0),
        ((1.0, 0.5), (2.0, 1.5), 1.0, 3.0),
        ((2.0, 1.5), (3.0, 2.5), 3.0, 7.0),
    ])
}

fn on_plane(
    end: LoftEnd,
    plane: &Plane,
    section: &[NurbsCurve],
    paths: &[Line2],
    across: Vector2,
) -> EndDerivatives {
    let paths: Vec<&dyn Curve2> = paths.iter().map(|q| q as &dyn Curve2).collect();
    end_derivatives_from_surface(end, section, plane, &paths, across, true, tolerance()).unwrap()
}

#[test]
fn a_slanted_across_on_a_plane_gives_constant_vectors_per_segment_and_a_loft_accepts_them() {
    for (name, (plane, section, paths)) in [("two", two_pieces()), ("three", three_pieces())] {
        for end in ENDS {
            let across = Vector2::new(0.3, 1.0);
            let got = on_plane(end, &plane, &section, &paths, across);
            assert_eq!(got.first.len(), section.len(), "{name}");
            // D1 = a e_u + b e_v on every control point, D2 = 0.
            assert_all(
                &got.first,
                [0.3, 1.0, 0.0],
                1e-12,
                &format!("{name} {end:?} T1"),
            );
            assert_all(
                got.second.as_ref().unwrap(),
                [0.0, 0.0, 0.0],
                1e-12,
                &format!("{name} {end:?} T2"),
            );
            // The vectors at each joint agree.
            for w in got.first.windows(2) {
                let a = *w[0].last().unwrap();
                let b = w[1][0];
                assert!(diff_length(a, b) <= 1e-12, "{name}: joint {a:?} vs {b:?}");
            }
            // And a loft takes them: the end section beside a copy moved along z.
            let (below, above): (Vec<_>, Vec<_>) = (
                section.iter().map(|c| moved(c, 0.0, 0.0, -1.0)).collect(),
                section.iter().map(|c| moved(c, 0.0, 0.0, 1.0)).collect(),
            );
            let (sections, ends) = match end {
                LoftEnd::First => (
                    vec![section.clone(), above],
                    LoftEnds {
                        first: Some(got),
                        last: None,
                    },
                ),
                LoftEnd::Last => (
                    vec![below, section.clone()],
                    LoftEnds {
                        first: None,
                        last: Some(got),
                    },
                ),
            };
            let l = loft_with_ends(&sections, &ends, LoftOptions::default(), tolerance())
                .unwrap_or_else(|e| panic!("{name} {end:?}: {e:?}"));
            assert_eq!(l.surfaces.len(), section.len(), "{name} {end:?}");
        }
    }
}

// ---- linearity and sign in across ----

#[test]
fn across_scaled_by_a_power_of_two_scales_t1_by_k_and_t2_by_k_squared_bit_for_bit() {
    for end in ENDS {
        let base = sphere_helper(R, 0.3, end, LAMBDA, true);
        for k in [2.0, 0.5, 4.0, 0.125, 1024.0] {
            let got = sphere_helper(R, 0.3, end, k * LAMBDA, true);
            let first = scale_rows(&base.first, k);
            let second = scale_rows(base.second.as_ref().unwrap(), k * k);
            for (g, w) in got.first[0].iter().zip(&first[0]) {
                assert!(same_bits(*g, *w), "{end:?} k {k}: T1 {g:?} vs {w:?}");
            }
            for (g, w) in got.second.as_ref().unwrap()[0].iter().zip(&second[0]) {
                assert!(same_bits(*g, *w), "{end:?} k {k}: T2 {g:?} vs {w:?}");
            }
        }
    }
    // The same on a plane with a slanted across: the scaling is of the pair.
    let (plane, section, paths) = two_pieces();
    let base = on_plane(
        LoftEnd::First,
        &plane,
        &section,
        &paths,
        Vector2::new(0.3, 1.0),
    );
    for k in [2.0, 0.25] {
        let got = on_plane(
            LoftEnd::First,
            &plane,
            &section,
            &paths,
            Vector2::new(0.3 * k, k),
        );
        for (g, w) in got
            .first
            .iter()
            .flatten()
            .zip(scale_rows(&base.first, k).iter().flatten())
        {
            assert!(same_bits(*g, *w), "plane k {k}: {g:?} vs {w:?}");
        }
    }
}

#[test]
fn the_negated_across_with_the_neighbour_on_the_other_side_negates_t1_and_keeps_t2() {
    for end in ENDS {
        for phi0 in [0.0, 0.3, -0.7] {
            let up = sphere_helper(R, phi0, end, LAMBDA, true);
            let down = sphere_helper(R, phi0, end, -LAMBDA, true);
            for (a, b) in up.first[0].iter().zip(&down.first[0]) {
                // `-0.0 == 0.0` counts as equal.
                assert!(
                    a.x == -b.x && a.y == -b.y && a.z == -b.z,
                    "{end:?} at {phi0}: T1 {a:?} vs {b:?}"
                );
            }
            for (a, b) in up.second.as_ref().unwrap()[0]
                .iter()
                .zip(&down.second.as_ref().unwrap()[0])
            {
                assert!(
                    a.x == b.x && a.y == b.y && a.z == b.z,
                    "{end:?} at {phi0}: T2 {a:?} vs {b:?}"
                );
            }
        }
    }
}

// ---- dynamic range and symmetry ----

#[test]
fn the_vectors_scale_with_the_radius_over_six_orders_of_magnitude() {
    let mut relative = Vec::new();
    for r in [1e-3, 1.0, 1e3] {
        let eq = circle_curve(unit_frame_at(0.0), r, range(0.0, TAU));
        for end in ENDS {
            for phi0 in [0.0, 0.3, -0.7] {
                let got = sphere_helper(r, phi0, end, LAMBDA, true);
                let (t1, t2) = vectors_r(&eq, r, phi0);
                // The same relative bound as `HELPER_BOUND` (that is 4e-12 R).
                let bound = 4e-12 * r;
                let what = format!("r {r:e} {end:?} at {phi0}");
                assert_rows(&got.first, &t1, bound, &format!("T1 {what}"));
                assert_rows(&got.second.unwrap(), &t2, bound, &format!("T2 {what}"));
                relative.push((r, end, phi0, got.first[0].clone()));
            }
        }
    }
    // The vectors over r agree between the extreme radii (same bound).
    for (r, end, phi0, a) in &relative {
        for (r2, end2, phi02, b) in &relative {
            if *r == 1e-3 && *r2 == 1e3 && end == end2 && phi0 == phi02 {
                for (x, y) in a.iter().zip(b) {
                    let d = diff_length(*x * (1.0 / r), *y * (1.0 / r2));
                    assert!(d <= 8e-12, "{end:?} at {phi0}: {d:e}");
                }
            }
        }
    }
}

#[test]
fn the_case_mirrored_in_z_gives_the_mirrored_vectors() {
    for end in ENDS {
        for phi0 in [0.3, -0.7, 1.2] {
            let up = sphere_helper(R, phi0, end, LAMBDA, true);
            // Mirrored: the section at -phi0, the loft going down.
            let down = sphere_helper(R, -phi0, end, -LAMBDA, true);
            let (a, b) = (&up.first[0], &down.first[0]);
            for (x, y) in a.iter().zip(b) {
                assert!(
                    diff_length(mirror(*x), *y) <= HELPER_BOUND,
                    "{end:?} at {phi0}: T1 {x:?} vs {y:?}"
                );
            }
            let (a, b) = (up.second.as_ref().unwrap(), down.second.as_ref().unwrap());
            for (x, y) in a[0].iter().zip(&b[0]) {
                assert!(
                    diff_length(mirror(*x), *y) <= HELPER_BOUND,
                    "{end:?} at {phi0}: T2 {x:?} vs {y:?}"
                );
            }
        }
    }
}

// ---- a loft built from the helper, measured against its neighbour ----

/// Position gap, normal angle and curvature mismatch of the loft's `v = 1`
/// boundary against `neighbour` along `path` (the `Last` end): the loft is on
/// the `-v` side of its boundary, the neighbour on the `+v` side. As
/// `ends_common::measure`, which does the `v = 0` boundary.
fn measure_last(
    surface: &NurbsSurface,
    neighbour: &dyn Surface,
    path: &dyn Curve2,
    size: f64,
) -> Measured {
    let dom = surface.u_domain();
    let top = surface.v_domain().end();
    let (mut gap, mut angle) = (0.0f64, 0.0f64);
    for u in spaced(dom.start(), dom.end(), 48) {
        let q = path.evaluate(u).unwrap();
        let there = neighbour.evaluate(q.u, q.v).unwrap();
        gap = gap.max((surface.point_at(u, top).unwrap() - there).length());
        let a = surface.normal(u, top).unwrap();
        let b = neighbour.normal(q.u, q.v).unwrap();
        angle = angle.max(normal_angle(a, b));
    }
    let loft_path = Line2::new(Point2::new(dom.start(), top), Vector2::new(1.0, 0.0), dom).unwrap();
    let a = BoundarySide {
        surface,
        path: &loft_path,
        interior: PathSide::Right,
        scale: NormalScale::from_samples(surface, size, dom, surface.v_domain(), 9).unwrap(),
    };
    let b = BoundarySide {
        surface: neighbour,
        path,
        interior: PathSide::Left,
        scale: NormalScale::from_samples(
            neighbour,
            size,
            neighbour.u_domain(),
            neighbour.v_domain(),
            9,
        )
        .unwrap(),
    };
    let found = curvature_mismatch(&a, &b, dom, 16, tolerance()).unwrap();
    assert_eq!(found.skipped, 0, "no sample left out");
    Measured {
        gap,
        angle,
        curvature: found.worst.expect("compared").value,
    }
}

fn measure_end(
    end: LoftEnd,
    surface: &NurbsSurface,
    neighbour: &dyn Surface,
    path: &dyn Curve2,
) -> Measured {
    match end {
        LoftEnd::First => measure(surface, neighbour, path, R),
        LoftEnd::Last => measure_last(surface, neighbour, path, R),
    }
}

/// The loft of `near` (the section at the end) with `far` (the other one), the
/// given derivatives at `end`.
fn loft_at(end: LoftEnd, near: NurbsCurve, far: NurbsCurve, given: EndDerivatives) -> NurbsSurface {
    let (sections, ends) = match end {
        LoftEnd::First => (
            vec![vec![near], vec![far]],
            LoftEnds {
                first: Some(given),
                last: None,
            },
        ),
        LoftEnd::Last => (
            vec![vec![far], vec![near]],
            LoftEnds {
                first: None,
                last: Some(given),
            },
        ),
    };
    loft_with_ends(&sections, &ends, LoftOptions::default(), tolerance())
        .unwrap()
        .surfaces
        .into_iter()
        .next()
        .unwrap()
}

/// The sphere loft at `end`: the section at `phi0`, the other at `phi0 + 1`
/// (`First`) or `phi0 - 1` (`Last`).
fn sphere_loft(end: LoftEnd, phi0: f64, curvature: bool) -> (NurbsSurface, Sphere, Line2) {
    let eq = equator();
    let other = match end {
        LoftEnd::First => phi0 + 1.0,
        LoftEnd::Last => phi0 - 1.0,
    };
    let given = helper_on_sphere(phi0, end, curvature);
    let surface = loft_at(end, at_latitude(&eq, phi0), at_latitude(&eq, other), given);
    let sphere = Sphere::new(
        eq.clone(),
        p(0.0, 0.0, 0.0),
        R,
        neighbour_range(end, 1.0, phi0),
    );
    (surface, sphere, latitude_path(&eq, phi0))
}

#[test]
fn a_loft_from_the_helper_continues_the_sphere_to_second_order_at_both_ends() {
    for end in ENDS {
        for phi0 in [0.0, 0.6, -0.4] {
            let (surface, sphere, path) = sphere_loft(end, phi0, true);
            let m = measure_end(end, &surface, &sphere, &path);
            let what = format!("{end:?} at {phi0}");
            assert!(m.gap <= 1e-12 * SIZE, "{what}: gap {:e}", m.gap);
            assert!(
                m.angle <= angle_bound(&surface),
                "{what}: angle {:e}",
                m.angle
            );
            assert!(
                m.curvature <= curvature_bound(&surface),
                "{what}: curvature mismatch {:e}",
                m.curvature
            );
        }
    }
}

/// Without curvature the helper still gives G1 and the curvature mismatch is
/// clearly nonzero: the loft is a quadratic through two sections and `T1`, and
/// at the equator its radial `S_vv` is `-1.84` against the sphere's `-0.5`,
/// a normal curvature mismatch near `1.3 / |S_v|^2 = 1.3` (the same at both
/// ends by symmetry); `0.5 / R = 0.25` is a safe floor, far above
/// `curvature_bound`.
#[test]
fn a_loft_from_the_helper_without_curvature_is_g1_and_not_g2() {
    for end in ENDS {
        let (surface, sphere, path) = sphere_loft(end, 0.0, false);
        let m = measure_end(end, &surface, &sphere, &path);
        assert!(m.gap <= 1e-12 * SIZE, "{end:?}: gap {:e}", m.gap);
        assert!(
            m.angle <= angle_bound(&surface),
            "{end:?}: angle {:e}",
            m.angle
        );
        assert!(
            m.curvature > 0.5 / R,
            "{end:?}: curvature mismatch {:e}",
            m.curvature
        );
        assert!(m.curvature > 1000.0 * curvature_bound(&surface));
    }
}

#[test]
fn a_loft_from_the_helper_continues_the_cylinder_to_second_order_at_both_ends() {
    for end in ENDS {
        let length = 2.0;
        let (cylinder, path, s0) = cylinder_beside(end);
        let (given, _) = cylinder_helper(end, length);
        // The other section: wider, 1 away along the axis, on the loft's side.
        let height = match end {
            LoftEnd::First => 1.0,
            LoftEnd::Last => -1.0,
        };
        let far = circle_curve(unit_frame_at(height), 1.5 * R, range(0.0, TAU));
        let surface = loft_at(end, s0, far, given);
        let m = measure_end(end, &surface, &cylinder, &path);
        // |S_v| = L = 2 at the end; the model's size is below 5.
        let d1 = derivative_bound(&surface, 5.0, 1);
        let d2 = derivative_bound(&surface, 5.0, 2);
        assert!(m.gap <= 1e-12 * SIZE, "{end:?}: gap {:e}", m.gap);
        assert!(m.angle <= 4.0 * d1 / length, "{end:?}: angle {:e}", m.angle);
        assert!(
            m.curvature <= 4.0 * d2 / (length * length),
            "{end:?}: curvature mismatch {:e}",
            m.curvature
        );
    }
}

// ---- a general NURBS neighbour: measured and printed, not asserted ----

/// A non-rational bicubic with interior knots in `u` (those of a cubic section)
/// and in `v` (one at `1/2`); the row of control points at `v = 1` is the cubic
/// `top` (so its iso-curve at `v = 1` is `top`), the row at `v = 0` is `bottom`.
/// `W D` is not in the section's space here, so the helper's vectors match the
/// neighbour's only at the Greville sites: that error is what the owner gets.
fn general_neighbour() -> (NurbsCurve, NurbsCurve, NurbsSurface) {
    let top = curve_with_knots(3, 0.0, 1.0, &[0.3, 0.6], 1.0);
    let n_u = top.control_points().len();
    let n_v = 5;
    let mut points = Vec::new();
    let mut bottom = Vec::new();
    for (i, q) in top.control_points().iter().enumerate() {
        for j in 0..n_v {
            let (a, h) = (i as f64, (n_v - 1 - j) as f64);
            let pt = if j == n_v - 1 {
                *q
            } else {
                p(
                    q.x + 0.2 * h * (a + h).cos() / 4.0,
                    q.y + 0.3 * h * (0.7 * a + 1.3 * h).sin() / 4.0,
                    q.z - 0.5 * h,
                )
            };
            if j == 0 {
                bottom.push(pt);
            }
            points.push(pt);
        }
    }
    let surface = NurbsSurface::new(
        KnotVector::new(3, top.knots().as_slice().to_vec()).unwrap(),
        KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0]).unwrap(),
        points,
        vec![1.0; n_u * n_v],
    )
    .unwrap();
    let bottom = spline_curve(3, top.knots().as_slice().to_vec(), bottom, vec![1.0; n_u]);
    (top, bottom, surface)
}

/// One round of knot insertion: the midpoint of every distinct knot span.
fn refined(c: &NurbsCurve) -> NurbsCurve {
    let mut knots: Vec<f64> = c.knots().as_slice().to_vec();
    knots.dedup();
    let mut out = c.clone();
    for w in knots.windows(2) {
        out = out.insert_knot(0.5 * (w[0] + w[1]), 1).unwrap();
    }
    out
}

#[test]
fn on_a_general_nurbs_neighbour_the_mismatches_are_measured_and_printed() {
    let (top, bottom, neighbour) = general_neighbour();
    for end in ENDS {
        // First: the neighbour ends at v = 1 where the loft starts. Last: the
        // neighbour starts at v = 0 where the loft ends. The loft moves along
        // +v in both.
        let (given, v_at, drop) = match end {
            LoftEnd::First => (top.clone(), 1.0, 1.5),
            LoftEnd::Last => (bottom.clone(), 0.0, -1.5),
        };
        let dom = given.domain();
        let path = Line2::new(Point2::new(dom.start(), v_at), Vector2::new(1.0, 0.0), dom).unwrap();
        let mut section = given;
        for rounds in 0..=2 {
            if rounds > 0 {
                section = refined(&section);
            }
            for curvature in [false, true] {
                let helper = end_derivatives_from_surface(
                    end,
                    std::slice::from_ref(&section),
                    &neighbour,
                    &[&path as &dyn Curve2],
                    Vector2::new(0.0, 0.5),
                    curvature,
                    tolerance(),
                )
                .unwrap();
                assert_eq!(helper.second.is_some(), curvature);
                let surface = loft_at(
                    end,
                    section.clone(),
                    moved(&section, 0.0, 0.0, drop),
                    helper,
                );
                let m = measure_end(end, &surface, &neighbour, &path);
                eprintln!(
                    "P4-15b general NURBS neighbour, {end:?}, {rounds} round(s) of knot \
                     insertion ({} control points), curvature {curvature}: gap {:e}, \
                     normal angle {:e} rad, curvature mismatch {:e} 1/mm",
                    section.control_points().len(),
                    m.gap,
                    m.angle,
                    m.curvature
                );
                // Facts, not design bounds: the numbers exist and the section is met.
                assert!(m.angle.is_finite() && m.curvature.is_finite());
                assert!(
                    m.gap <= 1e-12 * SIZE,
                    "{end:?}, {rounds} rounds: the loft meets the section: {:e}",
                    m.gap
                );
            }
        }
    }
}

//! Behavioural tests for `Sphere` as a `Surface`: values, derivatives, the
//! normal and where it is undefined, areas, poles and the seam. The box
//! is in `sphere_box.rs` (part 3); here the box is the whole sphere's.
//!
//! Status: written before `Sphere` exists, against spec G6 sections 5 and 6.
//! The thresholds of the normal (at, one float under, one float over) are in
//! `sphere_normal.rs`; the constructor's are in `sphere_new.rs`.
//!
//! Expected values come from the arithmetic written beside each test. The
//! oracles do not use the parametric formula: the implicit equation, closed
//! forms (areas, hand-worked points), and for the derivatives a phase shift of
//! the angle where the code swaps components. Literals were computed in Python
//! (`fractions` for the exact parts, `math` rounded once for the rest) and
//! are noted where used.
//! Where a test needs the sphere in its own coordinates it takes a point
//! `p` to `(p - origin) . x_axis`, and so on, so that the answer does not
//! depend on the frame.

use crate::{custom_tolerance_cases, range, tilted_frame, world_frame};
use geometry::{
    Frame, GeometryError, NormalScale, ParameterRange, Point3, Sphere, Surface, Vector3,
};
use numeric::Tolerance;
use shape_checks::{
    ROUNDING, assert_near, assert_points_near, check_surface, check_surface_with_band,
};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, FRAC_PI_6, PI, TAU};
use std::sync::Arc;

const FULL: ParameterRange = ParameterRange::FULL_TURN;

fn pole_to_pole() -> ParameterRange {
    range(-FRAC_PI_2, FRAC_PI_2)
}

fn sphere(frame: Frame, radius: f64, u: ParameterRange, v: ParameterRange) -> Sphere {
    Sphere::new(frame, radius, u, v, Tolerance::default()).unwrap()
}

fn with_linear(linear: f64) -> Tolerance {
    Tolerance::new(linear, Tolerance::default().angular()).unwrap()
}

/// `p` in the frame's own coordinates.
fn local(frame: &Frame, p: Point3) -> Vector3 {
    let d = p - frame.origin();
    Vector3::new(
        d.dot(frame.x_axis()),
        d.dot(frame.y_axis()),
        d.dot(frame.z_axis()),
    )
}

/// `n` in the frame's own coordinates.
fn local_direction(frame: &Frame, n: Vector3) -> Vector3 {
    Vector3::new(
        n.dot(frame.x_axis()),
        n.dot(frame.y_axis()),
        n.dot(frame.z_axis()),
    )
}

fn from_origin(p: Point3) -> Vector3 {
    p - Point3::new(0.0, 0.0, 0.0)
}

/// Nine parameters over `domain`, both ends included.
fn grid(domain: ParameterRange) -> Vec<f64> {
    (0..=8)
        .map(|i| (domain.start() + domain.length() * f64::from(i) / 8.0).min(domain.end()))
        .collect()
}

// The contract every surface meets.

#[test]
fn meets_the_surface_contract() {
    // A sample of a full turn misses an extreme by at most about 0.006 R
    // (a quarter-spacing of pi/32 in each angle), and R is 2.
    for frame in [tilted_frame(), world_frame()] {
        let whole = sphere(frame, 2.0, FULL, pole_to_pole());
        check_surface(&whole, 3, 0.02);
    }
}

#[test]
fn meets_the_surface_contract_at_any_size() {
    // `check_surface` insists on a normal wherever |S_u x S_v| > 1e-12, which
    // is R^2 cos v. The sphere has none where R cos v <= 1e-5, so the plain
    // check and the sphere disagree wherever both hold: for R over 59.41 at
    // the float next to the pole, which the check samples (cos v = 2.83e-16
    // there, not the 6.1e-17 of the pole itself), and at the latitude
    // pi/32 from the pole for R under 1.02e-4. A band of the
    // linear tolerance is the sphere's own rule: R^2 cos v <= band * R is
    // R cos v <= band. Sweep R from the smallest a model has, 2e-5, up to 1e9:
    // 28 sizes, a factor sqrt(10) apart, whole sphere and two patches, on the
    // tilted frame (and the world frame). The box of a patch is judged
    // loosely here (2 R): part 3 makes it exact and `sphere_box.rs` holds it
    // to that, so this test says the same before and after.
    let band = Tolerance::default().linear();
    let mut size = 2e-5_f64;
    while size <= 1e9 {
        for frame in [tilted_frame(), world_frame()] {
            let whole = sphere(frame, size, FULL, pole_to_pole());
            check_surface_with_band(&whole, 3, 0.02 * size, band);
            let cap = sphere(frame, size, range(-1.0, 4.0), range(0.9, FRAC_PI_2));
            check_surface_with_band(&cap, 3, 2.0 * size, band);
            let belt = sphere(frame, size, range(0.5, 2.5), range(-0.4, 0.8));
            check_surface_with_band(&belt, 3, 2.0 * size, band);
        }
        size *= 10.0_f64.sqrt();
    }
    // Between the two overlaps the plain check is enough: up to R = 59, where
    // R^2 * 2.83e-16 = 9.86e-13 is still under 1e-12. R = 60 is over it; see
    // the next test.
    for size in [1e-3, 1.0, 59.0] {
        check_surface(
            &sphere(world_frame(), size, FULL, pole_to_pole()),
            3,
            0.02 * size,
        );
    }
}

#[test]
fn the_plain_surface_check_fails_from_r_60_at_the_float_next_to_the_pole() {
    // The upper end of the plain check's range. The check samples
    // (-FRAC_PI_2).next_up() = -1.5707963267948963, where cos v = 2.83e-16
    // (Python `math.cos`). At R = 60, S_u x S_v = 3600 * 2.83e-16 = 1.02e-12,
    // over 1e-12, while R cos v = 1.7e-14 is under the tolerance, so the
    // sphere says undefined and the plain check calls it a fault. At R = 59
    // it is 9.86e-13 and the previous test passes.
    let v = (-FRAC_PI_2).next_up();
    assert!(60.0 * 60.0 * v.cos() > ROUNDING);
    assert!(59.0 * 59.0 * v.cos() <= ROUNDING);
    let s = sphere(world_frame(), 60.0, FULL, pole_to_pole());
    let fault = shape_checks::surface_fault(&s, 3, 1.2);
    assert!(
        fault.as_ref().is_some_and(|f| f.contains("normal")),
        "{fault:?}"
    );
}

#[test]
fn the_plain_surface_check_fails_for_a_very_small_sphere_too() {
    // R = 2e-5: at v = FRAC_PI_2 - pi/32 the ring is 2e-5 * 0.098 = 2e-6, under
    // the tolerance, so the normal is undefined, but S_u x S_v = R^2 cos v =
    // 3.9e-11 is over 1e-12. The plain check calls that a fault; the sphere
    // is following its rule.
    let s = sphere(world_frame(), 2e-5, FULL, pole_to_pole());
    let fault = shape_checks::surface_fault(&s, 3, 4e-7);
    assert!(
        fault.as_ref().is_some_and(|f| f.contains("normal")),
        "{fault:?}"
    );
}

#[test]
fn the_plain_surface_check_fails_for_a_large_sphere_with_a_pole() {
    // The reason for the band: at R = 1e4 the pole's own S_u x S_v is
    // 1e8 * 6.1e-17 = 6.1e-9, over the 1e-12 that check_surface takes as
    // proof that the normal exists, while the sphere's rule says it does
    // not. This is the sphere following its documented rule, not a fault.
    let s = sphere(world_frame(), 1e4, FULL, pole_to_pole());
    let fault = shape_checks::surface_fault(&s, 3, 200.0);
    assert!(
        fault.as_ref().is_some_and(|f| f.contains("normal")),
        "{fault:?}"
    );
}

// What the parameters mean.

#[test]
fn parameters_are_longitude_and_latitude_and_the_normal_points_away_from_the_centre() {
    // R = 2, world frame. At (0, 0): the point (2, 0, 0) on the equator,
    // S_u = R cos v e_t = (0, 2, 0), S_v = R (-sin v e_r + cos v z) = (0, 0, 2),
    // S_uu = -R cos v e_r = (-2, 0, 0), S_uv = -R sin v e_t = 0,
    // S_vv = -R (cos v e_r + sin v z) = (-2, 0, 0).
    let s = sphere(world_frame(), 2.0, FULL, pole_to_pole());
    assert_eq!(s.evaluate(0.0, 0.0), Ok(Point3::new(2.0, 0.0, 0.0)));
    assert_eq!(s.normal(0.0, 0.0), Ok(Vector3::new(1.0, 0.0, 0.0)));
    let d = s.derivatives(0.0, 0.0, 2).unwrap();
    assert_eq!(d.get(1, 0), Some(Vector3::new(0.0, 2.0, 0.0)));
    assert_eq!(d.get(0, 1), Some(Vector3::new(0.0, 0.0, 2.0)));
    assert_eq!(d.get(2, 0), Some(Vector3::new(-2.0, 0.0, 0.0)));
    assert_eq!(d.get(1, 1), Some(Vector3::ZERO));
    assert_eq!(d.get(0, 2), Some(Vector3::new(-2.0, 0.0, 0.0)));
}

#[test]
fn the_values_at_a_point_off_the_axes_match_the_hand_arithmetic() {
    // R = 2 at (u, v) = (pi/2, pi/6): cos v = sqrt 3 / 2, sin v = 1/2, the
    // meridian is the y axis and e_t = (-1, 0, 0).
    //   P = 2 (0, sqrt 3 / 2, 1/2) = (0, sqrt 3, 1)
    //   S_u = R cos v e_t = (-sqrt 3, 0, 0)
    //   S_v = R (-sin v e_r + cos v z) = (0, -1, sqrt 3)
    //   S_u x S_v = (0*sqrt3 - 0*(-1), 0*0 - (-sqrt3)(sqrt3), (-sqrt3)(-1) - 0)
    //             = (0, 3, sqrt 3), of length sqrt 12 = 2 sqrt 3 = R^2 cos v
    //   normal = (0, sqrt 3 / 2, 1/2)
    let s = sphere(world_frame(), 2.0, FULL, pole_to_pole());
    let r3 = 3.0_f64.sqrt();
    let p = s.evaluate(FRAC_PI_2, FRAC_PI_6).unwrap();
    assert_points_near(p, Point3::new(0.0, r3, 1.0), "point");
    let d = s.derivatives(FRAC_PI_2, FRAC_PI_6, 1).unwrap();
    let (su, sv) = (d.get(1, 0).unwrap(), d.get(0, 1).unwrap());
    assert_near(su, Vector3::new(-r3, 0.0, 0.0), ROUNDING, "S_u");
    assert_near(sv, Vector3::new(0.0, -1.0, r3), ROUNDING, "S_v");
    let cross = su.cross(sv);
    assert_near(cross, Vector3::new(0.0, 3.0, r3), ROUNDING, "S_u x S_v");
    assert!((cross.length() - 2.0 * r3).abs() < ROUNDING);
    let n = s.normal(FRAC_PI_2, FRAC_PI_6).unwrap();
    assert_near(n, Vector3::new(0.0, r3 / 2.0, 0.5), ROUNDING, "normal");
}

#[test]
fn the_axes_are_where_the_frame_says() {
    // Longitude counts from the x axis towards the y axis, latitude from the
    // x-y plane towards z.
    let s = sphere(world_frame(), 3.0, FULL, pole_to_pole());
    let at = |u: f64, v: f64| s.evaluate(u, v).unwrap();
    assert_points_near(at(0.0, 0.0), Point3::new(3.0, 0.0, 0.0), "+x");
    assert_points_near(at(FRAC_PI_2, 0.0), Point3::new(0.0, 3.0, 0.0), "+y");
    assert_points_near(at(PI, 0.0), Point3::new(-3.0, 0.0, 0.0), "-x");
    assert_points_near(at(3.0 * FRAC_PI_2, 0.0), Point3::new(0.0, -3.0, 0.0), "-y");
    assert_points_near(at(0.0, FRAC_PI_2), Point3::new(0.0, 0.0, 3.0), "north");
    assert_points_near(at(0.0, -FRAC_PI_2), Point3::new(0.0, 0.0, -3.0), "south");
}

#[test]
fn every_point_is_a_radius_from_the_centre() {
    // The implicit equation |P - C| = R, which shares nothing with the
    // parametric form.
    for frame in [tilted_frame(), world_frame()] {
        for radius in [0.5, 2.0, 1e3] {
            let s = sphere(frame, radius, FULL, pole_to_pole());
            for u in grid(s.u_domain()) {
                for v in grid(s.v_domain()) {
                    let p = s.evaluate(u, v).unwrap();
                    // A distance, so the allowance scales with R: 1e-13 * max(1, R).
                    let gap = (p - frame.origin()).length() - radius;
                    assert!(gap.abs() < 1e-13 * radius.max(1.0), "({u}, {v}): {gap}");
                    // And in the frame's own coordinates: x^2 + y^2 + z^2 = R^2.
                    // An area, so ROUNDING * max(1, R^2) (spec section 5).
                    let q = local(&frame, p);
                    let square = q.dot(q) - radius * radius;
                    assert!(
                        square.abs() < ROUNDING * (radius * radius).max(1.0),
                        "({u}, {v}): {square}"
                    );
                }
            }
        }
    }
}

#[test]
fn away_from_the_poles_the_normal_is_the_unit_vector_from_the_centre() {
    for frame in [tilted_frame(), world_frame()] {
        let s = sphere(frame, 2.5, FULL, pole_to_pole());
        for u in grid(s.u_domain()) {
            for v in grid(s.v_domain()) {
                // A pole has none.
                if s.ring_radius(v).unwrap() < 1e-3 {
                    continue;
                }
                let p = s.evaluate(u, v).unwrap();
                let expected = (p - frame.origin()) * (1.0 / 2.5);
                assert_near(s.normal(u, v).unwrap(), expected, 1e-12, "normal");
            }
        }
    }
}

#[test]
fn the_normal_is_along_the_cross_product_of_the_partials() {
    for frame in [tilted_frame(), world_frame()] {
        let s = sphere(frame, 2.5, FULL, pole_to_pole());
        for u in grid(s.u_domain()) {
            for v in grid(range(-1.4, 1.4)) {
                let d = s.derivatives(u, v, 1).unwrap();
                let cross = d.get(1, 0).unwrap().cross(d.get(0, 1).unwrap());
                let unit = cross * (1.0 / cross.length());
                assert_near(s.normal(u, v).unwrap(), unit, 1e-12, "S_u x S_v");
            }
        }
    }
}

// The derivatives, against a formula that does not share the code's tricks:
// the code swaps components to differentiate, this adds a phase to the angle.

#[test]
fn derivatives_follow_the_closed_form_to_any_order() {
    // S_ij = R (c_j(v) * radial^(i)(u) + [i = 0] * s_j(v) * z), where
    // c_j and s_j are the j-th derivatives of cos and sin, cos(v + j pi/2)
    // and sin(v + j pi/2), and radial^(i) is the same in u.
    let radius = 2.0;
    for frame in [tilted_frame(), world_frame()] {
        let s = sphere(frame, radius, FULL, pole_to_pole());
        for (u, v) in [(0.3, 0.2), (2.0, -1.1), (5.0, 1.4), (0.0, FRAC_PI_2)] {
            let d = s.derivatives(u, v, 6).unwrap();
            for i in 0..=6_usize {
                for j in 0..=(6 - i) {
                    if i + j == 0 {
                        continue;
                    }
                    let (a, b) = (v + j as f64 * FRAC_PI_2, u + i as f64 * FRAC_PI_2);
                    let (cj, sj) = (a.cos(), a.sin());
                    let (px, py) = (b.cos(), b.sin());
                    let z = if i == 0 { radius * sj } else { 0.0 };
                    // In the frame's coordinates, so the frame drops out.
                    let expected = Vector3::new(radius * cj * px, radius * cj * py, z);
                    let got = local_direction(&frame, d.get(i, j).unwrap());
                    // Relative to the size of every derivative of a sphere, R.
                    assert_near(
                        got,
                        expected,
                        1e-12 * radius,
                        &format!("S_{i}{j} at ({u}, {v})"),
                    );
                }
            }
        }
    }
}

#[test]
fn derivatives_have_every_partial_up_to_the_order_and_no_more() {
    let s = sphere(world_frame(), 2.0, FULL, pole_to_pole());
    let d = s.derivatives(0.3, 0.2, 16).unwrap();
    assert!(d.get(8, 8).is_some());
    assert!(d.get(0, 16).is_some());
    assert_eq!(
        s.derivatives(0.3, 0.2, 17).err(),
        Some(GeometryError::UnsupportedDerivativeOrder {
            requested: 17,
            max: 16
        })
    );
    // Order 0 is the point.
    let d = s.derivatives(0.3, 0.2, 0).unwrap();
    assert_eq!(Some(d.point()), s.evaluate(0.3, 0.2).ok());
    assert_eq!(d.get(1, 0), None);
}

// Poles and the seam.

#[test]
fn at_a_pole_every_longitude_is_the_same_point() {
    // The pole is at FRAC_PI_2, and cos(FRAC_PI_2) = 6.1e-17, so the points
    // agree to R * 6.1e-17 and the rounding of the sum with the origin, far
    // under the tolerance.
    for frame in [tilted_frame(), world_frame()] {
        let s = sphere(frame, 2.0, FULL, pole_to_pole());
        for (v, sign) in [(FRAC_PI_2, 1.0), (-FRAC_PI_2, -1.0)] {
            let pole = frame.origin() + frame.z_axis() * (2.0 * sign);
            for u in grid(FULL) {
                let gap = s.evaluate(u, v).unwrap() - pole;
                assert!(gap.length() < 1e-13, "({u}, {v}): {gap:?}");
            }
        }
    }
}

#[test]
fn a_pole_has_a_point_and_derivatives_but_no_normal() {
    let s = sphere(world_frame(), 2.0, FULL, pole_to_pole());
    for v in [FRAC_PI_2, -FRAC_PI_2] {
        for u in [0.0, 1.0, TAU] {
            // S_u = R cos v e_t is 1.2e-16 long, not 0, and still has no
            // normal by the rule: R cos v <= tolerance.
            let su = s.derivatives(u, v, 1).unwrap().get(1, 0).unwrap();
            assert!(su.length() < 1e-15);
            assert_eq!(s.normal(u, v), Err(GeometryError::UndefinedNormal { u, v }));
        }
    }
}

#[test]
fn the_sides_of_the_seam_are_one_meridian() {
    for frame in [tilted_frame(), world_frame()] {
        let s = sphere(frame, 2.0, FULL, pole_to_pole());
        for v in grid(s.v_domain()) {
            let gap = s.evaluate(0.0, v).unwrap() - s.evaluate(TAU, v).unwrap();
            // sin(TAU) = -2.4e-16, so the gap is R times that, and then the
            // rounding of a sum with an origin of size 30, 3.6e-15 a float.
            assert!(gap.length() < 1e-13, "{v}: {gap:?}");
            if s.ring_radius(v).unwrap() > 1e-3 {
                let (a, b) = (s.normal(0.0, v).unwrap(), s.normal(TAU, v).unwrap());
                assert_near(a, b, 1e-14, "normal");
            }
        }
    }
}

#[test]
fn sides_of_the_seam_coincide_at_the_largest_supported_size() {
    let t = Tolerance::default();
    for start in [0.0, 1.0] {
        let s = sphere(
            tilted_frame(),
            5e5,
            range(start, start + TAU),
            range(-1.0, 1.0),
        );
        let end = s.u_domain().end();
        for v in [-1.0, 0.0, 1.0] {
            let gap = s.evaluate(start, v).unwrap() - s.evaluate(end, v).unwrap();
            // Within rounding as the spec states it, 1e-13 * max(1, R) = 5e-8:
            // `end` is `start + TAU` rounded (under 1e-15 rad off, so under
            // 1e-9 here) and each point rounds by a few 1e-10 (a float at 5e5 is
            // 1.2e-10).
            assert!(gap.length() < 1e-13 * 5e5, "{start} {v}: {gap:?}");
            // And a hundredth of the tolerance, the guard band.
            assert!(t.is_zero(gap.length() * 100.0), "outside the guard band");
        }
    }
}

// The domains.

#[test]
fn a_sphere_has_no_breaks() {
    // Smooth everywhere in its domain: the trait defaults, none (spec 2.3).
    let s = sphere(tilted_frame(), 2.0, range(-1.0, 4.0), range(-1.2, 0.7));
    assert_eq!(s.u_breaks(), Vec::<f64>::new());
    assert_eq!(s.v_breaks(), Vec::<f64>::new());
}

#[test]
fn domains_are_those_given() {
    let (u, v) = (range(0.5, 2.0), range(-0.25, 1.0));
    let s = sphere(world_frame(), 1.0, u, v);
    assert_eq!((s.u_domain(), s.v_domain()), (u, v));
}

#[test]
fn parameters_outside_the_domains_are_refused_and_the_first_is_reported() {
    let (u, v) = (range(0.5, 2.0), range(-0.25, 1.0));
    let s = sphere(world_frame(), 1.0, u, v);
    let u_error = |parameter: f64| {
        Err(GeometryError::ParameterOutOfDomain {
            parameter,
            domain: u,
        })
    };
    let v_error = |parameter: f64| {
        Err(GeometryError::ParameterOutOfDomain {
            parameter,
            domain: v,
        })
    };
    assert_eq!(
        s.evaluate(0.5_f64.next_down(), 0.0),
        u_error(0.5_f64.next_down())
    );
    assert_eq!(
        s.evaluate(1.0, 1.0_f64.next_up()),
        v_error(1.0_f64.next_up())
    );
    // Both wrong: the longitude is reported.
    assert_eq!(s.evaluate(3.0, 3.0), u_error(3.0));
    assert_eq!(s.normal(3.0, 3.0).err(), u_error(3.0).err());
    assert_eq!(s.derivatives(3.0, 3.0, 2).err(), u_error(3.0).err());
    // Both ends are in.
    assert!(s.evaluate(0.5, -0.25).is_ok());
    assert!(s.evaluate(2.0, 1.0).is_ok());
}

#[test]
fn the_normal_is_refused_outside_the_domain_before_the_pole_is_looked_at() {
    // v in [0, FRAC_PI_2]: just past the pole is out of the domain, which
    // is a different error from `UndefinedNormal` at the pole itself.
    let s = sphere(world_frame(), 1.0, FULL, range(0.0, FRAC_PI_2));
    let past = FRAC_PI_2.next_up();
    assert_eq!(
        s.normal(0.0, past),
        Err(GeometryError::ParameterOutOfDomain {
            parameter: past,
            domain: range(0.0, FRAC_PI_2)
        })
    );
    assert_eq!(
        s.normal(0.0, FRAC_PI_2),
        Err(GeometryError::UndefinedNormal {
            u: 0.0,
            v: FRAC_PI_2
        })
    );
}

#[test]
fn the_normal_agrees_with_the_shared_rule_away_from_its_boundary() {
    // `checked_normal` with the largest ring on the face as the size L is the
    // same rule. |S_u x S_v| = R^2 cos v, max|S_u| = w (the largest ring
    // radius on the face), max|S_v| = R, L = w:
    //   |S_u x S_v| * L <= tol * max|S_u| * max|S_v|
    //   R^2 cos v * w   <= tol * w * R   <=>   R cos v <= tol.
    // The two round differently at the boundary itself, so each case is 3x
    // over or 2x under.
    let radius = 4.0;
    let linear = Tolerance::default().linear();
    // The face reaches the equator (w = R), or it does not (w = R cos 1.0).
    for (domain, nearest) in [
        (range(0.0, FRAC_PI_2), 0.0_f64),
        (range(1.0, FRAC_PI_2), 1.0),
    ] {
        let s = sphere(world_frame(), radius, FULL, domain);
        let w = radius * nearest.cos();
        let scale = NormalScale::new(w, w, radius).unwrap();
        // cos(pi/2 - d) = sin d, so d = ring / R puts the ring radius near
        // `ring` (R sin(ring / R); 0.9896 for ring 1). The three points are
        // the spec's: 3 tol, 0.5 tol and 1. Rings above R cos 1.0 = 2.16 are
        // outside the second face; 1 is inside both.
        for (ring, defined) in [(3.0 * linear, true), (0.5 * linear, false), (1.0, true)] {
            let v = FRAC_PI_2 - ring / radius;
            if v < domain.start() {
                continue;
            }
            let own = s.normal(1.0, v);
            let shared = s.checked_normal(1.0, v, &scale, linear);
            assert_eq!(own.is_ok(), defined, "own, {domain:?} ring {ring}: {own:?}");
            assert_eq!(
                shared.is_ok(),
                defined,
                "shared, {domain:?} ring {ring}: {shared:?}"
            );
            if defined {
                assert_near(own.unwrap(), shared.unwrap(), 1e-9, "same normal");
            }
        }
    }
}

// Symmetry and monotonicity of the threshold.

#[test]
fn the_two_hemispheres_are_mirror_images_and_the_rule_is_the_same_in_both() {
    let whole = |frame| sphere(frame, 2.0, FULL, pole_to_pole());
    for frame in [tilted_frame(), world_frame()] {
        let s = whole(frame);
        for v in grid(range(0.0, FRAC_PI_2)) {
            // The ring is cos(v) times R in both: bit for bit, cos being even.
            assert_eq!(
                s.ring_radius(v).unwrap().to_bits(),
                s.ring_radius(-v).unwrap().to_bits(),
                "{v}"
            );
            for u in grid(range(0.0, PI)) {
                // North and south: the same longitude and ring, z negated.
                let (n, m) = (
                    local(&frame, s.evaluate(u, v).unwrap()),
                    local(&frame, s.evaluate(u, -v).unwrap()),
                );
                assert!(
                    (n.x - m.x).abs() < 1e-13 && (n.y - m.y).abs() < 1e-13,
                    "({u}, {v})"
                );
                assert!((n.z + m.z).abs() < 1e-13, "({u}, {v})");
                // Half a turn round: x and y negated, z the same.
                let h = local(&frame, s.evaluate(u + PI, v).unwrap());
                assert!(
                    (n.x + h.x).abs() < 1e-13 && (n.y + h.y).abs() < 1e-13,
                    "({u}, {v})"
                );
                assert!((n.z - h.z).abs() < 1e-13, "({u}, {v})");
            }
            assert_eq!(
                s.normal(0.3, v).is_ok(),
                s.normal(0.3, -v).is_ok(),
                "the rule at {v}"
            );
        }
    }
}

// Areas, against the closed form of a band between two latitudes:
// turn * R^2 * (sin v1 - sin v0).

/// The area as a sum of |S_u x S_v| (Simpson in each parameter), from the
/// derivatives alone.
fn area(s: &Sphere) -> f64 {
    let (u, v) = (s.u_domain(), s.v_domain());
    let (nu, nv) = (4_usize, 1000_usize);
    let weight = |k: usize, n: usize| {
        if k == 0 || k == n {
            1.0
        } else if k % 2 == 1 {
            4.0
        } else {
            2.0
        }
    };
    let mut total = 0.0;
    for i in 0..=nu {
        let uu = (u.start() + u.length() * i as f64 / nu as f64).min(u.end());
        for j in 0..=nv {
            let vv = (v.start() + v.length() * j as f64 / nv as f64).min(v.end());
            let d = s.derivatives(uu, vv, 1).unwrap();
            let cross = d.get(1, 0).unwrap().cross(d.get(0, 1).unwrap());
            total += weight(i, nu) * weight(j, nv) * cross.length();
        }
    }
    total * (u.length() / nu as f64 / 3.0) * (v.length() / nv as f64 / 3.0)
}

#[test]
fn the_area_of_a_band_between_two_latitudes_is_two_pi_r_squared_times_the_difference_in_height() {
    // The expected values are exact multiples of pi (oracle, in fractions),
    // except the last, pi (sqrt 3 - 1), which the oracle rounds once.
    // radius, longitude, latitude, area
    //   whole sphere, R = 2:  2 pi 4 (1 - -1)           = 16 pi
    //   whole sphere, R = 3:  2 pi 9 (1 - -1)           = 36 pi
    //   hemisphere, R = 2:    2 pi 4 (1 - 0)            = 8 pi
    //   belt |v| <= pi/6:     2 pi 4 (1/2 - -1/2)       = 8 pi
    //   octant, R = 2:        (pi/2) 4 (1 - 0)          = 2 pi
    //   band pi/6..pi/3:      2 pi (sqrt 3/2 - 1/2)     = pi (sqrt 3 - 1)
    let cases = [
        (2.0, FULL, pole_to_pole(), 16.0 * PI),
        (3.0, FULL, pole_to_pole(), 36.0 * PI),
        (2.0, FULL, range(0.0, FRAC_PI_2), 8.0 * PI),
        (2.0, FULL, range(-FRAC_PI_6, FRAC_PI_6), 8.0 * PI),
        (2.0, range(0.0, FRAC_PI_2), range(0.0, FRAC_PI_2), 2.0 * PI),
        (
            1.0,
            FULL,
            range(FRAC_PI_6, FRAC_PI_3),
            PI * (3.0_f64.sqrt() - 1.0),
        ),
    ];
    for (radius, u, v, expected) in cases {
        let s = sphere(world_frame(), radius, u, v);
        let got = area(&s);
        assert!(
            (got - expected).abs() < 1e-9 * expected,
            "R {radius} {u:?} {v:?}: {got} vs {expected}"
        );
    }
}

// Sizes.

#[test]
fn a_point_too_large_for_f64_overflows() {
    // A centre at x = 1.7e308 and R = 1e308: the point at longitude 0 is at
    // 2.7e308, which does not fit; the one at pi is at 0.7e308, which does.
    let frame = Frame::new(
        Point3::new(1.7e308, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        Tolerance::default(),
    )
    .unwrap();
    let s = sphere(frame, 1e308, range(0.0, PI), range(0.0, 0.5));
    assert_eq!(s.evaluate(0.0, 0.0), Err(GeometryError::Overflow));
    assert_eq!(
        s.derivatives(0.0, 0.0, 1).err(),
        Some(GeometryError::Overflow)
    );
    // The box reaches the same 2.7e308 (at the first point of the patch, and
    // as the whole sphere's box alike).
    assert_eq!(s.bounding_box().err(), Some(GeometryError::Overflow));
    let far = s.evaluate(PI, 0.0).unwrap();
    assert!((far.x / 1e308 - 0.7).abs() < 1e-15);
}

// The sphere as a shared shape.

#[test]
fn is_a_shared_trait_object() {
    let s: Arc<dyn Surface + Send + Sync> =
        Arc::new(sphere(tilted_frame(), 2.0, FULL, pole_to_pole()));
    let again = s.as_any().downcast_ref::<Sphere>().unwrap();
    assert_eq!(again.radius(), 2.0);
    assert_eq!(s.u_domain(), FULL);
    // Through the trait object only.
    assert_eq!(
        from_origin(s.evaluate(0.0, 0.0).unwrap()),
        from_origin(again.evaluate(0.0, 0.0).unwrap())
    );
}

#[test]
fn the_normal_is_parallel_to_the_cross_product_and_points_outward() {
    // Outward: the dot product with S_u x S_v is positive (it is R^2 cos v
    // times the unit normal, and cos v > 0 inside the domain), and the
    // cross product of the two is zero to rounding (parallel).
    for frame in [tilted_frame(), world_frame()] {
        let s = sphere(frame, 3.0, FULL, range(-1.4, 1.4));
        for u in grid(s.u_domain()) {
            for v in grid(s.v_domain()) {
                let d = s.derivatives(u, v, 1).unwrap();
                let cross = d.get(1, 0).unwrap().cross(d.get(0, 1).unwrap());
                let n = s.normal(u, v).unwrap();
                assert!(n.dot(cross) > 0.0, "({u}, {v})");
                // |n x cross| = |cross| sin(angle): a rounding at |cross| ~ R^2.
                assert!(n.cross(cross).length() < 1e-12 * 9.0, "({u}, {v})");
                // The size: R^2 cos v, an oracle that uses no derivative.
                let size = 9.0 * v.cos();
                assert!((cross.length() - size).abs() < 1e-12 * 9.0, "({u}, {v})");
            }
        }
    }
}

#[test]
fn the_box_of_the_whole_sphere_is_the_centre_plus_and_minus_the_radius() {
    // Part 2 returns this for every sphere; it is exact for the whole one,
    // so it stays true when part 3 makes the box of a patch tighter.
    let f = tilted_frame();
    let b = sphere(f, 2.0, FULL, pole_to_pole()).bounding_box().unwrap();
    assert_points_near(b.min(), Point3::new(8.0, -22.0, 28.0), "min");
    assert_points_near(b.max(), Point3::new(12.0, -18.0, 32.0), "max");
    let b = sphere(world_frame(), 0.5, FULL, pole_to_pole())
        .bounding_box()
        .unwrap();
    assert_points_near(b.min(), Point3::new(-0.5, -0.5, -0.5), "min");
    assert_points_near(b.max(), Point3::new(0.5, 0.5, 0.5), "max");
}

// What the constructor's tolerance does to the surface, and what a sphere is
// as a value.

#[test]
fn the_tolerance_the_sphere_is_built_with_is_the_one_it_uses() {
    // Each case is a radius on the other side of its tolerance than of the
    // default, so a constructor that ignored its argument would be wrong.
    // A full turn, v in [-1, 1]: holds the equator, arcs long enough.
    for (extent, tolerance, long_enough) in custom_tolerance_cases() {
        let built = Sphere::new(world_frame(), extent, FULL, range(-1.0, 1.0), tolerance);
        if long_enough {
            let s = built.unwrap();
            // And it has a normal at the equator, where the ring is 1e-7,
            // over 1e-9 (the default 1e-5 would have refused the sphere).
            assert!(s.normal(0.3, 0.0).is_ok());
            assert_eq!(s.radius(), extent);
        } else {
            assert_eq!(
                built.err(),
                Some(GeometryError::ExtentBelowTolerance { extent })
            );
        }
    }
    // The normal rule uses the same tolerance: at linear 0.4 and R = 0.5 the
    // equator (ring 0.5) has a normal and v = 1.4 (ring 0.5 cos 1.4 = 0.085,
    // under 0.4) has none; at 1e-5 it has.
    let s = Sphere::new(world_frame(), 0.5, FULL, range(-1.5, 1.5), with_linear(0.4)).unwrap();
    assert!(s.normal(0.0, 0.0).is_ok());
    assert!(s.normal(0.0, 1.4).is_err());
    let loose = Sphere::new(
        world_frame(),
        0.5,
        FULL,
        range(-1.5, 1.5),
        with_linear(1e-5),
    )
    .unwrap();
    assert!(loose.normal(0.0, 1.4).is_ok());
}

#[test]
fn a_sphere_is_a_small_value_that_can_be_shared_between_threads() {
    fn copy_send_sync<T: Copy + Send + Sync + 'static>() {}
    copy_send_sync::<Sphere>();
    let s = sphere(tilted_frame(), 2.0, FULL, pole_to_pole());
    let copy = s;
    assert_eq!(s, copy);
}

#[test]
fn two_spheres_that_differ_only_in_tolerance_are_not_equal() {
    let (u, v) = (range(0.5, 2.0), range(-0.25, 1.0));
    let a = Sphere::new(world_frame(), 1.0, u, v, Tolerance::default()).unwrap();
    let same = Sphere::new(world_frame(), 1.0, u, v, Tolerance::default()).unwrap();
    let b = Sphere::new(world_frame(), 1.0, u, v, with_linear(1e-4)).unwrap();
    assert_eq!(a, same);
    assert_ne!(a, b);
    // And differing in what they have always differed in.
    let c = Sphere::new(world_frame(), 1.5, u, v, Tolerance::default()).unwrap();
    assert_ne!(a, c);
}

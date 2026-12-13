//! Behavioural tests for the box of a `Sphere`, and for the contract on parts
//! of one, which needs a box that is tight.
//!
//! Status: written before the exact box exists (spec G6 section 4, part 3),
//! against sections 5 and 6.
//!
//! Part 3 changes only `sphere.rs` and the docs. The circle, ellipse,
//! cylinder and cone tests (`circle.rs`, `ellipse.rs`, `cylinder.rs` and
//! `cone.rs` in this directory) must pass unchanged: nothing here edits them,
//! and no helper they use is touched.
//!
//! Expected values were worked out outside the crate, in Python, from the
//! spec's candidate search, and checked there against a sampling of the
//! point function (400 x 400 for the parts below; each literal agrees with it
//! to the sampling error, 1e-6 or better, and with the analytic search to
//! 1e-14). The box code works in `f64`, so the comparison is within
//! `shape_checks::ROUNDING` (1e-12). The sampling test below,
//! `the_box_is_that_of_the_points`, uses 61 x 61 points, as spec section 5.

use crate::{range, tilted_frame, world_frame};
use geometry::{Frame, GeometryError, ParameterRange, Point3, Sphere, Surface, Vector3};
use numeric::Tolerance;
use shape_checks::{assert_points_near, check_surface};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, FRAC_PI_4, FRAC_PI_6, PI, SQRT_2, TAU};

const FULL: ParameterRange = ParameterRange::FULL_TURN;

fn pole_to_pole() -> ParameterRange {
    range(-FRAC_PI_2, FRAC_PI_2)
}

fn sphere(frame: Frame, radius: f64, u: ParameterRange, v: ParameterRange) -> Sphere {
    Sphere::new(frame, radius, u, v, Tolerance::default()).unwrap()
}

/// A frame whose axes point mostly the other way from the model's, so that
/// on some model axis both the sphere's z component and its longitude term
/// are negative.
fn flipped_frame() -> Frame {
    Frame::new(
        Point3::new(-5.0, 7.0, 2.0),
        Vector3::new(-1.0, -2.0, -3.0),
        Vector3::new(-1.0, 0.3, 0.2),
        Tolerance::default(),
    )
    .unwrap()
}

// The contract, on parts of a sphere, where the box has to be tight.

#[test]
fn meets_the_surface_contract_on_a_part() {
    // A sample of a full turn misses an extreme by at most about 0.006 R, and
    // R is 2.
    for frame in [tilted_frame(), world_frame(), flipped_frame()] {
        let part = sphere(frame, 2.0, range(-4.0, -1.0), range(-0.5, 1.2));
        check_surface(&part, 3, 0.02);
    }
}

#[test]
fn meets_the_surface_contract_for_caps_and_belts() {
    for frame in [tilted_frame(), world_frame(), flipped_frame()] {
        for v in [
            range(0.0, FRAC_PI_2),
            range(-FRAC_PI_2, 0.0),
            range(1.0, FRAC_PI_2),
            range(-FRAC_PI_2, -1.0),
            range(-0.3, 0.3),
        ] {
            check_surface(&sphere(frame, 2.0, FULL, v), 3, 0.02);
            check_surface(&sphere(frame, 2.0, range(0.2, 2.5), v), 3, 0.02);
        }
    }
}

// The box.

#[test]
fn box_is_exact() {
    let assert_box = |s: &Sphere, min: [f64; 3], max: [f64; 3]| {
        let b = s.bounding_box().unwrap();
        assert_points_near(b.min(), Point3::new(min[0], min[1], min[2]), "min");
        assert_points_near(b.max(), Point3::new(max[0], max[1], max[2]), "max");
    };
    let w = world_frame();
    let r3 = 3.0_f64.sqrt();
    // All of it: a cube of side 2R.
    assert_box(
        &sphere(w, 2.0, FULL, pole_to_pole()),
        [-2.0, -2.0, -2.0],
        [2.0, 2.0, 2.0],
    );
    // The northern hemisphere: the equator's x and y, and z from 0 to R.
    assert_box(
        &sphere(w, 2.0, FULL, range(0.0, FRAC_PI_2)),
        [-2.0, -2.0, 0.0],
        [2.0, 2.0, 2.0],
    );
    // One octant: all three coordinates from 0 to R.
    assert_box(
        &sphere(w, 2.0, range(0.0, FRAC_PI_2), range(0.0, FRAC_PI_2)),
        [0.0, 0.0, 0.0],
        [2.0, 2.0, 2.0],
    );
    // A band between latitudes pi/6 and pi/3 and longitudes +-pi/4:
    //   z in [2 sin(pi/6), 2 sin(pi/3)] = [1, sqrt 3]
    //   x = 2 cos v cos u: least at v = pi/3, u = +-pi/4: 2 (1/2)(sqrt2/2),
    //   greatest at v = pi/6, u = 0: sqrt 3
    //   y = 2 cos v sin u: +- 2 (sqrt 3/2)(sqrt2/2) = +-1.224744871391589
    let half_sqrt2 = SQRT_2 / 2.0;
    assert_box(
        &sphere(
            w,
            2.0,
            range(-FRAC_PI_4, FRAC_PI_4),
            range(FRAC_PI_6, FRAC_PI_3),
        ),
        [half_sqrt2, -r3 * half_sqrt2, 1.0],
        [r3, r3 * half_sqrt2, r3],
    );
    // A band across the equator, u in [pi/4, 3 pi/4], v in [-pi/3, pi/6]:
    //   x = 2 cos v cos u: cos v is largest at the equator and cos u runs
    //   from sqrt2/2 down to -sqrt2/2, so x is in [-sqrt 2, sqrt 2]
    //   y = 2 cos v sin u: greatest at the equator, u = pi/2, which is 2;
    //   least at v = -pi/3 and u = pi/4 or 3 pi/4: 2 (1/2)(sqrt2/2) = sqrt2/2
    //   z in [2 sin(-pi/3), 2 sin(pi/6)] = [-sqrt 3, 1]
    assert_box(
        &sphere(
            w,
            2.0,
            range(FRAC_PI_4, 3.0 * FRAC_PI_4),
            range(-FRAC_PI_3, FRAC_PI_6),
        ),
        [-SQRT_2, half_sqrt2, -r3],
        [SQRT_2, 2.0, 1.0],
    );
}

#[test]
fn box_of_a_tilted_sphere_is_exact() {
    // The frame is at (10, -20, 30) with z along (1, 2, 3). Whole: the
    // origin plus and minus R on every axis, whatever the tilt. The parts are
    // worked out as the header of this file says.
    let f = tilted_frame();
    let whole = sphere(f, 2.0, FULL, pole_to_pole());
    let b = whole.bounding_box().unwrap();
    assert_points_near(b.min(), Point3::new(8.0, -22.0, 28.0), "min");
    assert_points_near(b.max(), Point3::new(12.0, -18.0, 32.0), "max");

    let part = sphere(f, 2.0, range(0.5, 2.5), range(-0.4, 1.0));
    let b = part.bounding_box().unwrap();
    let (min, max) = (b.min(), b.max());
    assert_points_near(
        min,
        Point3::new(8.366091084413911, -19.921134734091034, 28.274662970292454),
        "min",
    );
    assert_points_near(
        max,
        Point3::new(11.773774425032105, -18.0, 31.18313853616867),
        "max",
    );

    // (oracle: tilted part, u in [0.5, 2.5], v in [-0.4, 1.0], R = 2.)

    // A cap that holds a pole, off the pole's axis. (oracle)
    let cap = sphere(f, 2.0, FULL, range(1.0, FRAC_PI_2));
    let b = cap.bounding_box().unwrap();
    assert_points_near(
        b.min(),
        Point3::new(9.408488501826602, -20.013707263556057, 30.70357070893523),
        "min",
    );
    assert_points_near(
        b.max(),
        Point3::new(11.491081819905515, -18.18715209297971, 31.995140256261116),
        "max",
    );
}

#[test]
fn box_in_a_frame_turned_the_other_way_is_exact() {
    // `flipped_frame`: z along (-1, -2, -3). Values from the oracle.
    // A part, u in [-4, -1] and v in [-0.5, 1.2]: on x the longitude term and
    // the z term both lean negative, so the minimum is at an end of u and the
    // latitude where the two balance.
    let part = sphere(flipped_frame(), 2.0, range(-4.0, -1.0), range(-0.5, 1.2));
    let b = part.bounding_box().unwrap();
    assert_points_near(
        b.min(),
        Point3::new(-6.3541636283779885, 5.0, 0.07229588005081063),
        "min",
    );
    assert_points_near(
        b.max(),
        Point3::new(-3.0, 8.289251277232053, 3.817702974135698),
        "max",
    );
    // A southern belt, whole turn, v in [-1.2, -0.3].
    let belt = sphere(flipped_frame(), 2.0, FULL, range(-1.2, -0.3));
    let b = belt.bounding_box().unwrap();
    assert_points_near(
        b.min(),
        Point3::new(-6.683208356453953, 5.701110992806285, 1.3320410813111554),
        "min",
    );
    assert_points_near(b.max(), Point3::new(-3.0008672537759438, 9.0, 4.0), "max");
}

#[test]
fn the_box_is_that_of_the_points() {
    // For 480 domains: every sampled point lies in the box, and the box is
    // no looser than the sampling can show. 61 x 61 points (60 steps a side,
    // each at most TAU / 60 = 0.105 rad) leave an extreme out by at most
    // R (1 - cos 0.053) = 0.0014 R, so 0.01 at R = 2 is generous.
    let radius = 2.0;
    let v_ranges = [
        range(-FRAC_PI_2, FRAC_PI_2),
        range(0.0, FRAC_PI_2),
        range(-FRAC_PI_2, 0.0),
        range(0.3, 1.2),
        range(-1.2, -0.3),
        range(-0.5, 0.9),
        range(1.0, FRAC_PI_2),
        range(-FRAC_PI_2, -1.0),
    ];
    for frame in [tilted_frame(), world_frame(), flipped_frame()] {
        for k in -2..=2 {
            let start = f64::from(k) * 0.37;
            for length in [0.5, 2.0, PI, TAU] {
                for v in v_ranges {
                    let u = range(start, start + length);
                    let s = sphere(frame, radius, u, v);
                    let b = s.bounding_box().unwrap();
                    // Never bigger than the whole sphere's box, the origin
                    // plus and minus R (to rounding).
                    let o = frame.origin();
                    for (low, high, c) in [
                        (b.min().x, b.max().x, o.x),
                        (b.min().y, b.max().y, o.y),
                        (b.min().z, b.max().z, o.z),
                    ] {
                        assert!(c - radius - 1e-12 <= low && high <= c + radius + 1e-12);
                    }
                    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
                    for i in 0..=60 {
                        let uu = (u.start() + u.length() * f64::from(i) / 60.0).min(u.end());
                        for j in 0..=60 {
                            let vv = (v.start() + v.length() * f64::from(j) / 60.0).min(v.end());
                            let p = s.evaluate(uu, vv).unwrap();
                            assert!(
                                b.min().x - 1e-12 <= p.x && p.x <= b.max().x + 1e-12,
                                "x {p:?} outside {b:?}: {u:?} {v:?}"
                            );
                            assert!(b.min().y - 1e-12 <= p.y && p.y <= b.max().y + 1e-12);
                            assert!(b.min().z - 1e-12 <= p.z && p.z <= b.max().z + 1e-12);
                            for (n, c) in [p.x, p.y, p.z].into_iter().enumerate() {
                                lo[n] = lo[n].min(c);
                                hi[n] = hi[n].max(c);
                            }
                        }
                    }
                    for (n, (bl, bh)) in [
                        (b.min().x, b.max().x),
                        (b.min().y, b.max().y),
                        (b.min().z, b.max().z),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        assert!(lo[n] - bl < 0.01, "loose min {n}: {b:?} {u:?} {v:?}");
                        assert!(bh - hi[n] < 0.01, "loose max {n}: {b:?} {u:?} {v:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_box_of_a_cap_at_a_pole_reaches_the_pole() {
    // v in [1.25, FRAC_PI_2], R = 2, whole turn: z from 2 sin 1.25 =
    // 1.8979692387111724 to 2, x and y at +- 2 cos 1.25 =
    // +- 0.6306447247905373 (all oracle).
    let s = sphere(world_frame(), 2.0, FULL, range(1.25, FRAC_PI_2));
    let b = s.bounding_box().unwrap();
    let ring = 2.0 * 1.25_f64.cos();
    assert!((ring - 0.6306447247905373).abs() < 1e-15);
    assert!((2.0 * 1.25_f64.sin() - 1.8979692387111724).abs() < 1e-15);
    assert_points_near(
        b.min(),
        Point3::new(-ring, -ring, 2.0 * 1.25_f64.sin()),
        "min",
    );
    assert_points_near(b.max(), Point3::new(ring, ring, 2.0), "max");
}

#[test]
fn the_box_of_a_sphere_too_large_for_f64_overflows() {
    // A centre at x = 1.7e308 and R = 1e308: the box reaches 2.7e308.
    let frame = Frame::new(
        Point3::new(1.7e308, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        Tolerance::default(),
    )
    .unwrap();
    let s = sphere(frame, 1e308, range(0.0, PI), range(0.0, 0.5));
    assert_eq!(s.bounding_box().err(), Some(GeometryError::Overflow));
    // The same sphere at the origin fits: its box is +- 1e308.
    let at_origin = sphere(world_frame(), 1e308, FULL, pole_to_pole());
    let b = at_origin.bounding_box().unwrap();
    assert_eq!((b.min().x, b.max().x), (-1e308, 1e308));
    assert_eq!((b.min().z, b.max().z), (-1e308, 1e308));
}

#[test]
fn a_face_holding_the_equator_reaches_the_radius_though_both_rims_are_smaller() {
    // This is what rejects the box of the two rim circles: with v in
    // [-0.5, 0.5] each rim has radius 2 cos 0.5 = 1.7551651237807455, and the
    // belt between them reaches 2 at the equator.
    let r = 2.0;
    let s = sphere(world_frame(), r, FULL, range(-0.5, 0.5));
    let b = s.bounding_box().unwrap();
    let z = 2.0 * 0.5_f64.sin();
    assert_points_near(b.min(), Point3::new(-r, -r, -z), "min");
    assert_points_near(b.max(), Point3::new(r, r, z), "max");
    // A part of the turn: u in [-0.3, 0.3] and v in [-0.4, 0.4]. x is largest
    // at (0, 0), which is 2, and least at the corners, 2 cos 0.4 cos 0.3 =
    // 1.759846352562514 (Python, rounded once). y is +- 2 cos 0 sin 0.3 at the
    // equator, the largest, and z is +- 2 sin 0.4 = 0.778836684617301.
    let part = sphere(world_frame(), r, range(-0.3, 0.3), range(-0.4, 0.4));
    let b = part.bounding_box().unwrap();
    let y = 2.0 * 0.3_f64.sin();
    assert_points_near(
        b.min(),
        Point3::new(1.759846352562514, -y, -0.778836684617301),
        "min",
    );
    assert_points_near(b.max(), Point3::new(2.0, y, 0.778836684617301), "max");
}

#[test]
fn domains_ending_exactly_at_an_extreme_angle_have_the_extreme_in_the_box() {
    let w = world_frame();
    let r3 = 3.0_f64.sqrt();
    // u ends at 0 and pi/2, v ends at 0 and pi/3: the extremes of x, y, z are
    // each reached at an end of a domain.
    let b = sphere(w, 2.0, range(0.0, FRAC_PI_2), range(0.0, FRAC_PI_3))
        .bounding_box()
        .unwrap();
    assert_points_near(b.min(), Point3::new(0.0, 0.0, 0.0), "min");
    assert_points_near(b.max(), Point3::new(2.0, 2.0, r3), "max");
    // Southern and western quarter: x in [-2, 0], y in [0, 2], z in [-2, 0].
    let b = sphere(w, 2.0, range(FRAC_PI_2, PI), range(-FRAC_PI_2, 0.0))
        .bounding_box()
        .unwrap();
    assert_points_near(b.min(), Point3::new(-2.0, 0.0, -2.0), "min");
    assert_points_near(b.max(), Point3::new(0.0, 2.0, 0.0), "max");
    // Latitude ending at +- pi/2 on a part of the turn: the pole is in the
    // box, and so is the equator's end.
    let b = sphere(w, 2.0, range(0.0, 1.0), range(-FRAC_PI_2, FRAC_PI_2))
        .bounding_box()
        .unwrap();
    assert_points_near(b.min(), Point3::new(0.0, 0.0, -2.0), "min");
    assert_points_near(b.max(), Point3::new(2.0, 2.0 * 1.0_f64.sin(), 2.0), "max");
}

/// The extreme of `a cos v + c sin v` over `[v0, v1]`, by a scan of 200_001
/// latitudes (the step is 1.4/2e5 = 7e-6, so the miss is at most
/// `hypot(a, c) * step^2 / 8` = 6e-12 at hypot 1): no formula in common with
/// the box code.
fn scan(a: f64, c: f64, v0: f64, v1: f64) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for j in 0..=200_000_u32 {
        let v = (v0 + (v1 - v0) * f64::from(j) / 200_000.0).min(v1);
        let value = a * v.cos() + c * v.sin();
        lo = lo.min(value);
        hi = hi.max(value);
    }
    (lo, hi)
}

#[test]
fn a_longitude_ending_exactly_where_a_coordinate_peaks_is_in_the_box() {
    // On each model axis k the sphere's x component is a_k, y component b_k,
    // z component c_k, and the coordinate peaks in longitude at
    // atan2(b_k, a_k). A domain that ends there (or starts there, or ends
    // half a turn on, where it is least) has an exact answer from a scan over
    // the latitude at the two ends of the longitude, which are the extremes of
    // h(u) = a cos u + b sin u on a domain that short. R = 2.
    let r = 2.0;
    for frame in [tilted_frame(), flipped_frame()] {
        let axes = [frame.x_axis(), frame.y_axis(), frame.z_axis()];
        let o = [frame.origin().x, frame.origin().y, frame.origin().z];
        let pick = |v: Vector3, k: usize| [v.x, v.y, v.z][k];
        for k in 0..3 {
            let (a, b, c) = (pick(axes[0], k), pick(axes[1], k), pick(axes[2], k));
            let peak = b.atan2(a);
            for (u0, u1) in [
                (peak - 1.0, peak),
                (peak, peak + 1.0),
                (peak + PI - 1.0, peak + PI),
            ] {
                let (v0, v1) = (-0.5, 0.9);
                let s = sphere(frame, r, range(u0, u1), range(v0, v1));
                let b_box = s.bounding_box().unwrap();
                let got = [
                    (b_box.min().x, b_box.max().x),
                    (b_box.min().y, b_box.max().y),
                    (b_box.min().z, b_box.max().z),
                ][k];
                let (mut lo, mut hi) = (f64::MAX, f64::MIN);
                for u in [u0, u1] {
                    let h = a * u.cos() + b * u.sin();
                    let (l, g) = scan(h, c, v0, v1);
                    lo = lo.min(l);
                    hi = hi.max(g);
                }
                let (lo, hi) = (o[k] + r * lo, o[k] + r * hi);
                assert!(
                    got.0 <= lo + 1e-9 && lo - got.0 < 1e-9,
                    "min {k}: {got:?} vs {lo}"
                );
                assert!(
                    got.1 >= hi - 1e-9 && got.1 - hi < 1e-9,
                    "max {k}: {got:?} vs {hi}"
                );
            }
        }
    }
}

//! Behavioural tests for where a `Sphere` has a normal.
//!
//! The rule (spec 2.3 and 3): `normal(u, v)` is `UndefinedNormal { u, v }`
//! when `radius * v.cos() <= linear`, where `linear` is the tolerance the
//! sphere was built with. The comparison is `<=`: at equality there is no
//! normal. The constructor's rule 5a is the same `<=` on the widest ring, so
//! a face is accepted exactly when some point of it has a normal.
//!
//! Every boundary takes the tolerance from the same expression the code
//! uses, `radius * v.cos()`, which is exact on any platform, and then steps
//! one float either side.
//!
//! Literals marked "oracle" were evaluated in exact arithmetic (Python
//! `fractions`, rounded once).

use crate::{range, tilted_frame, world_frame};
use geometry::{
    Frame, GeometryError, MAX_DERIVATIVE_ORDER, NormalScale, ParameterRange, Sphere, Surface,
    Vector3,
};
use numeric::Tolerance;
use shape_checks::assert_near;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, TAU};

const FULL: ParameterRange = ParameterRange::FULL_TURN;

fn pole_to_pole() -> ParameterRange {
    range(-FRAC_PI_2, FRAC_PI_2)
}

fn with_linear(linear: f64) -> Tolerance {
    Tolerance::new(linear, Tolerance::default().angular()).unwrap()
}

fn sphere_with(
    frame: Frame,
    radius: f64,
    u: ParameterRange,
    v: ParameterRange,
    linear: f64,
) -> Sphere {
    Sphere::new(frame, radius, u, v, with_linear(linear)).unwrap()
}

fn undefined(u: f64, v: f64) -> Result<Vector3, GeometryError> {
    Err(GeometryError::UndefinedNormal { u, v })
}

/// `cos v (cos u x + sin u y) + sin v z` in the frame's own axes.
fn outward(frame: &Frame, u: f64, v: f64) -> Vector3 {
    (frame.x_axis() * u.cos() + frame.y_axis() * u.sin()) * v.cos() + frame.z_axis() * v.sin()
}

/// The rule at one latitude: with the tolerance `radius * cos v` and the
/// next float up the normal is undefined; one float down it is the unit
/// vector from the centre. Same in two frames.
fn assert_boundary(radius: f64, u: f64, v: f64, domain: ParameterRange) {
    let ring = radius * v.cos();
    for frame in [world_frame(), tilted_frame()] {
        // `<=`: at the tolerance, and a float over it.
        for linear in [ring, ring.next_up()] {
            let s = sphere_with(frame, radius, FULL, domain, linear);
            assert_eq!(
                s.normal(u, v),
                undefined(u, v),
                "R {radius}, v {v}, linear {linear}, {domain:?}"
            );
        }
        // One float under it the ring is wider than the tolerance.
        let s = sphere_with(frame, radius, FULL, domain, ring.next_down());
        let n = s.normal(u, v).unwrap_or_else(|e| {
            panic!(
                "R {radius}, v {v}, linear {}, {domain:?}: {e:?}",
                ring.next_down()
            )
        });
        assert_near(n, outward(&frame, u, v), 1e-12, "defined side");
        assert!((n.length() - 1.0).abs() < 1e-12);
    }
}

// The threshold, away from a pole.

#[test]
fn the_normal_is_undefined_at_and_over_the_tolerance_and_defined_under_it_le() {
    // v = 1.5: cos 1.5 = 0.0707372016677029 (oracle). The face may be a
    // hemisphere, a cap or a belt across the equator; R does not matter.
    assert!((1.5_f64.cos() - 0.0707372016677029).abs() < 1e-16);
    for radius in [1.0, 3.0, 1e4] {
        for domain in [
            range(0.0, FRAC_PI_2),
            range(1.4, FRAC_PI_2),
            range(-1.5, 1.5),
        ] {
            assert_boundary(radius, 0.3, 1.5, domain);
        }
    }
}

#[test]
fn the_same_rule_holds_in_the_southern_hemisphere_le() {
    for radius in [1.0, 3.0, 1e4] {
        for domain in [
            range(-FRAC_PI_2, 0.0),
            range(-FRAC_PI_2, -1.4),
            range(-1.5, 1.5),
        ] {
            assert_boundary(radius, 0.3, -1.5, domain);
        }
    }
}

#[test]
fn the_error_names_the_point_asked_about() {
    let radius = 3.0;
    let linear = radius * 1.5_f64.cos();
    let s = sphere_with(world_frame(), radius, FULL, range(0.0, FRAC_PI_2), linear);
    for u in [0.0, 0.3, 4.0, TAU] {
        assert_eq!(s.normal(u, 1.5), undefined(u, 1.5), "{u}");
    }
    assert_eq!(
        s.normal(0.3, 1.5),
        Err(GeometryError::UndefinedNormal { u: 0.3, v: 1.5 })
    );
}

#[test]
fn a_latitude_nearer_the_equator_is_defined_when_the_next_one_out_is_not() {
    // Tolerance cos(1.5) at R = 1: 1.5 is undefined, and so is anything
    // nearer the pole; 1.4 has cos 1.4 = 0.16996714290024104 (oracle) over it.
    let linear = 1.5_f64.cos();
    let s = sphere_with(world_frame(), 1.0, FULL, range(0.0, FRAC_PI_2), linear);
    assert!(s.normal(0.3, 1.4).is_ok());
    assert!(s.normal(0.3, 1.5_f64.next_down()).is_ok());
    assert_eq!(s.normal(0.3, 1.5), undefined(0.3, 1.5));
    assert_eq!(
        s.normal(0.3, 1.5_f64.next_up()),
        undefined(0.3, 1.5_f64.next_up())
    );
    assert_eq!(s.normal(0.3, 1.55), undefined(0.3, 1.55));
}

// The pole itself: `cos(FRAC_PI_2)` is 6.123233995736766e-17, not 0, so the
// same rule applies there.

#[test]
fn the_normal_at_a_pole_is_undefined_at_and_over_radius_times_its_cosine_le() {
    // Oracle: the true cosine of the f64 constant FRAC_PI_2 is
    // 6.123233995736766e-17 (the constant is that far under pi/2).
    assert!((FRAC_PI_2.cos() / 6.123233995736766e-17 - 1.0).abs() < 1e-12);
    for radius in [1.0, 2.0, 1e4] {
        assert_boundary(radius, 0.0, FRAC_PI_2, range(0.0, FRAC_PI_2));
        assert_boundary(radius, 5.0, FRAC_PI_2, pole_to_pole());
        assert_boundary(radius, 0.0, -FRAC_PI_2, range(-FRAC_PI_2, 0.0));
        assert_boundary(radius, 5.0, -FRAC_PI_2, pole_to_pole());
    }
}

#[test]
fn at_the_default_tolerance_the_pole_is_undefined_up_to_1_6e11_and_defined_from_1_7e11() {
    // The pole has a normal when R * 6.123233995736766e-17 > 1e-5, that is
    // R > 163312393531.9537 (oracle: 1e-5 / 6.123233995736766e-17).
    let threshold = Tolerance::default().linear() / FRAC_PI_2.cos();
    assert!(
        (threshold / 163312393531.9537 - 1.0).abs() < 1e-12,
        "{threshold}"
    );
    assert!(1.6e11 < threshold && threshold < 1.7e11);
    for (pole, domain) in [
        (FRAC_PI_2, range(0.0, FRAC_PI_2)),
        (-FRAC_PI_2, range(-FRAC_PI_2, 0.0)),
    ] {
        let at_pole = |radius: f64| {
            Sphere::new(world_frame(), radius, FULL, domain, Tolerance::default())
                .unwrap()
                .normal(0.0, pole)
        };
        assert_eq!(at_pole(1.6e11), undefined(0.0, pole));
        assert_near(
            at_pole(1.7e11).unwrap(),
            Vector3::new(0.0, 0.0, pole.signum()),
            1e-12,
            "pole normal",
        );
        // An ordinary sphere has none.
        assert_eq!(at_pole(1.0), undefined(0.0, pole));
        assert_eq!(at_pole(1e4), undefined(0.0, pole));
    }
}

// Monotonicity: the threshold is on a quantity that falls from the equator
// to the pole, so the latitudes with a normal are a run starting at the
// equator.

/// Sweeps `count + 1` latitudes of one hemisphere from the equator to the
/// pole through `latitude(k)` and checks that once the normal is undefined
/// it stays so, and that the other hemisphere agrees at each one. Returns
/// the first latitude (in magnitude) at which it was undefined.
fn sweep(s: &Sphere, count: u32, latitude: impl Fn(u32) -> f64) -> Option<f64> {
    let mut first = None;
    for k in 0..=count {
        let v = latitude(k);
        let north = s.normal(0.3, v).is_err();
        let south = s.normal(0.3, -v).is_err();
        assert_eq!(north, south, "the hemispheres differ at {v}");
        if north && first.is_none() {
            first = Some(v);
        }
        assert!(
            first.is_none() || north,
            "defined at {v} after being undefined at {first:?}"
        );
    }
    first
}

#[test]
fn undefined_at_one_latitude_is_undefined_at_every_latitude_nearer_a_pole_ten_thousand() {
    // 10_001 latitudes per hemisphere, in steps of FRAC_PI_2 / 10_000 =
    // 1.57e-4 rad. R = 1, tolerance 0.5 becomes undefined from acos(1/2) =
    // pi/3 = FRAC_PI_3, which is pi/3 rounded once (oracle, Python `decimal`:
    // 1.0471975511965979); R = 3, tolerance 1 from acos(1/3) =
    // 1.2309594173407747 (oracle). So the first undefined sample is within
    // one step above the exact latitude.
    let step = FRAC_PI_2 / 10_000.0;
    for (radius, linear, exact) in [(1.0, 0.5, FRAC_PI_3), (3.0, 1.0, 1.2309594173407747)] {
        let s = sphere_with(world_frame(), radius, FULL, pole_to_pole(), linear);
        let first = sweep(&s, 10_000, |k| (f64::from(k) * step).min(FRAC_PI_2))
            .expect("the pole is undefined");
        assert!(
            first >= exact && first - exact < 2.0 * step,
            "R {radius}: first undefined at {first}, exact {exact}"
        );
    }
}

#[test]
fn undefined_at_one_latitude_is_undefined_at_every_float_nearer_a_pole_ten_thousand() {
    // 10_001 consecutive floats starting 5_000 floats under acos(1/2): the
    // run of defined then undefined must change once, where the rounded
    // `0.5 * cos` crosses the tolerance, not flicker.
    let linear = 0.5;
    let s = sphere_with(world_frame(), 1.0, FULL, pole_to_pole(), linear);
    let mut start = FRAC_PI_3;
    for _ in 0..5_000 {
        start = start.next_down();
    }
    let mut v = start;
    let mut seen_undefined = false;
    let mut changes = 0;
    for _ in 0..=10_000 {
        let undefined = s.normal(0.3, v).is_err();
        assert_eq!(undefined, 1.0 * v.cos() <= linear, "{v}");
        if undefined != seen_undefined {
            changes += 1;
        }
        seen_undefined = undefined;
        v = v.next_up();
    }
    assert_eq!(changes, 1);
}

#[test]
fn undefined_at_the_default_tolerance_only_within_its_distance_of_a_pole_ten_thousand() {
    // R = 1, tolerance 1e-5: a normal is lost only where cos v <= 1e-5,
    // from about FRAC_PI_2 - 1e-5; the sweep's step is much coarser, so only
    // the pole itself is hit, and once undefined it stays so.
    let s = sphere_with(world_frame(), 1.0, FULL, pole_to_pole(), 1e-5);
    let step = FRAC_PI_2 / 10_000.0;
    let first = sweep(&s, 10_000, |k| (f64::from(k) * step).min(FRAC_PI_2));
    assert_eq!(first, Some(FRAC_PI_2));
}

// Accepted faces nest.

#[test]
fn a_wider_face_within_the_poles_is_accepted_whenever_a_narrower_one_inside_it_is() {
    let starts = [-FRAC_PI_2, -1.4, -1.25, -0.2, 0.0, 0.7, 1.0, 1.25, 1.5];
    let ends = [-1.25, -0.5, 0.0, 0.3, 1.0, 1.25, 1.5, FRAC_PI_2];
    let us = [0.5, 1.0, 4.0, TAU];
    // (radius, linear): the defaults, and tolerances that refuse caps.
    let cases = [
        (2e-5, 1e-5),
        (1.0, 1e-5),
        (1.0, 0.3),
        (2.0, 0.5),
        (40.0, 6.5),
        (3.0, 1.0),
    ];
    let build = |radius: f64, linear: f64, u: f64, a: f64, b: f64| {
        Sphere::new(
            world_frame(),
            radius,
            range(0.0, u),
            range(a, b),
            with_linear(linear),
        )
        .map(|_| ())
    };
    let mut accepted = 0;
    let mut refused = 0;
    for (radius, linear) in cases {
        for &a in &starts {
            for &b in &ends {
                if a >= b {
                    continue;
                }
                for &u in &us {
                    if build(radius, linear, u, a, b).is_err() {
                        refused += 1;
                        continue;
                    }
                    accepted += 1;
                    // Every face that holds this one: a start no higher, an
                    // end no lower, a longitude no shorter.
                    for &wa in starts.iter().filter(|&&s| s <= a) {
                        for &wb in ends.iter().filter(|&&e| e >= b) {
                            for &wu in us.iter().filter(|&&w| w >= u) {
                                assert_eq!(
                                    build(radius, linear, wu, wa, wb),
                                    Ok(()),
                                    "R {radius}, tol {linear}: u 0..{u}, v [{a}, {b}] is accepted, \
                                     u 0..{wu}, v [{wa}, {wb}] is not"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    // The sweep is not vacuous: it has both kinds.
    assert!(
        accepted > 100 && refused > 20,
        "{accepted} accepted, {refused} refused"
    );
}

// Domain errors come before `UndefinedNormal`.

fn out_of_domain(parameter: f64, domain: ParameterRange) -> GeometryError {
    GeometryError::ParameterOutOfDomain { parameter, domain }
}

/// Equal with NaN equal to itself: bits for the parameter.
fn assert_out_of_domain<T: std::fmt::Debug>(
    got: Result<T, GeometryError>,
    parameter: f64,
    domain: ParameterRange,
    what: &str,
) {
    match got {
        Err(GeometryError::ParameterOutOfDomain {
            parameter: p,
            domain: d,
        }) => {
            assert_eq!(p.to_bits(), parameter.to_bits(), "{what}");
            assert_eq!(d, domain, "{what}");
        }
        other => panic!("{what}: {other:?}"),
    }
}

#[test]
fn a_latitude_one_float_past_a_pole_is_out_of_domain_not_undefined() {
    // At the pole itself the normal is undefined; one float past it is not
    // in the domain at all, which is the other error.
    for (domain, pole, past) in [
        (range(0.0, FRAC_PI_2), FRAC_PI_2, FRAC_PI_2.next_up()),
        (range(-FRAC_PI_2, 0.0), -FRAC_PI_2, (-FRAC_PI_2).next_down()),
    ] {
        let s = sphere_with(world_frame(), 1.0, FULL, domain, 1e-5);
        assert_eq!(s.normal(0.3, pole), undefined(0.3, pole));
        assert_eq!(s.normal(0.3, past), Err(out_of_domain(past, domain)));
        let scale = NormalScale::new(1.0, 1.0, 1.0).unwrap();
        assert_eq!(
            s.checked_normal(0.3, past, &scale, 1e-5),
            Err(out_of_domain(past, domain))
        );
    }
}

#[test]
fn a_latitude_past_the_face_but_inside_the_poles_is_out_of_domain_too() {
    let domain = range(0.2, 1.0);
    let s = sphere_with(world_frame(), 1.0, FULL, domain, 1e-5);
    for v in [0.2_f64.next_down(), 1.0_f64.next_up(), FRAC_PI_2, -0.5] {
        assert_eq!(s.normal(0.3, v), Err(out_of_domain(v, domain)), "{v}");
    }
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_out_of_domain(s.normal(0.3, v), v, domain, "non-number");
    }
}

#[test]
fn a_domain_end_with_no_normal_is_undefined_and_not_out_of_domain() {
    // The ends are in the domain (inclusive), so the normal there is
    // `UndefinedNormal` when the ring is too narrow.
    let linear = 1.5_f64.cos();
    let s = sphere_with(world_frame(), 1.0, FULL, range(1.4, 1.5), linear);
    assert_eq!(s.normal(0.3, 1.5), undefined(0.3, 1.5));
    assert!(s.normal(0.3, 1.4).is_ok());
}

#[test]
fn the_longitude_is_checked_before_the_pole_is_looked_at() {
    let u = range(0.5, 2.0);
    let v = range(0.0, FRAC_PI_2);
    let s = sphere_with(world_frame(), 1.0, u, v, 1e-5);
    for bad in [
        0.5_f64.next_down(),
        2.0_f64.next_up(),
        f64::NAN,
        f64::INFINITY,
    ] {
        // At the pole, where the normal is undefined.
        assert_out_of_domain(s.normal(bad, FRAC_PI_2), bad, u, "normal");
    }
    assert_eq!(s.normal(0.5, FRAC_PI_2), undefined(0.5, FRAC_PI_2));
    assert_eq!(s.normal(2.0, FRAC_PI_2), undefined(2.0, FRAC_PI_2));
}

#[test]
fn when_both_parameters_are_out_of_domain_the_error_names_u() {
    let (u, v) = (range(0.5, 2.0), range(-0.25, 1.0));
    let s = sphere_with(world_frame(), 1.0, u, v, 1e-5);
    let scale = NormalScale::new(1.0, 1.0, 1.0).unwrap();
    for (bu, bv) in [
        (3.0, 3.0),
        (0.5_f64.next_down(), 1.0_f64.next_up()),
        (f64::NAN, f64::NAN),
        (f64::INFINITY, f64::NEG_INFINITY),
        (-1.0, FRAC_PI_2),
    ] {
        assert_out_of_domain(s.evaluate(bu, bv), bu, u, "evaluate");
        assert_out_of_domain(s.normal(bu, bv), bu, u, "normal");
        assert_out_of_domain(s.derivatives(bu, bv, 2), bu, u, "derivatives");
        assert_out_of_domain(
            s.checked_normal(bu, bv, &scale, 1e-5),
            bu,
            u,
            "checked_normal",
        );
    }
    // With u in the domain, the error is about v.
    assert_out_of_domain(s.normal(1.0, 3.0), 3.0, v, "v alone");
}

#[test]
fn an_out_of_domain_point_with_too_high_an_order_reports_the_domain_not_the_order() {
    // `derivatives` runs `evaluate` first.
    let (u, v) = (range(0.5, 2.0), range(-0.25, 1.0));
    let s = sphere_with(world_frame(), 1.0, u, v, 1e-5);
    for order in [MAX_DERIVATIVE_ORDER + 1, 1000, usize::MAX] {
        assert_out_of_domain(s.derivatives(3.0, 0.0, order), 3.0, u, "u out");
        assert_out_of_domain(s.derivatives(1.0, 3.0, order), 3.0, v, "v out");
        assert_out_of_domain(s.derivatives(3.0, 3.0, order), 3.0, u, "both out");
        // An in-domain point is where the order is the error.
        assert_eq!(
            s.derivatives(1.0, 0.0, order).err(),
            Some(GeometryError::UnsupportedDerivativeOrder {
                requested: order,
                max: MAX_DERIVATIVE_ORDER
            }),
            "{order}"
        );
    }
    // The order limit itself is accepted.
    assert!(s.derivatives(1.0, 0.0, MAX_DERIVATIVE_ORDER).is_ok());
}

#[test]
fn derivatives_at_a_pole_are_not_refused_where_the_normal_is() {
    // A pole has a point and derivatives; only the normal is undefined.
    let s = sphere_with(world_frame(), 1.0, FULL, range(0.0, FRAC_PI_2), 1e-5);
    assert_eq!(s.normal(0.3, FRAC_PI_2), undefined(0.3, FRAC_PI_2));
    assert!(s.evaluate(0.3, FRAC_PI_2).is_ok());
    assert!(s.derivatives(0.3, FRAC_PI_2, 3).is_ok());
}

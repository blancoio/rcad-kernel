//! Behavioural tests for building a `Sphere`: what it accepts and refuses,
//! in the order the documentation gives.
//!
//! The pole is at `FRAC_PI_2`, the `f64` nearest a quarter turn. It is below
//! the true value by `6.123233995736766e-17`, so its cosine is that number
//! and not 0. The tests that sit exactly on a boundary take the tolerance
//! from the same expression the documentation gives, `radius * cos(v)`, and
//! then step one float either side.
//!
//! Literals marked "oracle" were evaluated in exact arithmetic (Python
//! `fractions`, correctly rounded once) and agree with the `f64` library
//! value to the digits written.

use crate::{
    assert_turn_limit, custom_tolerance_cases, invalid_radii, range, tilted_frame, world_frame,
};
use geometry::{GeometryError, ParameterRange, Sphere};
use numeric::Tolerance;
use std::f64::consts::{FRAC_PI_2, TAU};

const FULL: ParameterRange = ParameterRange::FULL_TURN;
const MAX: f64 = ParameterRange::MAX_ANGLE;

/// The whole latitude range, pole to pole.
fn pole_to_pole() -> ParameterRange {
    range(-FRAC_PI_2, FRAC_PI_2)
}

fn with_linear(linear: f64) -> Tolerance {
    Tolerance::new(linear, Tolerance::default().angular()).unwrap()
}

/// What `Sphere::new` says in the world frame.
fn build(
    radius: f64,
    u: ParameterRange,
    v: ParameterRange,
    tolerance: Tolerance,
) -> Result<(), GeometryError> {
    Sphere::new(world_frame(), radius, u, v, tolerance).map(|_| ())
}

fn extent(extent: f64) -> Result<(), GeometryError> {
    Err(GeometryError::ExtentBelowTolerance { extent })
}

// What a sphere holds.

#[test]
fn accessors_return_what_was_given() {
    let s = Sphere::new(
        tilted_frame(),
        2.5,
        FULL,
        pole_to_pole(),
        Tolerance::default(),
    )
    .unwrap();
    assert_eq!(*s.frame(), tilted_frame());
    assert_eq!(s.radius(), 2.5);
}

#[test]
fn the_radius_of_a_circle_of_latitude_is_radius_times_cos_v() {
    let s = Sphere::new(
        world_frame(),
        2.0,
        FULL,
        range(-1.0, 1.5),
        Tolerance::default(),
    )
    .unwrap();
    // cos 0 is exactly 1.
    assert_eq!(s.ring_radius(0.0), Ok(2.0));
    // The formula, bit for bit, and the value to 16 digits: 2 cos 1.
    assert_eq!(s.ring_radius(1.0), Ok(2.0 * 1.0_f64.cos()));
    // oracle/values.py "2 cos 1": exact 2 cos 1, rounded once.
    let two_cos_one = 1.0806046117362795;
    assert!((s.ring_radius(1.0).unwrap() - two_cos_one).abs() < 1e-15);
    // The same on both sides of the equator.
    assert_eq!(s.ring_radius(-1.0), s.ring_radius(1.0));
}

#[test]
fn the_radius_at_a_pole_is_not_zero_but_the_radius_times_the_cosine_of_the_float() {
    let s = Sphere::new(
        world_frame(),
        4.0,
        FULL,
        pole_to_pole(),
        Tolerance::default(),
    )
    .unwrap();
    // oracle "4 * cos(FRAC_PI_2)": the true cosine of the f64 constant is
    // 6.123233995736766e-17 (the constant is that far under the true quarter
    // turn), times 4, rounded once.
    let expected = 2.4492935982947064e-16;
    for v in [FRAC_PI_2, -FRAC_PI_2] {
        let r = s.ring_radius(v).unwrap();
        assert!((r - expected).abs() < 1e-30, "{r}");
        assert!(r > 0.0);
    }
}

#[test]
fn the_radius_of_a_circle_of_latitude_is_refused_outside_the_domain() {
    let s = Sphere::new(
        world_frame(),
        2.0,
        FULL,
        range(0.5, 1.0),
        Tolerance::default(),
    )
    .unwrap();
    let domain = range(0.5, 1.0);
    for v in [0.0, 0.5_f64.next_down(), 1.0_f64.next_up(), 2.0, -0.7] {
        assert_eq!(
            s.ring_radius(v),
            Err(GeometryError::ParameterOutOfDomain {
                parameter: v,
                domain
            })
        );
    }
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            s.ring_radius(v),
            Err(GeometryError::ParameterOutOfDomain { .. })
        ));
    }
    // Both ends are in.
    assert!(s.ring_radius(0.5).is_ok());
    assert!(s.ring_radius(1.0).is_ok());
}

#[test]
fn a_sphere_is_a_small_copyable_value_that_can_cross_threads() {
    fn needs<T: Copy + Send + Sync + 'static>() {}
    needs::<Sphere>();
}

#[test]
fn two_spheres_that_differ_only_in_the_tolerance_are_not_equal() {
    let make = |linear| {
        Sphere::new(
            world_frame(),
            1.0,
            FULL,
            pole_to_pole(),
            with_linear(linear),
        )
        .unwrap()
    };
    assert_eq!(make(1e-5), make(1e-5));
    assert_ne!(make(1e-5), make(1e-4));
}

// The angular domain, as for a circle.

#[test]
fn covers_at_most_one_turn() {
    assert_turn_limit(|u| build(1.0, u, range(-1.0, 1.0), Tolerance::default()));
}

#[test]
fn angles_up_to_the_bound_are_accepted_and_past_it_refused() {
    let v = range(-1.0, 1.0);
    let t = Tolerance::default();
    for domain in [range(MAX - 1.0, MAX), range(-MAX, 1.0 - MAX)] {
        assert_eq!(build(1.0, domain, v, t), Ok(()), "{domain:?}");
    }
    for domain in [
        range(MAX - 1.0, MAX.next_up()),
        range((-MAX).next_down(), 1.0 - MAX),
    ] {
        let refused = Err(GeometryError::AngleOutOfRange { domain });
        assert_eq!(build(1.0, domain, v, t), refused, "{domain:?}");
    }
    // Far past the bound: refused by the bound, before the length is looked
    // at (parameter_range.rs checks the ends first).
    let domain = range(3.6e16, 3.6e16 + 8.0);
    let refused = Err(GeometryError::AngleOutOfRange { domain });
    assert_eq!(build(1.0, domain, v, t), refused);
}

#[test]
fn a_full_turn_built_as_start_plus_tau_is_accepted_wherever_it_rounds() {
    // An end within the bound, then the length rule: `end > start + TAU`,
    // not `length() > TAU`. At start 3000 and -4096, `start + TAU` rounds up,
    // so `end - start` is 6.283185307179792, over TAU; at 8000 it rounds down,
    // 6.2831853071793375 (both from f64 arithmetic in the oracle). A full turn
    // built as `start + TAU` is accepted either way; one float more is not.
    let v = range(-1.0, 1.0);
    let t = Tolerance::default();
    for (start, rounds_up) in [(3000.0, true), (-4096.0, true), (8000.0, false)] {
        let end = start + TAU;
        // The rounding this case is for: `length() > TAU` would refuse these.
        assert_eq!(end - start > TAU, rounds_up, "{start}");
        let domain = range(start, end);
        assert_eq!(build(1.0, domain, v, t), Ok(()), "{domain:?}");
        let longer = range(start, end.next_up());
        assert_eq!(
            build(1.0, longer, v, t),
            Err(GeometryError::ExceedsFullTurn { domain: longer }),
            "{longer:?}"
        );
    }
}

// The radius.

#[test]
fn rejects_negative_and_non_finite_radii() {
    for radius in invalid_radii() {
        match build(radius, FULL, pole_to_pole(), Tolerance::default()) {
            // The error holds the input, NaN included.
            Err(GeometryError::InvalidRadius { radius: got }) => {
                assert_eq!(got.to_bits(), radius.to_bits(), "{radius}");
            }
            other => panic!("{radius}: {other:?}"),
        }
    }
}

#[test]
fn a_radius_of_zero_is_not_an_invalid_radius_but_too_small() {
    for radius in [0.0, -0.0] {
        let built = build(radius, FULL, pole_to_pole(), Tolerance::default());
        assert_eq!(built, extent(0.0), "{radius}");
    }
}

#[test]
fn the_radius_must_exceed_the_linear_tolerance() {
    // Exactly the tolerance: the radius is not below it, but it is the radius
    // of the widest circle of latitude, and a normal that is undefined on the
    // whole face is refused.
    let linear = Tolerance::default().linear();
    let v = range(-1.0, 1.0);
    let t = Tolerance::default();
    assert_eq!(
        build(linear.next_down(), FULL, v, t),
        extent(linear.next_down())
    );
    assert_eq!(build(linear, FULL, v, t), extent(linear));
    assert_eq!(build(linear.next_up(), FULL, v, t), Ok(()));
}

// The latitude: each pole is accepted, and just past it is refused.

#[test]
fn a_domain_may_reach_each_pole_and_stops_there() {
    let t = Tolerance::default();
    for v in [
        pole_to_pole(),
        range(0.0, FRAC_PI_2),
        range(-FRAC_PI_2, 0.0),
        range(1.0, FRAC_PI_2),
        range(-FRAC_PI_2, -1.0),
    ] {
        assert_eq!(build(1.0, FULL, v, t), Ok(()), "{v:?}");
    }
}

#[test]
fn a_domain_just_past_a_pole_is_refused() {
    let t = Tolerance::default();
    for domain in [
        range(0.0, FRAC_PI_2.next_up()),
        range((-FRAC_PI_2).next_down(), 0.0),
        range((-FRAC_PI_2).next_down(), FRAC_PI_2.next_up()),
        range(-FRAC_PI_2, FRAC_PI_2.next_up()),
        range((-FRAC_PI_2).next_down(), FRAC_PI_2),
        range(-4.0, 4.0),
        range(2.0, 3.0),
        range(-3.0, -2.0),
    ] {
        assert_eq!(
            build(1.0, FULL, domain, t),
            Err(GeometryError::LatitudeOutOfRange { domain }),
            "{domain:?}"
        );
    }
}

#[test]
fn a_latitude_past_a_pole_is_refused_at_every_size() {
    let t = Tolerance::default();
    let domain = range(0.0, FRAC_PI_2.next_up());
    for radius in [1e-3, 1.0, 1e308] {
        assert_eq!(
            build(radius, FULL, domain, t),
            Err(GeometryError::LatitudeOutOfRange { domain }),
            "{radius}"
        );
        assert_eq!(
            build(radius, FULL, range(0.0, FRAC_PI_2), t),
            Ok(()),
            "{radius}"
        );
    }
}

#[test]
fn the_south_pole_is_the_same_at_every_size() {
    let t = Tolerance::default();
    let ok = range(-FRAC_PI_2, 0.0);
    let past = range((-FRAC_PI_2).next_down(), 0.0);
    for radius in [1e-3, 1.0, 1e308] {
        assert_eq!(build(radius, FULL, ok, t), Ok(()), "{radius}");
        assert_eq!(
            build(radius, FULL, past, t),
            Err(GeometryError::LatitudeOutOfRange { domain: past }),
            "{radius}"
        );
    }
}

// The length checks, each exactly at the tolerance, one float under and one over.
// `<` for the arcs: an arc equal to the tolerance is accepted.

#[test]
fn a_meridian_arc_shorter_than_the_tolerance_is_refused() {
    // R = 1 and v in [0, 0.5]: the arc is 0.5, exactly.
    let v = range(0.0, 0.5);
    assert_eq!(build(1.0, FULL, v, with_linear(0.5)), Ok(()));
    assert_eq!(
        build(1.0, FULL, v, with_linear(0.5_f64.next_down())),
        Ok(())
    );
    assert_eq!(
        build(1.0, FULL, v, with_linear(0.5_f64.next_up())),
        extent(0.5)
    );
}

#[test]
fn the_arc_of_the_widest_circle_shorter_than_the_tolerance_is_refused() {
    // R = 1, v in [0, 1] so the widest circle is the equator, radius 1; u in
    // [0, 0.5], so its arc is 0.5, exactly.
    let (u, v) = (range(0.0, 0.5), range(0.0, 1.0));
    assert_eq!(build(1.0, u, v, with_linear(0.5)), Ok(()));
    assert_eq!(build(1.0, u, v, with_linear(0.5_f64.next_down())), Ok(()));
    assert_eq!(
        build(1.0, u, v, with_linear(0.5_f64.next_up())),
        extent(0.5)
    );
}

#[test]
fn a_face_whose_widest_circle_is_within_the_tolerance_has_no_normal_and_is_refused() {
    // Near the north pole, v in [1.25, FRAC_PI_2]: the widest circle is at
    // 1.25, radius R cos 1.25 = 0.3153223623952687 R (oracle), and the
    // meridian arc, R * 0.32079632679489656 (oracle), is longer than it, so
    // only this rule can refuse. The rule is `<=`.
    let arc = FRAC_PI_2 - 1.25; // exact in f64 (the two are within 2x)
    assert_eq!(arc.to_bits(), 0.32079632679489656_f64.to_bits());
    for radius in [1.0, 3.0] {
        let ring = radius * 1.25_f64.cos();
        assert!((ring / radius - 0.3153223623952687).abs() < 1e-15);
        assert!(
            radius * arc > ring,
            "the arc rule must not be the one that fires"
        );
        let v = range(1.25, FRAC_PI_2);
        assert_eq!(build(radius, FULL, v, with_linear(ring)), extent(ring));
        assert_eq!(
            build(radius, FULL, v, with_linear(ring.next_up())),
            extent(ring)
        );
        assert_eq!(
            build(radius, FULL, v, with_linear(ring.next_down())),
            Ok(())
        );
        // The mirror image, off the south pole.
        let ring = radius * (-1.25_f64).cos();
        let v = range(-FRAC_PI_2, -1.25);
        assert_eq!(build(radius, FULL, v, with_linear(ring)), extent(ring));
        assert_eq!(
            build(radius, FULL, v, with_linear(ring.next_up())),
            extent(ring)
        );
        assert_eq!(
            build(radius, FULL, v, with_linear(ring.next_down())),
            Ok(())
        );
    }
}

#[test]
fn a_domain_that_holds_the_equator_has_the_whole_radius_as_its_widest_circle() {
    // R = 10 and a tolerance of 6.5. A cap that reaches the equator is judged
    // by the radius, 10, and not by its rim.
    let t = with_linear(6.5);
    assert_eq!(build(10.0, FULL, range(-0.1, 1.2), t), Ok(()));
    // One that does not is judged by the circle nearer the equator,
    // 10 cos 0.9 = 6.216099682706645 (oracle, exact then rounded; the f64
    // product is 6.216099682706644, one float under, hence the 1e-14), which
    // is under 6.5. Its meridian arc, 10 * (FRAC_PI_2 - 0.9) =
    // 6.707963267948966 (oracle), is over, so only this rule refuses it.
    let ring = 10.0 * 0.9_f64.cos();
    assert!((ring - 6.216099682706645).abs() < 1e-14);
    let arc = 10.0 * (FRAC_PI_2 - 0.9);
    assert!((arc - 6.707963267948966).abs() < 1e-14);
    assert!(arc > 6.5 && ring < 6.5);
    assert_eq!(build(10.0, FULL, range(0.9, FRAC_PI_2), t), extent(ring));
}

#[test]
fn uses_the_callers_linear_tolerance() {
    let v = range(-1.0, 1.0);
    for (size, tolerance, long_enough) in custom_tolerance_cases() {
        let built = build(size, FULL, v, tolerance);
        if long_enough {
            assert_eq!(built, Ok(()), "{size}");
        } else {
            assert_eq!(built, extent(size), "{size}");
        }
    }
}

// The order of the checks. Each pair builds a sphere that breaks the rule
// named first and the one named second; the first must be reported. One case
// for each adjacent pair of the table in the documentation:
// 1 < 2 < 3 < 4a < 4b < 5a < 5b.

#[test]
fn errors_are_reported_in_the_documented_order() {
    let t = Tolerance::default();
    let too_long = range(0.0, TAU.next_up());
    let past_pole = range(0.0, FRAC_PI_2.next_up());
    let tiny = 1e-9;

    // 1 (radius) before 2 (longitude), and so before everything after it.
    assert_eq!(
        build(-1.0, too_long, past_pole, t),
        Err(GeometryError::InvalidRadius { radius: -1.0 })
    );
    // 2 (longitude) before 3 (latitude): both too-long and too-far forms.
    assert_eq!(
        build(tiny, too_long, past_pole, t),
        Err(GeometryError::ExceedsFullTurn { domain: too_long })
    );
    let far = range(MAX, MAX.next_up());
    assert_eq!(
        build(tiny, far, past_pole, t),
        Err(GeometryError::AngleOutOfRange { domain: far })
    );
    // 3 (latitude) before 4a (radius), which is far too small here.
    assert_eq!(
        build(tiny, FULL, past_pole, t),
        Err(GeometryError::LatitudeOutOfRange { domain: past_pole })
    );
    // 4a (radius) before 4b (meridian arc, 0.5e-9, also short): the number in
    // the error is the radius, not the arc.
    assert_eq!(build(tiny, FULL, range(0.0, 0.5), t), extent(tiny));
    // 4b (meridian arc) before 5a (widest circle, which is within the
    // tolerance too). R = 1, v in [FRAC_PI_2 - 6e-6, FRAC_PI_2]: the arc is
    // 6e-6 and the cosine of the start is a different float (oracle: the
    // cosine is 5.999999999975722e-06, the arc 5.99999999995049e-06), so the
    // number in the error says which rule fired.
    let start = FRAC_PI_2 - 6e-6;
    let arc = FRAC_PI_2 - start;
    assert!(arc < t.linear() && start.cos() != arc);
    assert_eq!(build(1.0, FULL, range(start, FRAC_PI_2), t), extent(arc));
    // 5a (widest circle) before 5b (the arc of it): the arc is short too.
    let cap = range(1.25, FRAC_PI_2);
    let ring = 1.25_f64.cos();
    let u = range(0.0, 1e-9);
    assert_eq!(build(1.0, u, cap, with_linear(ring)), extent(ring));
}

// A property: faces that are accepted nest. If a face is accepted, so is any
// wider face that stays within the poles (a longer longitude arc, a larger
// latitude range), at the same tolerance and radius.

#[test]
fn a_wider_face_is_accepted_whenever_a_narrower_one_inside_it_is() {
    let t = Tolerance::default();
    let radii = [2e-5, 1e-3, 0.3, 1.0, 40.0];
    let starts = [-FRAC_PI_2, -1.4, -0.2, 0.0, 0.7, 1.25, 1.5];
    let ends = [-1.25, 0.0, 0.3, 1.0, 1.5, FRAC_PI_2];
    for radius in radii {
        for (a, b) in starts
            .iter()
            .flat_map(|a| ends.iter().map(move |b| (*a, *b)))
        {
            if a >= b {
                continue;
            }
            let narrow = build(radius, FULL, range(a, b), t);
            if narrow.is_err() {
                continue;
            }
            for (wa, wb) in [(-FRAC_PI_2, b), (a, FRAC_PI_2), (-FRAC_PI_2, FRAC_PI_2)] {
                assert_eq!(
                    build(radius, FULL, range(wa, wb), t),
                    Ok(()),
                    "R {radius}: [{a}, {b}] is accepted, [{wa}, {wb}] is not"
                );
            }
        }
    }
}

// Sizes.

#[test]
fn a_radius_whose_arcs_overflow_is_accepted_as_for_a_circle() {
    // R * pi and R * 2 pi are not finite, which is not checked: it is a
    // sphere of the largest size the type can hold.
    for radius in [1e308, f64::MAX] {
        assert_eq!(
            build(radius, FULL, pole_to_pole(), Tolerance::default()),
            Ok(()),
            "{radius}"
        );
    }
    let s = Sphere::new(
        world_frame(),
        f64::MAX,
        FULL,
        pole_to_pole(),
        Tolerance::default(),
    )
    .unwrap();
    assert_eq!(s.ring_radius(0.0), Ok(f64::MAX));
}

#[test]
fn builds_at_the_smallest_and_largest_sizes_a_model_has() {
    let t = Tolerance::default();
    // 2e-5 is twice the tolerance.
    for radius in [2e-5, 1e-3, 1.0, 1e6, 1e9] {
        assert_eq!(build(radius, FULL, pole_to_pole(), t), Ok(()), "{radius}");
    }
}

// The new error says what is wrong.

#[test]
fn the_new_error_says_what_is_wrong() {
    let domain = range(0.0, 1.6);
    // The whole text (spec 2.4; wording provisional with the variant name).
    let message = GeometryError::LatitudeOutOfRange { domain }.to_string();
    assert_eq!(
        message,
        "latitude domain [0, 1.6] rad reaches past a pole, beyond \u{b1}\u{3c0}/2"
    );
}

// `ring_radius`: a circle of latitude's radius, `radius * cos v`.

#[test]
fn ring_radius_accepts_both_ends_of_the_domain() {
    let domain = range(0.5, 1.0);
    let s = Sphere::new(world_frame(), 2.0, FULL, domain, Tolerance::default()).unwrap();
    assert_eq!(s.ring_radius(0.5), Ok(2.0 * 0.5_f64.cos()));
    assert_eq!(s.ring_radius(1.0), Ok(2.0 * 1.0_f64.cos()));
}

#[test]
fn ring_radius_refuses_one_float_outside_either_end_and_non_numbers() {
    let domain = range(0.5, 1.0);
    let s = Sphere::new(world_frame(), 2.0, FULL, domain, Tolerance::default()).unwrap();
    for v in [0.5_f64.next_down(), 1.0_f64.next_up()] {
        assert_eq!(
            s.ring_radius(v),
            Err(GeometryError::ParameterOutOfDomain {
                parameter: v,
                domain
            })
        );
    }
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match s.ring_radius(v) {
            Err(GeometryError::ParameterOutOfDomain {
                parameter,
                domain: d,
            }) => {
                assert_eq!(parameter.to_bits(), v.to_bits());
                assert_eq!(d, domain);
            }
            other => panic!("{v}: {other:?}"),
        }
    }
}

#[test]
fn ring_radius_is_the_same_at_v_and_minus_v_bit_for_bit() {
    for radius in [1e-3, 1.0, 2.5, 1e9] {
        let s = Sphere::new(
            world_frame(),
            radius,
            FULL,
            pole_to_pole(),
            Tolerance::default(),
        )
        .unwrap();
        for k in 0..=2000_u32 {
            let v = (FRAC_PI_2 * f64::from(k) / 2000.0).min(FRAC_PI_2);
            assert_eq!(
                s.ring_radius(v).unwrap().to_bits(),
                s.ring_radius(-v).unwrap().to_bits(),
                "R {radius}, v {v}"
            );
        }
        // Both poles, which are the ends of the domain.
        assert_eq!(
            s.ring_radius(FRAC_PI_2).unwrap().to_bits(),
            s.ring_radius(-FRAC_PI_2).unwrap().to_bits()
        );
    }
}

#[test]
fn ring_radius_at_a_pole_is_radius_times_the_float_cosine_not_zero() {
    let s = Sphere::new(
        world_frame(),
        4.0,
        FULL,
        pole_to_pole(),
        Tolerance::default(),
    )
    .unwrap();
    for v in [FRAC_PI_2, -FRAC_PI_2] {
        assert_eq!(s.ring_radius(v), Ok(4.0 * FRAC_PI_2.cos()));
        assert_ne!(s.ring_radius(v), Ok(0.0));
    }
}

#[test]
fn the_ring_radius_of_the_largest_sphere_at_the_equator_is_f64_max() {
    // `cos 0 = 1` exactly, so `f64::MAX * 1.0` does not overflow.
    let s = Sphere::new(
        world_frame(),
        f64::MAX,
        FULL,
        pole_to_pole(),
        Tolerance::default(),
    )
    .unwrap();
    assert_eq!(s.ring_radius(0.0), Ok(f64::MAX));
}

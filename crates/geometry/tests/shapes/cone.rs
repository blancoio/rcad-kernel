//! Behavioural tests for `Cone`. Expected values come from cones whose
//! slope is a ratio of whole numbers: `tan = 3/4` has `sin = 3/5` and
//! `cos = 4/5`, and `tan = 5/12` has `sin = 5/13` and `cos = 12/13`. The
//! arithmetic is written beside each test.

use crate::{
    assert_turn_limit, custom_tolerance_cases, invalid_radii, range, tilted_frame, world_frame,
};
use geometry::{Cone, Frame, GeometryError, ParameterRange};
use numeric::Tolerance;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const FULL: ParameterRange = ParameterRange::FULL_TURN;

/// Half-angle with `tan = 3/4`, `sin = 3/5`, `cos = 4/5`.
fn three_four() -> f64 {
    0.75_f64.atan()
}

fn cone(frame: Frame, radius: f64, half_angle: f64, u: ParameterRange, v: ParameterRange) -> Cone {
    Cone::new(frame, radius, half_angle, u, v, Tolerance::default()).unwrap()
}

/// What [`Cone::new`] says about a cone in the world frame.
fn check_new(
    radius: f64,
    half_angle: f64,
    u: ParameterRange,
    v: ParameterRange,
    tolerance: Tolerance,
) -> Result<(), GeometryError> {
    Cone::new(world_frame(), radius, half_angle, u, v, tolerance).map(|_| ())
}

/// The radius at `v`, in the order the documentation gives: this is the
/// formula whose rounding the exact-boundary tests depend on.
fn radius_at(radius: f64, half_angle: f64, v: f64) -> f64 {
    radius + v * half_angle.tan()
}

fn tolerance_with_linear(linear: f64) -> Tolerance {
    Tolerance::new(linear, Tolerance::default().angular()).unwrap()
}

// Accessors.

#[test]
fn accessors_return_what_was_given() {
    let f = tilted_frame();
    let c = cone(f, 2.5, 0.3, range(-1.0, 1.0), range(0.5, 2.0));
    assert_eq!(*c.frame(), f);
    assert_eq!(c.radius(), 2.5);
    assert_eq!(c.half_angle(), 0.3);
}

#[test]
fn the_radius_at_v_is_radius_plus_v_times_tan() {
    let c = cone(world_frame(), 2.0, three_four(), FULL, range(-1.0, 3.0));
    for v in [-1.0, 0.0, 1.0, 3.0] {
        assert_eq!(c.radius_at(v), Ok(radius_at(2.0, three_four(), v)));
    }
    // At v = 0 it is the radius itself, bit for bit.
    assert_eq!(c.radius_at(0.0), Ok(2.0));
    // About 1.25 at one end and 4.25 at the other.
    assert!((c.radius_at(-1.0).unwrap() - 1.25).abs() <= 1e-15);
    assert!((c.radius_at(3.0).unwrap() - 4.25).abs() <= 1e-15);
}

#[test]
fn the_slope_is_tan_of_the_half_angle_bit_for_bit() {
    // At 3/4 the slope `tan` and `sin / cos` round to the same f64, so the
    // test above cannot tell them apart. Which angles they differ at depends
    // on the platform's maths library, so take the first angle from 0.81 up,
    // in steps of 0.01, where some v tells the two slopes apart.
    let vs = [0.5, 1.0, 2.0, 2.7, 3.0];
    let tells_apart = |a: f64| {
        vs.iter()
            .any(|&v| 1.0 + v * a.tan() != 1.0 + v * (a.sin() / a.cos()))
    };
    let a = (0..60)
        .map(|i| 0.81 + 0.01 * f64::from(i))
        .find(|&a| tells_apart(a))
        .expect("precondition: some angle in [0.81, 1.40] tells the slopes apart");
    let c = cone(world_frame(), 1.0, a, FULL, range(0.0, 3.0));
    for v in vs {
        assert_eq!(c.radius_at(v), Ok(1.0 + v * a.tan()), "a = {a}, v = {v}");
    }
}

#[test]
fn the_radius_at_v_is_refused_outside_the_domain() {
    // v = 0 is not in [1, 2].
    let c = cone(world_frame(), 2.0, three_four(), FULL, range(1.0, 2.0));
    for v in [0.0, 1.0_f64.next_down(), 2.0_f64.next_up(), f64::NAN] {
        assert!(matches!(
            c.radius_at(v),
            Err(GeometryError::ParameterOutOfDomain { .. })
        ));
    }
    assert!(c.radius_at(1.0).is_ok());
    assert!(c.radius_at(2.0).is_ok());
}

// Constructor: what is refused.

#[test]
fn covers_at_most_one_turn() {
    assert_turn_limit(|u| check_new(1.0, three_four(), u, range(0.0, 1.0), Tolerance::default()));
}

#[test]
fn angles_are_bounded_as_for_a_circle() {
    let max = ParameterRange::MAX_ANGLE;
    let build =
        |u: ParameterRange| check_new(1.0, three_four(), u, range(0.0, 1.0), Tolerance::default());
    assert_eq!(build(range(max - 1.0, max)), Ok(()));
    assert_eq!(build(range(-max, 1.0 - max)), Ok(()));
    for domain in [
        range(max - 1.0, max.next_up()),
        range((-max).next_down(), 1.0 - max),
    ] {
        assert_eq!(
            build(domain),
            Err(GeometryError::AngleOutOfRange { domain })
        );
    }
}

#[test]
fn rejects_negative_and_non_finite_radii_but_not_zero() {
    for radius in invalid_radii() {
        let c = Cone::new(
            world_frame(),
            radius,
            three_four(),
            FULL,
            range(0.0, 1.0),
            Tolerance::default(),
        );
        assert!(
            matches!(c, Err(GeometryError::InvalidRadius { .. })),
            "{radius} gave {c:?}"
        );
    }
    for radius in [0.0, -0.0] {
        let c = Cone::new(
            world_frame(),
            radius,
            three_four(),
            FULL,
            range(0.0, 1.0),
            Tolerance::default(),
        );
        assert!(c.is_ok(), "{radius} gave {c:?}");
    }
}

#[test]
fn rejects_half_angles_that_are_no_angle_of_a_cone() {
    for half_angle in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1.0,
        -f64::MIN_POSITIVE,
        FRAC_PI_2.next_up(),
        PI,
    ] {
        let c = Cone::new(
            world_frame(),
            1.0,
            half_angle,
            FULL,
            range(0.0, 1.0),
            Tolerance::default(),
        );
        assert!(
            matches!(c, Err(GeometryError::InvalidHalfAngle { .. })),
            "{half_angle} gave {c:?}"
        );
    }
    let c = Cone::new(
        world_frame(),
        1.0,
        -1.0,
        FULL,
        range(0.0, 1.0),
        Tolerance::default(),
    );
    assert_eq!(c, Err(GeometryError::InvalidHalfAngle { half_angle: -1.0 }));
}

#[test]
fn a_half_angle_within_the_angular_tolerance_of_zero_is_a_cylinder() {
    // The comparison is `<`: exactly at the tolerance is accepted.
    let angular = 0.1;
    let t = Tolerance::new(1e-5, angular).unwrap();
    let with = |half_angle: f64| check_new(1.0, half_angle, FULL, range(0.0, 1.0), t);
    assert_eq!(with(angular), Ok(()));
    assert_eq!(with(angular.next_up()), Ok(()));
    let under = angular.next_down();
    assert_eq!(
        with(under),
        Err(GeometryError::ConeIsCylinder { half_angle: under })
    );
    assert_eq!(
        with(0.0),
        Err(GeometryError::ConeIsCylinder { half_angle: 0.0 })
    );
    assert!(matches!(
        with(-0.0),
        Err(GeometryError::ConeIsCylinder { .. })
    ));
}

#[test]
fn the_default_angular_tolerance_decides_the_cylinder_boundary() {
    let angular = Tolerance::default().angular();
    assert_eq!(angular, 1e-11);
    let with =
        |half_angle: f64| check_new(1.0, half_angle, FULL, range(0.0, 1.0), Tolerance::default());
    assert_eq!(with(angular), Ok(()));
    assert_eq!(with(angular.next_up()), Ok(()));
    assert_eq!(
        with(angular.next_down()),
        Err(GeometryError::ConeIsCylinder {
            half_angle: angular.next_down()
        })
    );
}

#[test]
fn a_half_angle_within_the_angular_tolerance_of_a_quarter_turn_is_a_plane() {
    // For a half-angle in [pi/4, pi/2], `FRAC_PI_2 - half_angle` is exact, so
    // choosing the tolerance as that difference puts the half-angle exactly
    // at the boundary, whatever the rounding of the half-angle itself.
    let at = 1.5;
    let angular = FRAC_PI_2 - at;
    assert!(angular > 0.0 && angular < 0.1);
    let t = Tolerance::new(1e-5, angular).unwrap();
    let with = |half_angle: f64| check_new(1.0, half_angle, FULL, range(0.0, 1.0), t);
    assert_eq!(with(at), Ok(()));
    assert_eq!(with(at.next_down()), Ok(()));
    let over = at.next_up();
    assert_eq!(
        with(over),
        Err(GeometryError::ConeIsPlane { half_angle: over })
    );
    assert_eq!(
        with(FRAC_PI_2),
        Err(GeometryError::ConeIsPlane {
            half_angle: FRAC_PI_2
        })
    );
}

#[test]
fn the_default_angular_tolerance_decides_the_plane_boundary() {
    // This close to a quarter turn the subtraction is exact, and floats are
    // 2.2e-16 apart. `last` is the last half-angle whose gap is not below
    // 1e-11.
    let angular = Tolerance::default().angular();
    let mut last = FRAC_PI_2 - angular;
    while FRAC_PI_2 - last < angular {
        last = last.next_down();
    }
    while FRAC_PI_2 - last.next_up() >= angular {
        last = last.next_up();
    }
    let build =
        |half_angle: f64| check_new(1.0, half_angle, FULL, range(0.0, 1.0), Tolerance::default());
    assert_eq!(build(last), Ok(()));
    for half_angle in [last.next_up(), FRAC_PI_2] {
        assert_eq!(
            build(half_angle),
            Err(GeometryError::ConeIsPlane { half_angle })
        );
    }
}

#[test]
fn rejects_ends_within_tolerance_of_each_other_along_the_surface() {
    // v in [0, 2] at cos = 4/5: the ends are 2 / 0.8 = 2.5 apart along the
    // surface. R = 100, so no radius or arc is near the tolerance. The
    // comparison is `<`.
    let slant = 2.0 / three_four().cos();
    assert!((slant - 2.5).abs() < 1e-15);
    let with = |linear: f64| {
        let t = tolerance_with_linear(linear);
        check_new(100.0, three_four(), FULL, range(0.0, 2.0), t)
    };
    assert_eq!(with(slant), Ok(()));
    assert_eq!(with(slant.next_down()), Ok(()));
    assert_eq!(
        with(slant.next_up()),
        Err(GeometryError::ExtentBelowTolerance { extent: slant })
    );
}

#[test]
fn a_cone_close_to_a_plane_may_be_lower_than_the_tolerance() {
    // tan(pi/2 - 1e-6) is 1e6 to 12 digits, so v in [0, 2e-6] takes the radius
    // from 1 to 3: a ring 2 mm wide, and 2e-6 mm high.
    let half_angle = FRAC_PI_2 - 1e-6;
    let c = cone(world_frame(), 1.0, half_angle, FULL, range(0.0, 2e-6));
    assert!((c.radius_at(2e-6).unwrap() - 3.0).abs() < 1e-9);
    // The ring is refused once it is narrower than the tolerance: 5e-12 high
    // is 5e-6 mm wide.
    let narrow = Cone::new(
        world_frame(),
        1.0,
        half_angle,
        FULL,
        range(0.0, 5e-12),
        Tolerance::default(),
    );
    assert!(matches!(
        narrow,
        Err(GeometryError::ExtentBelowTolerance { extent }) if (extent - 5e-6).abs() < 1e-14
    ));
}

#[test]
fn uses_the_callers_linear_tolerance() {
    for (extent, t, ok) in custom_tolerance_cases() {
        let with = |u: ParameterRange, v: ParameterRange| {
            Cone::new(world_frame(), 1.0, three_four(), u, v, t).is_ok()
        };
        assert_eq!(with(FULL, range(0.0, extent)), ok, "height {extent}");
        // The arc is about 1.75 * extent long here.
        assert_eq!(
            with(range(0.0, extent), range(0.0, 1.0)),
            ok,
            "arc {extent}"
        );
    }
}

#[test]
fn the_arc_at_the_larger_radius_must_be_longer_than_the_tolerance() {
    // R = 1, v in [0, 1]: the larger radius is `radius_at(1, ..)`, and over
    // u in [0, 0.5] the arc is half of it, exactly. The comparison is `<`.
    let r_end = radius_at(1.0, three_four(), 1.0);
    let arc = r_end * 0.5;
    let with = |linear: f64| {
        check_new(
            1.0,
            three_four(),
            range(0.0, 0.5),
            range(0.0, 1.0),
            tolerance_with_linear(linear),
        )
    };
    assert_eq!(with(arc), Ok(()));
    assert_eq!(with(arc.next_down()), Ok(()));
    assert_eq!(
        with(arc.next_up()),
        Err(GeometryError::ExtentBelowTolerance { extent: arc })
    );
}

#[test]
fn a_domain_whose_largest_radius_is_within_the_tolerance_is_refused() {
    // R = 0, v in [0, 2]: the largest radius is `2 * tan`, exact since 2 is a
    // power of two. At exactly the tolerance the normal is undefined on the
    // whole face (the comparison is `<=`), so it is refused.
    let r_end = radius_at(0.0, three_four(), 2.0);
    let with = |linear: f64| {
        check_new(
            0.0,
            three_four(),
            FULL,
            range(0.0, 2.0),
            tolerance_with_linear(linear),
        )
    };
    assert_eq!(
        with(r_end),
        Err(GeometryError::ExtentBelowTolerance { extent: r_end })
    );
    assert_eq!(
        with(r_end.next_up()),
        Err(GeometryError::ExtentBelowTolerance { extent: r_end })
    );
    assert_eq!(with(r_end.next_down()), Ok(()));
}

#[test]
fn a_domain_past_the_apex_is_refused() {
    // R = 0, v in [-2, 6]: the radius at the start is `-2 * tan`, exact, and
    // the start is 1.5 / 0.6 = 2.5 past the apex along the surface. Exactly
    // the tolerance past it is accepted.
    let r_start = radius_at(0.0, three_four(), -2.0);
    let past = -r_start / three_four().sin();
    assert!((past - 2.5).abs() < 1e-15);
    let with = |linear: f64| {
        let t = tolerance_with_linear(linear);
        check_new(0.0, three_four(), FULL, range(-2.0, 6.0), t)
    };
    assert_eq!(with(past), Ok(()));
    assert_eq!(with(past.next_up()), Ok(()));
    assert_eq!(
        with(past.next_down()),
        Err(GeometryError::PastApex { radius: r_start })
    );
}

#[test]
fn a_thin_cone_is_held_to_its_apex_by_distance_and_not_by_radius() {
    // At a half-angle of 1e-6 the radius 1 mm past the apex is only 1e-6,
    // below the tolerance of 1e-5. The start is still 1 mm past the apex.
    let with = |start: f64| check_new(0.0, 1e-6, FULL, range(start, 100.0), Tolerance::default());
    for start in [-1.0, -1.01e-5] {
        assert!(
            matches!(with(start), Err(GeometryError::PastApex { .. })),
            "{start}"
        );
    }
    assert_eq!(with(-0.99e-5), Ok(()));
}

#[test]
fn a_domain_covering_both_sides_of_the_apex_is_refused_by_default() {
    // R = 2, tan = 3/4: the apex is at v = -8/3. At v = -5 the radius is
    // 2 - 3.75 = -1.75.
    let c = Cone::new(
        world_frame(),
        2.0,
        three_four(),
        FULL,
        range(-5.0, 1.0),
        Tolerance::default(),
    );
    assert!(matches!(c, Err(GeometryError::PastApex { radius }) if (radius + 1.75).abs() < 1e-12));
    // Wholly beyond the apex, with a negative radius at both ends.
    let c = Cone::new(
        world_frame(),
        0.0,
        three_four(),
        FULL,
        range(-5.0, -4.0),
        Tolerance::default(),
    );
    assert!(matches!(c, Err(GeometryError::PastApex { radius }) if (radius + 3.75).abs() < 1e-12));
    // 1e-3 below the apex in v is 1.25e-3 along the surface, more than the
    // default tolerance, and 1e-6 is 1.25e-6, less.
    let with = |start: f64| {
        check_new(
            0.0,
            three_four(),
            FULL,
            range(start, 1.0),
            Tolerance::default(),
        )
    };
    assert!(matches!(with(-1e-3), Err(GeometryError::PastApex { .. })));
    assert_eq!(with(-1e-6), Ok(()));
}

#[test]
fn a_domain_may_end_at_the_apex_found_by_division() {
    // `-R / tan` is the apex only up to rounding, on either side of it. The
    // sizes go up to a kilometre, the largest a model can be.
    for (radius, half_angle) in [
        (2.0, three_four()),
        (1.0, 1e-6),
        (1e6, FRAC_PI_4),
        (1e6, FRAC_PI_2 - 1e-6),
    ] {
        let apex = -radius / half_angle.tan();
        for start in [apex, apex.next_up(), apex.next_down()] {
            let c = Cone::new(
                world_frame(),
                radius,
                half_angle,
                FULL,
                range(start, 2.0),
                Tolerance::default(),
            );
            assert!(c.is_ok(), "{start}: {c:?}");
        }
    }
}

#[test]
fn errors_are_reported_in_the_documented_order() {
    let t = Tolerance::default();
    let long = range(0.0, 7.0);
    // Half the tolerance along the surface (`0.625e-5` of height / cos), so
    // rule 6 refuses it. Rule 5 must fire first, so keep it that short.
    let flat = range(0.0, 0.5 * t.linear());
    let ok = three_four();
    let build = |radius: f64, half_angle: f64, u, v| check_new(radius, half_angle, u, v, t);
    // 1. The radius before the half-angle.
    assert!(matches!(
        build(f64::NAN, f64::NAN, long, flat),
        Err(GeometryError::InvalidRadius { .. })
    ));
    // 2. An invalid half-angle before the cylinder and plane.
    assert!(matches!(
        build(1.0, f64::NAN, long, flat),
        Err(GeometryError::InvalidHalfAngle { .. })
    ));
    // 3. The cylinder before the plane, and both before the domains.
    assert_eq!(
        build(1.0, 0.0, long, flat),
        Err(GeometryError::ConeIsCylinder { half_angle: 0.0 })
    );
    assert_eq!(
        build(1.0, FRAC_PI_2, long, flat),
        Err(GeometryError::ConeIsPlane {
            half_angle: FRAC_PI_2
        })
    );
    // The input of rule 5 does break rule 6 too: it is not vacuous.
    assert!(matches!(
        build(1.0, ok, FULL, flat),
        Err(GeometryError::ExtentBelowTolerance { .. })
    ));
    // 5. The angular domain before the height.
    assert_eq!(
        build(1.0, ok, long, flat),
        Err(GeometryError::ExceedsFullTurn { domain: long })
    );
    // 6. The length along the surface before an overflow. At 1e308 only a
    // huge tolerance makes a domain short, and `tan(1.5)` is 14.
    let high = range(1e308, 1e308 + 1e298);
    let huge = tolerance_with_linear(1e300);
    assert!(matches!(
        Cone::new(world_frame(), 0.0, 1.5, FULL, high, huge),
        Err(GeometryError::ExtentBelowTolerance { .. })
    ));
    assert_eq!(build(0.0, 1.5, FULL, high), Err(GeometryError::Overflow));
    // 7. An overflow before the apex: the radius at the start is minus
    // infinity.
    assert_eq!(
        build(0.0, 1.5, FULL, range(-1e308, 1.0)),
        Err(GeometryError::Overflow)
    );
    // 8. The apex before a radius too small.
    assert!(matches!(
        build(0.0, ok, FULL, range(-5.0, -4.0)),
        Err(GeometryError::PastApex { .. })
    ));
}

#[test]
fn a_radius_too_large_for_f64_overflows() {
    let t = Tolerance::default();
    // The radius at the end is `f64::MAX + 1e308 * tan`.
    let c = Cone::new(
        world_frame(),
        f64::MAX,
        FRAC_PI_4,
        FULL,
        range(0.0, 1e308),
        t,
    );
    assert_eq!(c, Err(GeometryError::Overflow));
    // A circumference too large for an `f64` is no reason to refuse the cone,
    // as for a cylinder: every point on it is finite.
    let c = cone(world_frame(), 1e308, three_four(), FULL, range(0.0, 1.0));
    assert_eq!(c.radius_at(0.0), Ok(1e308));
}

// Messages.

#[test]
fn the_new_errors_say_what_is_wrong() {
    let text = |e: GeometryError| e.to_string();
    let invalid = text(GeometryError::InvalidHalfAngle { half_angle: -1.5 });
    assert!(invalid.contains("-1.5") && invalid.contains("half-angle"));
    let cylinder = text(GeometryError::ConeIsCylinder { half_angle: 0.25 });
    assert!(cylinder.contains("0.25") && cylinder.contains("cylinder"));
    let plane = text(GeometryError::ConeIsPlane { half_angle: 1.5 });
    assert!(plane.contains("1.5") && plane.contains("plane"));
    let apex = text(GeometryError::PastApex { radius: -0.25 });
    assert!(apex.contains("-0.25") && apex.contains("apex"));
}

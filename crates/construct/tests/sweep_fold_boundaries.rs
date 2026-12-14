//! Part 2 of P4-17, boundaries of the fold check: a path that bends to a
//! radius at most the profile's extent toward the centre is refused, and
//! exactly equal is refused too (`bend >= 1.0` refuses, `bend < 1.0` is
//! accepted). Also where a fold is reported (the first section, then the
//! samples, in ascending parameter) and how it orders against a frame error.
//!
//! The profile is a segment across the principal normal reaching `e` toward
//! the centre of a circular path of radius `R`, so `bend = e / R` at every
//! section and sample.
//!
//! Written before the implementation (the dev adds the `SweepFolds` variant of
//! `ConstructError`, and `sweep`, `SweepLimits` of part 1). The helpers are
//! local to this file.

use construct::{ConstructError, FrameError, FrameRule, SweepLimits, sweep};
use fit::FitTolerance;
use geometry::{Circle, Frame, ParameterRange, Point3, Vector3};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve};

// ---- helpers ---------------------------------------------------------------

fn tol() -> Tolerance {
    Tolerance::default()
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn v(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3::new(x, y, z)
}

/// A degree 1 segment on `[0, 1]`.
fn segment(a: [f64; 3], b: [f64; 3]) -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        vec![p(a[0], a[1], a[2]), p(b[0], b[1], b[2])],
        vec![1.0, 1.0],
    )
    .unwrap()
}

/// A loose limit: a fold is what these tests are about, never the error.
fn loose() -> SweepLimits {
    SweepLimits {
        tolerance: FitTolerance::new(1.0e3).unwrap(),
        max_added_sections: 0,
    }
}

/// A circle about the origin in the xy plane over `[0, 1]` radians, and a
/// segment from its start (`radius`, 0, 0) toward the centre by `reach`.
fn circle_and_profile(radius: f64, reach: f64) -> (Circle, Vec<NurbsCurve>) {
    let frame = Frame::new(p(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), tol()).unwrap();
    let path = Circle::new(frame, radius, ParameterRange::new(0.0, 1.0).unwrap(), tol()).unwrap();
    (
        path,
        vec![segment([radius, 0.0, 0.0], [radius - reach, 0.0, 0.0])],
    )
}

/// The rotation-minimising rule with `x` toward the centre at the start.
fn inward() -> FrameRule {
    FrameRule::RotationMinimising {
        start: v(-1.0, 0.0, 0.0),
    }
}

fn round_trip(radius: f64, reach: f64) -> Result<(), ConstructError> {
    let (path, profile) = circle_and_profile(radius, reach);
    sweep(&profile, &path, inward(), loose(), tol()).map(|_| ())
}

fn folds(result: Result<(), ConstructError>) -> (f64, f64) {
    match result {
        Err(ConstructError::SweepFolds { parameter, bend }) => (parameter, bend),
        other => panic!("expected SweepFolds, got {other:?}"),
    }
}

// ---- the threshold: `bend >= 1.0` is refused -------------------------------

#[test]
fn a_radius_a_billionth_over_the_reach_is_accepted() {
    let e = 1.0;
    // bend = 1 / (1 + 1e-9) = 1 - 1e-9, under 1 by far more than rounding.
    round_trip(e * (1.0 + 1.0e-9), e).unwrap();
}

#[test]
fn a_radius_a_billionth_under_the_reach_folds_at_the_start() {
    let e = 1.0;
    let radius = e * (1.0 - 1.0e-9);
    let (parameter, bend) = folds(round_trip(radius, e));
    assert_eq!(parameter, 0.0);
    assert!(bend > 1.0, "bend {bend}");
    assert!((bend - e / radius).abs() <= 1.0e-12, "bend {bend}");
}

#[test]
fn a_bend_of_exactly_one_is_refused() {
    // Radius and reach equal, and powers of two so that every step of
    // `bend = d . K` is exact: |C'| = R, C'' = (-R, 0, 0), K = (-1/R, 0, 0),
    // d = (-R, 0, 0). `bend` is 1.0 with no rounding, and 1.0 is refused (`>=`).
    for radius in [0.5, 1.0, 2.0, 4.0] {
        let (parameter, bend) = folds(round_trip(radius, radius));
        assert_eq!(parameter, 0.0, "radius {radius}");
        assert!(bend >= 1.0, "radius {radius}: bend {bend}");
        assert!(bend <= 1.0 + 1.0e-12, "radius {radius}: bend {bend}");
    }
}

#[test]
fn a_reach_far_under_the_radius_and_far_over_it_are_the_two_sides() {
    // A control of the neighbourhood: half the radius is accepted, twice the
    // radius is a fold with bend 2.
    round_trip(2.0, 1.0).unwrap();
    let (parameter, bend) = folds(round_trip(1.0, 2.0));
    assert_eq!(parameter, 0.0);
    assert!((bend - 2.0).abs() <= 1.0e-12, "bend {bend}");
}

// ---- where a fold is reported ----------------------------------------------

/// A line along +y from `(1, -1, 0)` to `(1, 0, 0)`, then the quarter circle
/// of radius 1 about the origin from `(1, 0, 0)` to `(0, 1, 0)`: a degree 2
/// rational curve on `[0, 2]` with a break at 1. The line piece has weights 1,
/// the arc's middle weight is `sqrt(2) / 2` (the exact quarter circle), and
/// the tangent is continuous at the break.
fn straight_then_arc() -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0]).unwrap(),
        vec![
            p(1.0, -1.0, 0.0),
            p(1.0, -0.5, 0.0),
            p(1.0, 0.0, 0.0),
            p(1.0, 1.0, 0.0),
            p(0.0, 1.0, 0.0),
        ],
        vec![1.0, 1.0, 1.0, std::f64::consts::FRAC_1_SQRT_2, 1.0],
    )
    .unwrap()
}

#[test]
fn a_path_that_is_straight_then_bends_folds_at_the_first_section_that_bends() {
    // Sections at 0, 0.25, 0.5, 0.75 (straight, bend 0) and 1 (the break,
    // where the derivatives are the `After` side's: the arc, curvature 1).
    // The profile reaches 1.5 toward the centre, so bend = 1.5 from the
    // break on and the first section to fold is the one at 1.
    let path = straight_then_arc();
    let profile = vec![segment([1.0, -1.0, 0.0], [-0.5, -1.0, 0.0])];
    let result = sweep(&profile, &path, inward(), loose(), tol()).map(|_| ());
    let (parameter, bend) = folds(result);
    assert_eq!(parameter, 1.0);
    assert!((bend - 1.5).abs() <= 1.0e-9, "bend {bend}");
}

#[test]
fn the_same_path_is_accepted_when_the_reach_is_under_the_radius() {
    let path = straight_then_arc();
    let profile = vec![segment([1.0, -1.0, 0.0], [0.5, -1.0, 0.0])];
    sweep(&profile, &path, inward(), loose(), tol()).unwrap();
}

/// The parabola `(t, t^2)` on `[-1, 1]` as a quadratic Bezier with control
/// points `(-1, 1)`, `(0, -1)`, `(1, 1)`: `x = t`, `y = (2 s - 1)^2 = t^2`. Its
/// curvature is `2 / (1 + 4 t^2)^(3/2)`, towards +y.
fn parabola() -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(2, vec![-1.0, -1.0, -1.0, 1.0, 1.0, 1.0]).unwrap(),
        vec![p(-1.0, 1.0, 0.0), p(0.0, -1.0, 0.0), p(1.0, 1.0, 0.0)],
        vec![1.0; 3],
    )
    .unwrap()
}

#[test]
fn every_section_is_checked_before_any_sample() {
    // A segment of length 1.2 along the principal normal at the start,
    // direction (2, 1) / sqrt 5, so bend(t) = 1.2 * kappa(t). Python:
    // `[1.2*2/(1+4*t*t)**1.5 for t in (-1, -.5, 0, -.375)]` is
    // 0.2147, 0.8485, 2.4 and 1.2288. The sections are -1, -0.5, 0, 0.5, 1:
    // the first over 1 is the one at 0, with bend 2.4. The sample at -0.375
    // (bend 1.2288) is lower in t but a sample, and the samples are only
    // reached after the sections and a loft.
    let path = parabola();
    let s5 = 5.0_f64.sqrt();
    let profile = vec![segment(
        [-1.0, 1.0, 0.0],
        [-1.0 + 1.2 * 2.0 / s5, 1.0 + 1.2 / s5, 0.0],
    )];
    let rule = FrameRule::RotationMinimising {
        start: v(2.0, 1.0, 0.0),
    };
    let result = sweep(&profile, &path, rule, loose(), tol()).map(|_| ());
    let (parameter, bend) = folds(result);
    assert_eq!(parameter, 0.0);
    assert!((bend - 2.4).abs() <= 1.0e-8, "bend {bend}");
}

// ---- fold against frame errors ---------------------------------------------

/// `x = (t - c)^2`, `y = t` as a quadratic Bezier on `[0, 1]` with the
/// Bernstein coefficients of `x`: `c^2`, `c^2 - c`, `(1 - c)^2`, and of `y`:
/// `0, 0.5, 1`. Its tangent is along y exactly at `t = c`, where the
/// curvature is 2. The curvature vector points to the +x side everywhere,
/// and the fixed direction y made square to the tangent has `x' (-1, x')`
/// as its direction: toward +x for `t < c` (bend positive) and toward -x
/// for `t > c` (bend negative). `c` is a binary fraction, so the
/// coefficients are exact.
fn bent_toward_x(c: f64) -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
        vec![
            p(c * c, 0.0, 0.0),
            p(c * c - c, 0.5, 0.0),
            p((1.0 - c) * (1.0 - c), 1.0, 0.0),
        ],
        vec![1.0; 3],
    )
    .unwrap()
}

/// A segment from the start of `bent_toward_x(c)` of length `reach` along the
/// fixed direction y made square to the tangent there: the direction
/// `(-x', x'^2)` with `x' = -2c`, which is the principal normal at the start.
fn reach_along_fixed_x(c: f64, reach: f64) -> Vec<NurbsCurve> {
    let (dx, dy) = (2.0 * c, 4.0 * c * c);
    let length = dx.hypot(dy);
    vec![segment(
        [c * c, 0.0, 0.0],
        [c * c + reach * dx / length, reach * dy / length, 0.0],
    )]
}

#[test]
fn a_frame_error_is_reported_at_the_parameter_where_a_fold_would_be() {
    // c = 0.25 is a section. The fold bend at t = 0 is 0.5 * 2 / 1.25^1.5 =
    // 0.7155 (under 1); at t = 0.25 the curvature is 2, so the bend would be
    // 1.0 there, but its frame does not exist: the tangent is along the
    // fixed direction. The frame error comes first at that parameter.
    let c = 0.25;
    let path = bent_toward_x(c);
    let profile = reach_along_fixed_x(c, 0.5);
    let rule = FrameRule::FixedDirection(v(0.0, 1.0, 0.0));
    let result = sweep(&profile, &path, rule, loose(), tol());
    match result {
        Err(ConstructError::Frame(FrameError::DirectionAlongTangent { parameter })) => {
            assert_eq!(parameter, 0.25)
        }
        other => panic!("expected Frame(DirectionAlongTangent) at 0.25, got {other:?}"),
    }
}

#[test]
fn a_fold_at_a_section_comes_before_a_frame_error_at_a_later_sample() {
    // c = 5/16 is the first sample after the section 0.25. At t = 0 the bend
    // is 1 * 2 / (1 + 0.625^2)^1.5 = 1.2196 (over 1), a fold at the first
    // section, and the sections are all checked before the samples, so
    // the fold is reported and the frame error at the sample 0.3125 is not.
    let c = 0.3125;
    let path = bent_toward_x(c);
    let profile = reach_along_fixed_x(c, 1.0);
    let rule = FrameRule::FixedDirection(v(0.0, 1.0, 0.0));
    let result = sweep(&profile, &path, rule, loose(), tol()).map(|_| ());
    let (parameter, bend) = folds(result);
    assert_eq!(parameter, 0.0);
    let expected = 2.0 / (1.0_f64 + 0.625 * 0.625).powf(1.5);
    assert!(
        (bend - expected).abs() <= 1.0e-9,
        "bend {bend}, expected {expected}"
    );
}

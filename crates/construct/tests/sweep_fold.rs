//! A sweep that folds is refused (P4-17, part 2).
//!
//! The surface's derivative along the path is `|C'| (1 - d . K) T` plus parts
//! square to `T`, where `d` is the placed point's offset from the path and `K`
//! the path's curvature vector. It vanishes at `d . K = 1`. Oracles, worked out
//! here by hand:
//! - a circular path of radius `R` has `K = -x / R` (towards the centre, x the
//!   unit vector from the centre to the path), so a profile point at `a` out
//!   along `x` has `d . K = -a / R`;
//! - a circle of radius `r` about the path point reaches `r / R` towards the
//!   centre, however its arcs are cut.

use construct::{ConstructError, FrameRule, Sweep, SweepLimits, sweep};
use fit::FitTolerance;
use geometry::{Circle, Frame, Line, ParameterRange, Point3, Vector3};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve};
use std::f64::consts::{FRAC_PI_2, PI};

fn tol() -> Tolerance {
    Tolerance::default()
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn v(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3::new(x, y, z)
}

fn limits(distance: f64, added: usize) -> SweepLimits {
    SweepLimits {
        tolerance: FitTolerance::new(distance).unwrap(),
        max_added_sections: added,
    }
}

fn bezier(points: &[Point3]) -> NurbsCurve {
    let n = points.len();
    let mut knots = vec![0.0; n];
    knots.extend(vec![1.0; n]);
    NurbsCurve::new(
        KnotVector::new(n - 1, knots).unwrap(),
        points.to_vec(),
        vec![1.0; n],
    )
    .unwrap()
}

fn rmf() -> FrameRule {
    FrameRule::RotationMinimising {
        start: v(1.0, 0.0, 0.0),
    }
}

// ---------------------------------------------------------------------------
// A pipe: a circle of radius r about a circular path of radius R
// ---------------------------------------------------------------------------

/// A quarter turn about the z axis of radius `big_r`, starting at (R, 0, 0)
/// going towards +y. The profile is a circle of radius 1 about the start, in
/// the xz plane, in three arcs of 120 degrees: its control points reach 2 from
/// the centre.
fn pipe(big_r: f64, rule: FrameRule) -> Result<Sweep, ConstructError> {
    let path_frame =
        Frame::new(p(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), tol()).unwrap();
    let path = Circle::new(
        path_frame,
        big_r,
        ParameterRange::new(0.0, FRAC_PI_2).unwrap(),
        tol(),
    )
    .unwrap();
    // z = the path's tangent at the start (0, 1, 0); x = (1, 0, 0).
    let profile_frame = Frame::new(
        p(big_r, 0.0, 0.0),
        v(0.0, 1.0, 0.0),
        v(1.0, 0.0, 0.0),
        tol(),
    )
    .unwrap();
    let third = 2.0 * PI / 3.0;
    let profile: Vec<NurbsCurve> = (0..3)
        .map(|k| {
            let domain = ParameterRange::new(k as f64 * third, (k + 1) as f64 * third).unwrap();
            NurbsCurve::from_circle(&Circle::new(profile_frame, 1.0, domain, tol()).unwrap())
                .unwrap()
        })
        .collect();
    // The hull of a 120 degree arc reaches 2 from the centre.
    let reach = profile
        .iter()
        .flat_map(|c| c.control_points().iter())
        .map(|q| (q.x - big_r).hypot(q.z))
        .fold(0.0_f64, f64::max);
    assert!((reach - 2.0).abs() <= 1e-12, "hull reach {reach}");
    sweep(&profile, &path, rule, limits(1e-3, 200), tol())
}

#[test]
fn a_pipe_bending_at_one_and_a_half_radii_is_accepted_though_its_hull_reaches_two() {
    // The circle itself reaches 1 / 1.5 = 0.667 of the radius of curvature; the
    // hull, 2 / 1.5, would be refused.
    let s = pipe(1.5, rmf()).unwrap();
    assert!(s.max_error <= 1e-3);
    // Frenet puts the circle's x on the path's normal: same pipe.
    pipe(1.5, FrameRule::Frenet).unwrap();
}

#[test]
fn a_pipe_bending_at_four_fifths_of_its_radius_folds_at_the_start() {
    // At the sample on the inside the circle's offset is 1 towards the centre
    // (the middle of the second arc is at 180 degrees, exactly a knot-span
    // sample), and K = 1 / 0.8: bend = 1.25. The first section is the first
    // thing checked.
    for rule in [rmf(), FrameRule::Frenet] {
        match pipe(0.8, rule) {
            Err(ConstructError::SweepFolds { parameter, bend }) => {
                assert_eq!(parameter, 0.0, "{rule:?}");
                assert!((bend - 1.25).abs() <= 1e-9, "bend {bend}, {rule:?}");
            }
            other => panic!("expected SweepFolds, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// Which side the profile bends towards
// ---------------------------------------------------------------------------

/// The profile, in place at (1, 0, 0): `a` out along x, `h` up. It reaches
/// 3 along +x and only 0.4 along -x. Both paths below start at (1, 0, 0).
fn lopsided_profile() -> NurbsCurve {
    let a = [-0.4, 0.5, 1.5, 3.0];
    let h = [0.0, 1.0, -1.0, 0.5];
    let points: Vec<Point3> = (0..4).map(|i| p(1.0 + a[i], 0.0, h[i])).collect();
    bezier(&points)
}

/// A unit circle that curves towards -x at (1, 0, 0), centre the origin.
fn bends_towards_minus_x() -> Circle {
    let frame = Frame::new(p(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), tol()).unwrap();
    Circle::new(
        frame,
        1.0,
        ParameterRange::new(0.0, FRAC_PI_2).unwrap(),
        tol(),
    )
    .unwrap()
}

/// A unit circle that curves towards +x at (1, 0, 0), centre (2, 0, 0): it
/// starts at angle pi, going towards -y.
fn bends_towards_plus_x() -> Circle {
    let frame = Frame::new(p(2.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(-1.0, 0.0, 0.0), tol()).unwrap();
    Circle::new(
        frame,
        1.0,
        ParameterRange::new(0.0, FRAC_PI_2).unwrap(),
        tol(),
    )
    .unwrap()
}

#[test]
fn bending_towards_the_short_side_of_an_asymmetric_profile_is_accepted() {
    // Towards -x the profile reaches 0.4 of a radius of curvature 1: bend 0.4.
    let profile = lopsided_profile();
    let s = sweep(
        std::slice::from_ref(&profile),
        &bends_towards_minus_x(),
        rmf(),
        limits(1e-3, 300),
        tol(),
    )
    .unwrap();
    assert!(s.max_error <= 1e-3);
}

#[test]
fn bending_towards_the_long_side_of_the_same_profile_is_refused() {
    // Towards +x the profile reaches 3: at its end point, d . K = 3 * 1 = 3.
    let profile = lopsided_profile();
    for rule in [rmf(), FrameRule::Frenet] {
        match sweep(
            std::slice::from_ref(&profile),
            &bends_towards_plus_x(),
            rule,
            limits(1e-3, 300),
            tol(),
        ) {
            Err(ConstructError::SweepFolds { parameter, bend }) => {
                assert_eq!(parameter, 0.0, "{rule:?}");
                assert!((bend - 3.0).abs() <= 1e-9, "bend {bend}, {rule:?}");
            }
            other => panic!("expected SweepFolds, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// A straight path never folds
// ---------------------------------------------------------------------------

#[test]
fn a_straight_path_never_folds_whatever_the_profile_reaches() {
    let profile = bezier(&[
        p(0.0, 0.0, 0.0),
        p(100.0, 50.0, 1.0),
        p(-100.0, 80.0, -1.0),
        p(300.0, -200.0, 0.0),
    ]);
    let line = Line::new(
        p(0.0, 0.0, 0.0),
        v(0.0, 0.0, 1.0),
        ParameterRange::new(0.0, 5.0).unwrap(),
        tol(),
    )
    .unwrap();
    let s = sweep(
        std::slice::from_ref(&profile),
        &line,
        rmf(),
        limits(1e-6, 0),
        tol(),
    )
    .unwrap();
    assert_eq!(s.path_parameters.len(), 5);
}

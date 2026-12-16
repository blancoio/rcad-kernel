//! The checker's thresholds, each at the value, just under and just over.
//! The tolerance here is 0.125 mm, a power of two, so that a distance of
//! exactly the tolerance can be built and measured without rounding, and
//! every comparison is `<=` against the tolerance (a distance equal to it is
//! within it) and `<=` against a stated error plus the roundoff allowance.

use crate::fixtures::{self, Case, damaged, line, range, with_curve};
use crate::support::{CheckOptions, Violation, Which, intersection_violations};
use geometry::{Circle, Point3};
use intersect::SurfaceIntersection;
use numeric::Tolerance;

const TOL: f64 = 0.125;
const JUST: f64 = 1e-9;

fn tolerance() -> Tolerance {
    Tolerance::new(TOL, 1e-11).unwrap()
}

fn check(case: &Case, result: &SurfaceIntersection) -> Vec<Violation> {
    intersection_violations(
        case.first.as_ref(),
        case.second.as_ref(),
        result,
        tolerance(),
        &CheckOptions::default(),
    )
}

fn raised(case: &Case, height: f64, error: f64) -> SurfaceIntersection {
    damaged(&case.result, |curves, _| {
        curves[0] = with_curve(
            &curves[0],
            line([0.0, -10.0, height], [0.0, 1.0, 0.0], 20.0),
        );
        curves[0].error = error;
    })
}

fn off_first(found: &[Violation]) -> bool {
    found.iter().any(|v| {
        matches!(
            v,
            Violation::CurveOffSurface {
                which: Which::First,
                ..
            }
        )
    })
}

#[test]
fn a_curve_exactly_the_tolerance_off_a_surface_is_on_it() {
    let case = fixtures::plane_plane_line();
    for height in [TOL - JUST, TOL] {
        let found = check(&case, &raised(&case, height, height));
        assert!(!off_first(&found), "height {height}: {found:#?}");
    }
}

#[test]
fn a_curve_just_over_the_tolerance_off_a_surface_is_off_it() {
    let case = fixtures::plane_plane_line();
    let height = TOL + JUST;
    let found = check(&case, &raised(&case, height, height));
    assert!(off_first(&found), "{found:#?}");
}

#[test]
fn a_stated_error_may_equal_the_measured_one_and_fall_short_by_the_roundoff() {
    let case = fixtures::plane_plane_line();
    let height = 0.0625;
    for error in [height, height - 0.5 * JUST] {
        let found = check(&case, &raised(&case, height, error));
        assert!(found.is_empty(), "error {error}: {found:#?}");
    }
}

#[test]
fn a_stated_error_short_by_more_than_the_roundoff_is_rejected() {
    let case = fixtures::plane_plane_line();
    let height = 0.0625;
    let found = check(&case, &raised(&case, height, height - 2.0 * JUST));
    assert!(
        found
            .iter()
            .any(|v| matches!(v, Violation::ErrorUnderstated { curve: 0, .. })),
        "{found:#?}"
    );
}

fn arc_with_gap(gap: f64, closed: bool) -> (Case, SurfaceIntersection) {
    let case = fixtures::plane_cylinder_circle(0.0);
    let turn = std::f64::consts::TAU - gap / 2.0;
    let arc = Circle::new(
        fixtures::frame([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        2.0,
        range(0.0, turn),
        tolerance(),
    )
    .unwrap();
    let curve = {
        let mut c = fixtures::exact_curve(arc, case.first.as_ref(), case.second.as_ref(), closed);
        c.error = 0.0;
        c
    };
    let result = damaged(&case.result, |curves, _| curves[0] = curve);
    (case, result)
}

fn closed_flag_wrong(found: &[Violation]) -> bool {
    found
        .iter()
        .any(|v| matches!(v, Violation::ClosedFlagWrong { .. }))
}

#[test]
fn an_arc_whose_ends_are_closer_than_the_tolerance_is_closed() {
    let (case, closed) = arc_with_gap(TOL / 2.0, true);
    assert!(!closed_flag_wrong(&check(&case, &closed)));
    let (case, open) = arc_with_gap(TOL / 2.0, false);
    assert!(closed_flag_wrong(&check(&case, &open)));
}

#[test]
fn an_arc_whose_ends_are_farther_than_the_tolerance_is_open() {
    let (case, open) = arc_with_gap(TOL * 2.0, false);
    assert!(!closed_flag_wrong(&check(&case, &open)));
    let (case, closed) = arc_with_gap(TOL * 2.0, true);
    assert!(closed_flag_wrong(&check(&case, &closed)));
}

fn moved(case: &Case, x: f64) -> Vec<Violation> {
    let result = damaged(&case.result, |_, points| {
        points[0].point = Point3::new(x, 0.0, 3.0);
        points[0].uv_first = geometry::Point2::new(0.0, 3.0);
    });
    check(case, &result)
}

fn point_off(found: &[Violation], which: Which) -> bool {
    found
        .iter()
        .any(|v| matches!(v, Violation::PointOffSurface { which: w, .. } if *w == which))
}

#[test]
fn a_point_exactly_the_tolerance_off_a_surface_is_on_it() {
    let case = fixtures::plane_cylinder_isolated_point();
    for x in [2.0 + TOL - JUST, 2.0 + TOL] {
        let found = moved(&case, x);
        assert!(!point_off(&found, Which::First), "x {x}: {found:#?}");
        assert!(!point_off(&found, Which::Second), "x {x}: {found:#?}");
    }
}

#[test]
fn a_point_just_over_the_tolerance_off_a_surface_is_off_it() {
    let case = fixtures::plane_cylinder_isolated_point();
    let found = moved(&case, 2.0 + TOL + JUST);
    assert!(
        point_off(&found, Which::First) && point_off(&found, Which::Second),
        "{found:#?}"
    );
}

#[test]
fn a_pcurve_a_turn_below_a_partial_turn_domain_is_accepted() {
    let case = fixtures::plane_cylinder_half_turn_domain();
    let found = intersection_violations(
        case.first.as_ref(),
        case.second.as_ref(),
        &case.result,
        tolerance(),
        &CheckOptions::default(),
    );
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_pcurve_congruent_to_no_point_of_a_partial_turn_domain_is_rejected() {
    let case = fixtures::plane_cylinder_half_turn_domain();
    let result = damaged(&case.result, |curves, _| {
        let shifted = geometry::Line2::new(
            geometry::Point2::new(1.0 - std::f64::consts::TAU, 1.0),
            geometry::Vector2::new(1.0, 0.0),
            range(
                3.0 * std::f64::consts::FRAC_PI_2,
                3.0 * std::f64::consts::PI,
            ),
        )
        .unwrap();
        curves[0].pcurve_second = std::sync::Arc::new(shifted);
    });
    let found = intersection_violations(
        case.first.as_ref(),
        case.second.as_ref(),
        &result,
        tolerance(),
        &CheckOptions::default(),
    );
    assert!(
        found
            .iter()
            .any(|v| matches!(v, Violation::PcurveOutsideDomain { curve: 0, .. })),
        "{found:#?}"
    );
}

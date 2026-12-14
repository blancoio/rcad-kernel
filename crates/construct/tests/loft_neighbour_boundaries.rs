//! P4-15 part b: thresholds, orders and refusals of
//! `end_derivatives_from_surface`.
//!
//! - `SectionOffSurface`: `gap < linear` passes, `gap == linear` and above are
//!   refused, below the surface as well as above. The sites are the Greville
//!   abscissae of the given curve, ascending, so the first site over the line
//!   is the one reported.
//! - Errors come in the spec's order: `NoSegments`, `PathCountMismatch`, the
//!   bad `across` (`Geometry(InvalidDirection)`), then segment by segment the
//!   path's and the neighbour's errors, then the gap.
//! - `across` that is `(0, 0)` (either sign of zero) or not finite in either
//!   component is refused; the smallest subnormal in one component is not
//!   (the helper returns vectors, `loft_with_ends` judges their length).
//! - The one-sided derivatives follow `across` and the end: `First` takes
//!   `a > 0` as `Before` and `a < 0` as `After`, `Last` the other way round,
//!   and a zero component takes `After` except at the parameter's domain end.
//!   A side that leaves the domain is the neighbour's `SideOutOfDomain`.
//! - Two sections with the helper's tangent and curvature at both ends make a
//!   loft; one section is `TooFewSections`.
//!
//! Written before the implementation; public API only; names provisional.

use crate::common;
use crate::ends_common;

use common::*;
use construct::{
    ConstructError, EndDerivatives, LoftEnd, LoftEnds, LoftOptions, end_derivatives_from_surface,
    loft_with_ends,
};
use ends_common::*;
use geometry::{
    BoundingBox, Curve2, GeometryError, Line2, ParameterRange, Plane, Point2, Point3, Side,
    Surface, SurfaceDerivatives, Vector2, Vector3,
};
use nurbs::NurbsCurve;
use std::f64::consts::TAU;

const ENDS: [LoftEnd; 2] = [LoftEnd::First, LoftEnd::Last];

fn linear() -> f64 {
    tolerance().linear()
}

/// The plane `z = 0` (`u = x`, `v = y`), wide enough that either side of any
/// site is inside it.
fn plane() -> Plane {
    Plane::new(
        unit_frame_at(0.0),
        range(-1.0, 3.0),
        range(-1.0, 3.0),
        tolerance(),
    )
    .unwrap()
}

/// `(t, 0)` on `[0, 1]`: dyadic and exact at the ends, the only Greville sites
/// of a line.
fn path() -> Line2 {
    path_over(0.0, 1.0)
}

fn path_over(a: f64, b: f64) -> Line2 {
    Line2::new(Point2::new(0.0, 0.0), Vector2::new(1.0, 0.0), range(a, b)).unwrap()
}

fn raised_line(z0: f64, z1: f64) -> NurbsCurve {
    line_curve(p(0.0, 0.0, z0), p(1.0, 0.0, z1), 0.0, 1.0)
}

fn helper_at(
    end: LoftEnd,
    section: &[NurbsCurve],
    paths: &[&dyn Curve2],
    across: Vector2,
) -> Result<EndDerivatives, ConstructError> {
    end_derivatives_from_surface(end, section, &plane(), paths, across, true, tolerance())
}

fn up() -> Vector2 {
    Vector2::new(0.0, 1.0)
}

fn is_invalid_direction(r: &Result<EndDerivatives, ConstructError>) -> bool {
    matches!(
        r,
        Err(ConstructError::Geometry(GeometryError::InvalidDirection))
    )
}

// ---- the gap ----

#[test]
fn a_section_under_the_tolerance_from_the_surface_passes() {
    let g = next_down(linear());
    let path = path();
    for end in ENDS {
        for (z0, z1) in [(g, g), (0.0, g), (g, 0.0), (-g, g)] {
            let got = helper_at(end, &[raised_line(z0, z1)], &[&path], up());
            assert!(got.is_ok(), "{end:?} ({z0:e}, {z1:e}): {:?}", got.err());
        }
    }
}

#[test]
fn a_section_at_the_tolerance_is_refused_with_its_gap_and_site() {
    let path = path();
    for end in ENDS {
        for g in [linear(), next_up(linear()), 2.0 * linear()] {
            // Only the first site is over by g.
            match helper_at(end, &[raised_line(g, 0.0)], &[&path], up()) {
                Err(ConstructError::SectionOffSurface {
                    segment: 0,
                    parameter,
                    gap,
                }) => {
                    assert_eq!(parameter, 0.0);
                    assert_eq!(gap.to_bits(), g.to_bits());
                }
                other => panic!("{end:?} first site, gap {g:e}: {other:?}"),
            }
            // Only the last site is over: it is the one reported.
            match helper_at(end, &[raised_line(0.0, g)], &[&path], up()) {
                Err(ConstructError::SectionOffSurface {
                    segment: 0,
                    parameter,
                    gap,
                }) => {
                    assert_eq!(parameter, 1.0);
                    assert_eq!(gap.to_bits(), g.to_bits());
                }
                other => panic!("{end:?} last site, gap {g:e}: {other:?}"),
            }
        }
    }
}

#[test]
fn the_gap_is_the_distance_below_as_well_as_above() {
    let path = path();
    let g = linear();
    for end in ENDS {
        assert!(matches!(
            helper_at(end, &[raised_line(-g, 0.0)], &[&path], up()),
            Err(ConstructError::SectionOffSurface { segment: 0, .. })
        ));
    }
}

#[test]
fn the_gap_is_measured_in_x_and_in_y() {
    // Off by the tolerance in x, then in y: the path says (t, 0).
    let path = path();
    let g = linear();
    for (dx, dy) in [(g, 0.0), (0.0, g)] {
        let c = line_curve(p(dx, dy, 0.0), p(1.0 + dx, dy, 0.0), 0.0, 1.0);
        assert!(matches!(
            helper_at(LoftEnd::First, &[c], &[&path], up()),
            Err(ConstructError::SectionOffSurface { segment: 0, .. })
        ));
    }
}

#[test]
fn the_off_surface_segment_is_named() {
    let first = line_curve(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), 0.0, 1.0);
    let second = line_curve(p(1.0, 0.0, 0.0), p(2.0, 0.0, 2.0 * linear()), 1.0, 2.0);
    let (a, b) = (path(), path_over(1.0, 2.0));
    match helper_at(LoftEnd::Last, &[first, second], &[&a, &b], up()) {
        Err(ConstructError::SectionOffSurface {
            segment: 1,
            parameter,
            ..
        }) => assert_eq!(parameter, 2.0),
        other => panic!("{other:?}"),
    }
}

// ---- the order of the errors ----

#[test]
fn an_empty_section_is_no_segments_before_anything_else() {
    let a = path();
    assert!(matches!(
        helper_at(LoftEnd::First, &[], &[], up()),
        Err(ConstructError::NoSegments)
    ));
    // Even with paths, a zero across and nothing else right.
    assert!(matches!(
        helper_at(LoftEnd::Last, &[], &[&a], Vector2::new(0.0, 0.0)),
        Err(ConstructError::NoSegments)
    ));
}

#[test]
fn the_number_of_paths_must_equal_the_number_of_segments() {
    let a = path();
    let section = [raised_line(0.0, 0.0), raised_line(0.0, 0.0)];
    for end in ENDS {
        for (paths, found) in [(vec![&a as &dyn Curve2], 1), (vec![], 0)] {
            match helper_at(end, &section, &paths, up()) {
                Err(ConstructError::PathCountMismatch {
                    expected: 2,
                    found: f,
                }) => assert_eq!(f, found),
                other => panic!("{found} paths: {other:?}"),
            }
        }
        let three = [&a as &dyn Curve2, &a, &a];
        assert!(matches!(
            helper_at(end, &section, &three, up()),
            Err(ConstructError::PathCountMismatch {
                expected: 2,
                found: 3
            })
        ));
        // Equal counts pass.
        let two = [&a as &dyn Curve2, &a];
        assert!(!matches!(
            helper_at(end, &section, &two, up()),
            Err(ConstructError::PathCountMismatch { .. })
        ));
    }
}

#[test]
fn the_path_count_is_checked_before_across_and_before_the_section_is_measured() {
    let a = path();
    // A section far off the surface, no matching paths: the count comes first.
    assert!(matches!(
        helper_at(LoftEnd::First, &[raised_line(5.0, 5.0)], &[&a, &a], up()),
        Err(ConstructError::PathCountMismatch {
            expected: 1,
            found: 2
        })
    ));
    // And before a zero across.
    assert!(matches!(
        helper_at(
            LoftEnd::First,
            &[raised_line(0.0, 0.0)],
            &[&a, &a],
            Vector2::new(0.0, 0.0)
        ),
        Err(ConstructError::PathCountMismatch { .. })
    ));
}

#[test]
fn across_is_checked_before_the_section_is_measured() {
    let a = path();
    assert!(is_invalid_direction(&helper_at(
        LoftEnd::Last,
        &[raised_line(5.0, 5.0)],
        &[&a],
        Vector2::new(0.0, 0.0)
    )));
}

#[test]
fn an_across_that_is_zero_or_not_finite_is_invalid_direction() {
    let a = path();
    for end in ENDS {
        for across in [
            Vector2::new(0.0, 0.0),
            Vector2::new(-0.0, 0.0),
            Vector2::new(0.0, -0.0),
            Vector2::new(-0.0, -0.0),
            Vector2::new(f64::NAN, 1.0),
            Vector2::new(1.0, f64::NAN),
            Vector2::new(0.0, f64::INFINITY),
            Vector2::new(f64::NEG_INFINITY, 0.0),
            Vector2::new(f64::INFINITY, f64::NEG_INFINITY),
        ] {
            let got = helper_at(end, &[raised_line(0.0, 0.0)], &[&a], across);
            assert!(is_invalid_direction(&got), "{end:?} {across:?}: {got:?}");
        }
    }
}

#[test]
fn the_smallest_subnormal_in_one_component_is_not_refused() {
    let a = path();
    let tiny = f64::from_bits(1);
    for end in ENDS {
        for across in [
            Vector2::new(0.0, tiny),
            Vector2::new(tiny, 0.0),
            Vector2::new(-tiny, 0.0),
            Vector2::new(0.0, -tiny),
        ] {
            let got = helper_at(end, &[raised_line(0.0, 0.0)], &[&a], across);
            assert!(got.is_ok(), "{end:?} {across:?}: {:?}", got.err());
        }
    }
}

#[test]
fn errors_are_reported_for_the_first_segment_that_has_one() {
    let first_off = line_curve(p(0.0, 0.0, 1.0), p(1.0, 0.0, 1.0), 0.0, 1.0);
    let second = line_curve(p(1.0, 0.0, 0.0), p(2.0, 0.0, 0.0), 1.0, 2.0);
    let (a, b) = (path(), path_over(1.0, 2.0));
    // A path of the second segment that does not cover its domain.
    let short = path_over(1.0, 1.5);
    // Segment 0 is off the surface, segment 1 has a path error: segment 0 first.
    match helper_at(
        LoftEnd::First,
        &[first_off, second.clone()],
        &[&a, &short],
        up(),
    ) {
        Err(ConstructError::SectionOffSurface { segment: 0, .. }) => {}
        other => panic!("{other:?}"),
    }
    // Segment 0 is fine, segment 1's path is short: a geometry error.
    let first = line_curve(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), 0.0, 1.0);
    assert!(matches!(
        helper_at(
            LoftEnd::First,
            &[first.clone(), second.clone()],
            &[&a, &short],
            up()
        ),
        Err(ConstructError::Geometry(_))
    ));
    // Both fine.
    assert!(helper_at(LoftEnd::First, &[first, second], &[&a, &b], up()).is_ok());
}

#[test]
fn a_path_that_leaves_the_neighbour_is_a_geometry_error() {
    // The path runs to x = 5, outside the plane's u in [-1, 3]; the section
    // follows it, so only the neighbour can object.
    let wide = Line2::new(
        Point2::new(0.0, 0.0),
        Vector2::new(5.0, 0.0),
        range(0.0, 1.0),
    )
    .unwrap();
    let c = line_curve(p(0.0, 0.0, 0.0), p(5.0, 0.0, 0.0), 0.0, 1.0);
    for end in ENDS {
        assert!(
            matches!(
                helper_at(end, std::slice::from_ref(&c), &[&wide], up()),
                Err(ConstructError::Geometry(
                    GeometryError::ParameterOutOfDomain { .. }
                ))
            ),
            "{end:?}"
        );
    }
}

// ---- the sides ----

/// A sphere piece with `v` in `domain`, section at latitude `phi0` (the end of
/// the domain it touches), and the helper's result for `across` at `end`.
fn on_sphere(
    end: LoftEnd,
    domain: (f64, f64),
    phi0: f64,
    across: Vector2,
) -> Result<EndDerivatives, ConstructError> {
    let eq = equator();
    let dom = eq.domain();
    let path = Line2::new(Point2::new(dom.start(), phi0), Vector2::new(1.0, 0.0), dom).unwrap();
    let sphere = Sphere::new(eq.clone(), p(0.0, 0.0, 0.0), R, range(domain.0, domain.1));
    end_derivatives_from_surface(
        end,
        &[at_latitude(&eq, phi0)],
        &sphere,
        &[&path as &dyn Curve2],
        across,
        true,
        tolerance(),
    )
}

#[test]
fn the_side_of_the_neighbour_in_v_follows_across_and_the_end() {
    // (end, neighbour's v domain, across.v, ok): the section is at v = 0 of
    // [0, 1] or at v = 0 of [-1, 0], so at the domain's start or its end.
    let cases = [
        (LoftEnd::First, (0.0, 1.0), -LAMBDA, true), // a < 0: After, at the start
        (LoftEnd::First, (0.0, 1.0), LAMBDA, false), // a > 0: Before, at the start
        (LoftEnd::First, (-1.0, 0.0), LAMBDA, true), // Before, at the end
        (LoftEnd::First, (-1.0, 0.0), -LAMBDA, false), // After, at the end
        (LoftEnd::Last, (0.0, 1.0), LAMBDA, true),   // a > 0: After, at the start
        (LoftEnd::Last, (0.0, 1.0), -LAMBDA, false), // a < 0: Before, at the start
        (LoftEnd::Last, (-1.0, 0.0), -LAMBDA, true), // Before, at the end
        (LoftEnd::Last, (-1.0, 0.0), LAMBDA, false), // After, at the end
    ];
    for (end, domain, across_v, ok) in cases {
        let got = on_sphere(end, domain, 0.0, Vector2::new(0.0, across_v));
        if ok {
            assert!(
                got.is_ok(),
                "{end:?} {domain:?} {across_v}: {:?}",
                got.err()
            );
        } else {
            match got {
                Err(ConstructError::Geometry(GeometryError::SideOutOfDomain { .. })) => {}
                other => panic!("{end:?} {domain:?} {across_v}: {other:?}"),
            }
        }
    }
}

#[test]
fn the_side_in_u_follows_across_and_the_end_and_a_zero_takes_the_plain_side() {
    // The sphere's u domain is [0, TAU] and the section's sites run from 0 to
    // TAU: a side out of the domain fails at the first site that has one. v is
    // taken inside (First: Before at the domain's end, Last: After at its start).
    let cases = [
        // (end, across.u, the site that fails, its side)
        (LoftEnd::First, 0.5, Some((0.0, Side::Before))),
        (LoftEnd::First, -0.5, Some((TAU, Side::After))),
        (LoftEnd::Last, 0.5, Some((TAU, Side::After))),
        (LoftEnd::Last, -0.5, Some((0.0, Side::Before))),
        // A zero component: After, except at the domain's end where it is
        // Before: no failure, either sign of zero.
        (LoftEnd::First, 0.0, None),
        (LoftEnd::First, -0.0, None),
        (LoftEnd::Last, 0.0, None),
        (LoftEnd::Last, -0.0, None),
    ];
    for (end, a, fails) in cases {
        let domain = match end {
            LoftEnd::First => (-1.0, 0.0),
            LoftEnd::Last => (0.0, 1.0),
        };
        let got = on_sphere(end, domain, 0.0, Vector2::new(a, LAMBDA));
        match (fails, got) {
            (None, Ok(_)) => {}
            (
                Some((at, side)),
                Err(ConstructError::Geometry(GeometryError::SideOutOfDomain {
                    parameter,
                    side: s,
                })),
            ) => {
                assert_eq!(parameter, at, "{end:?} a {a}");
                assert_eq!(s, side, "{end:?} a {a}");
            }
            (want, got) => panic!("{end:?} a {a}: wanted {want:?}, got {got:?}"),
        }
    }
}

#[test]
fn a_zero_component_of_either_sign_gives_the_same_vectors() {
    for end in ENDS {
        let domain = match end {
            LoftEnd::First => (-1.0, 0.0),
            LoftEnd::Last => (0.0, 1.0),
        };
        let a = on_sphere(end, domain, 0.0, Vector2::new(0.0, LAMBDA)).unwrap();
        let b = on_sphere(end, domain, 0.0, Vector2::new(-0.0, LAMBDA)).unwrap();
        for (x, y) in a.first[0].iter().zip(&b.first[0]) {
            assert!(
                x.x == y.x && x.y == y.y && x.z == y.z,
                "{end:?}: {x:?} {y:?}"
            );
        }
    }
}

// ---- end to end: the fewest sections ----

/// Two sections of the sphere at latitude 0 and 1, the helper at both ends
/// (the neighbour below the first and above the last).
fn both_ends() -> (Vec<Vec<NurbsCurve>>, LoftEnds) {
    let eq = equator();
    let dom = eq.domain();
    let path_at =
        |phi: f64| Line2::new(Point2::new(dom.start(), phi), Vector2::new(1.0, 0.0), dom).unwrap();
    let (s0, s1) = (at_latitude(&eq, 0.0), at_latitude(&eq, 1.0));
    let below = Sphere::new(eq.clone(), p(0.0, 0.0, 0.0), R, range(-1.0, 0.0));
    let above = Sphere::new(eq.clone(), p(0.0, 0.0, 0.0), R, range(1.0, 2.0));
    let across = Vector2::new(0.0, LAMBDA);
    let (p0, p1) = (path_at(0.0), path_at(1.0));
    let first = end_derivatives_from_surface(
        LoftEnd::First,
        std::slice::from_ref(&s0),
        &below,
        &[&p0 as &dyn Curve2],
        across,
        true,
        tolerance(),
    )
    .unwrap();
    let last = end_derivatives_from_surface(
        LoftEnd::Last,
        std::slice::from_ref(&s1),
        &above,
        &[&p1 as &dyn Curve2],
        across,
        true,
        tolerance(),
    )
    .unwrap();
    (
        vec![vec![s0], vec![s1]],
        LoftEnds {
            first: Some(first),
            last: Some(last),
        },
    )
}

#[test]
fn two_sections_with_the_helpers_tangent_and_curvature_at_both_ends_make_a_loft() {
    let (sections, ends) = both_ends();
    let l = loft_with_ends(&sections, &ends, LoftOptions::default(), tolerance()).unwrap();
    assert_eq!(l.surfaces.len(), 1);
    let surface = &l.surfaces[0];
    let dom = surface.u_domain();
    // Both sections are met.
    let eq = equator();
    for (v, phi) in [
        (surface.v_domain().start(), 0.0),
        (surface.v_domain().end(), 1.0),
    ] {
        let want = at_latitude(&eq, phi);
        for u in spaced(dom.start(), dom.end(), 8) {
            let got = surface.point_at(u, v).unwrap();
            let there = want.point_at(u).unwrap();
            assert!((got - there).length() <= 1e-12 * 4.0, "u {u}, v {v}");
        }
    }
}

#[test]
fn one_section_is_too_few_sections_even_with_the_helpers_vectors() {
    let (sections, ends) = both_ends();
    match loft_with_ends(&sections[..1], &ends, LoftOptions::default(), tolerance()) {
        Err(ConstructError::TooFewSections { count: 1 }) => {}
        other => panic!("{:?}", other.err()),
    }
}

// ---- a partial that is not finite ----

/// The plane `z = 0`, except that one partial, `S_v` or `S_vv`, has a `z`
/// component that is not finite while its `x` and `y` are.
struct BadZ {
    plane: Plane,
    /// The partial `(0, j)` with the bad `z`.
    j: usize,
    z: f64,
}

impl BadZ {
    fn spoil(&self, d: SurfaceDerivatives) -> Result<SurfaceDerivatives, GeometryError> {
        let order = if d.get(2, 0).is_some() { 2 } else { 1 };
        SurfaceDerivatives::from_fn(d.point(), order, |i, j| {
            let v = d.get(i, j).unwrap_or(Vector3::new(0.0, 0.0, 0.0));
            if (i, j) == (0, self.j) {
                Vector3::new(v.x, v.y, self.z)
            } else {
                v
            }
        })
    }
}

impl Surface for BadZ {
    fn u_domain(&self) -> ParameterRange {
        self.plane.u_domain()
    }
    fn v_domain(&self) -> ParameterRange {
        self.plane.v_domain()
    }
    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.plane.evaluate(u, v)
    }
    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.spoil(self.plane.derivatives(u, v, order)?)
    }
    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.plane.normal(u, v)
    }
    fn derivatives_from(
        &self,
        u: f64,
        v: f64,
        order: usize,
        u_side: Side,
        v_side: Side,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.spoil(self.plane.derivatives_from(u, v, order, u_side, v_side)?)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.plane.bounding_box()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[test]
fn a_first_derivative_with_only_its_z_not_finite_is_overflow() {
    let path = path();
    for end in ENDS {
        for z in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            for curvature in [false, true] {
                let neighbour = BadZ {
                    plane: plane(),
                    j: 1,
                    z,
                };
                let got = end_derivatives_from_surface(
                    end,
                    &[raised_line(0.0, 0.0)],
                    &neighbour,
                    &[&path],
                    up(),
                    curvature,
                    tolerance(),
                );
                assert!(
                    matches!(got, Err(ConstructError::Geometry(GeometryError::Overflow))),
                    "{end:?} z = {z} curvature {curvature}: {got:?}"
                );
            }
        }
    }
}

#[test]
fn a_second_derivative_with_only_its_z_not_finite_is_overflow() {
    let path = path();
    for end in ENDS {
        for z in [f64::INFINITY, f64::NAN] {
            let neighbour = BadZ {
                plane: plane(),
                j: 2,
                z,
            };
            let section = [raised_line(0.0, 0.0)];
            let got = end_derivatives_from_surface(
                end,
                &section,
                &neighbour,
                &[&path],
                up(),
                true,
                tolerance(),
            );
            assert!(
                matches!(got, Err(ConstructError::Geometry(GeometryError::Overflow))),
                "{end:?} z = {z}: {got:?}"
            );
            // Without curvature the second partial is not asked for.
            let got = end_derivatives_from_surface(
                end,
                &section,
                &neighbour,
                &[&path],
                up(),
                false,
                tolerance(),
            );
            assert!(got.is_ok(), "{end:?} z = {z}: {got:?}");
        }
    }
}

// ---- Display ----

#[test]
fn the_new_errors_read_as_one_sentence() {
    assert_eq!(
        ConstructError::PathCountMismatch {
            expected: 2,
            found: 3
        }
        .to_string(),
        "3 paths were given for a section of 2 segments"
    );
    assert_eq!(
        ConstructError::SectionOffSurface {
            segment: 1,
            parameter: 0.5,
            gap: 0.25
        }
        .to_string(),
        "segment 1 of the section is 0.25 from the neighbouring surface at parameter 0.5"
    );
}

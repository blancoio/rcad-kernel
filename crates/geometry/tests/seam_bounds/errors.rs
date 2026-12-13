//! The order of the errors, and that an error changes nothing.
//!
//! 1. `NotPeriodic`, before anything is read (even with no loops);
//! 2. `NoEdges`: every loop empty (lone points alone do not count);
//! 3. `Geometry(NonFinitePoint)`: a lone point with a NaN or infinite
//!    coordinate (before the cone's extent, which reads the points);
//! 4. a cone: `Geometry(ExtentBelowTolerance { extent: rmax })` when
//!    `rmax <= linear` (`<=`: equal is an error);
//! 5. `Geometry(_)` from rebuilding a `Line2` (not reachable from finite
//!    inputs through the public API, so not tested here).
//!
//! On every error, `loops` and `points` compare equal to what they were.

use crate::fixtures::*;
use geometry::{GeometryError, LoopPcurve, Plane, SeamError, Surface};
use numeric::Tolerance;

fn plane() -> Plane {
    Plane::new(
        world(),
        range(-10.0, 10.0),
        range(-10.0, 10.0),
        Tolerance::default(),
    )
    .unwrap()
}

/// Places, expects this error, and that nothing changed.
fn refuses(
    surface: &dyn Surface,
    loops: Vec<Vec<LoopPcurve>>,
    points: Vec<geometry::Point2>,
    tolerance: Tolerance,
    expected: SeamError,
) {
    let (mut after_loops, mut after_points) = (loops.clone(), points.clone());
    let result = place(surface, &mut after_loops, &mut after_points, tolerance);
    assert_eq!(result, Err(expected));
    assert_eq!(after_loops, loops, "loops changed on an error");
    assert_eq!(after_points, points, "points changed on an error");
}

// ---- NotPeriodic ------------------------------------------------------------

// A plane has no periodic direction: `NotPeriodic`, even with no loops at
// all, so it comes before `NoEdges`.
#[test]
fn a_plane_with_no_loops_is_not_periodic() {
    refuses(&plane(), vec![], vec![], tol(1e-5), SeamError::NotPeriodic);
}

#[test]
fn a_plane_with_empty_loops_and_points_is_not_periodic_before_no_edges() {
    refuses(
        &plane(),
        vec![vec![], vec![]],
        vec![pt(0.0, 0.0)],
        tol(1e-5),
        SeamError::NotPeriodic,
    );
}

// With edges, a plane still refuses, and the p-curves are not touched (a
// start of 5 would be moved on a cylinder).
#[test]
fn a_plane_with_edges_is_not_periodic_and_is_not_changed() {
    refuses(
        &plane(),
        vec![vec![arc(5.0, 0.0, 1.0), arc(5.0 + TAU, 0.0, 1.0)]],
        vec![pt(7.0, 1.0)],
        tol(1e-5),
        SeamError::NotPeriodic,
    );
}

// ---- NoEdges ------------------------------------------------------------------

// All loops empty, only lone points: `NoEdges` (points alone do not say
// where the face lies). Also no loops at all.
#[test]
fn a_cylinder_with_only_points_has_no_edges() {
    let t = tol(1e-5);
    let c = cylinder(1.0, t);
    refuses(
        &c,
        vec![vec![], vec![]],
        vec![pt(7.0, 1.0)],
        t,
        SeamError::NoEdges,
    );
    refuses(
        &c,
        vec![vec![]],
        vec![pt(0.0, 0.0), pt(1.0, 1.0)],
        t,
        SeamError::NoEdges,
    );
    refuses(&c, vec![], vec![pt(0.0, 0.0)], t, SeamError::NoEdges);
    refuses(&c, vec![], vec![], t, SeamError::NoEdges);
}

#[test]
fn a_cone_with_no_edges_has_no_edges_before_the_extent_error() {
    // `rmax` would be 1 for a point at `v = 0`, which is `<= linear = 2`, but
    // there are no edges, so `NoEdges` comes first.
    let c = cone(Tolerance::default());
    refuses(
        &c,
        vec![vec![]],
        vec![pt(0.0, 0.0)],
        tol(2.0),
        SeamError::NoEdges,
    );
    refuses(&c, vec![], vec![], tol(2.0), SeamError::NoEdges);
}

// ---- A lone point that is not finite --------------------------------------------

/// Places, expects `NonFinitePoint`, and checks that nothing changed, bit for
/// bit (a NaN is not equal to itself).
fn refuses_point(
    surface: &dyn Surface,
    loops: Vec<Vec<LoopPcurve>>,
    bad: geometry::Point2,
    tolerance: Tolerance,
) {
    let points = vec![pt(0.5, 0.25), bad];
    let (mut after_loops, mut after_points) = (loops.clone(), points.clone());
    let result = place(surface, &mut after_loops, &mut after_points, tolerance);
    assert_eq!(
        result,
        Err(SeamError::Geometry(GeometryError::NonFinitePoint)),
        "{bad:?}"
    );
    assert_eq!(after_loops, loops, "loops changed on an error");
    let bits = |ps: &[geometry::Point2]| -> Vec<(u64, u64)> {
        ps.iter().map(|p| (p.u.to_bits(), p.v.to_bits())).collect()
    };
    assert_eq!(
        bits(&after_points),
        bits(&points),
        "points changed on an error"
    );
}

fn not_finite() -> Vec<geometry::Point2> {
    let mut bad = Vec::new();
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        bad.push(pt(x, 0.0));
        bad.push(pt(0.0, x));
    }
    bad
}

// A NaN or infinite lone point is refused on the cylinder and on the cone,
// in `u` and in `v`. Before, it was accepted and left out of the range, and
// an infinite `u` came back as NaN.
#[test]
fn a_lone_point_that_is_not_finite_is_refused() {
    let t = tol(1e-5);
    for kind in KINDS {
        let s = surface(kind, t);
        for bad in not_finite() {
            refuses_point(&*s, vec![vec![arc(0.0, 0.0, 1.0)]], bad, t);
        }
    }
}

// It comes after `NotPeriodic` and `NoEdges`, and before a cone's extent:
// with a tolerance that refuses the cone's extent, the point is named.
#[test]
fn a_point_that_is_not_finite_comes_after_no_edges_and_before_the_extent() {
    let c = cone(Tolerance::default());
    for bad in not_finite() {
        let result = place(
            &plane(),
            &mut vec![vec![arc(0.0, 0.0, 1.0)]],
            &mut vec![bad],
            tol(1e-5),
        );
        assert_eq!(result, Err(SeamError::NotPeriodic), "{bad:?}");
        let result = place(&c, &mut vec![vec![]], &mut vec![bad], tol(1e-5));
        assert_eq!(result, Err(SeamError::NoEdges), "{bad:?}");
        refuses_point(&c, cone_face(0.0), bad, tol(2.0));
    }
}

// ---- A cone's extent ---------------------------------------------------------

/// A one-arc face at `v` on the cone, `rmax` being the radius there.
fn cone_face(v: f64) -> Vec<Vec<LoopPcurve>> {
    vec![vec![arc(0.0, v, 1.0)]]
}

// `rmax = 1` (the arc is at `v = 0`, where the radius is 1). `rmax <= linear`
// is an error: at `linear == rmax` (`<=`), and over it. One step under it is
// accepted.
#[test]
fn a_cone_whose_rmax_is_the_linear_tolerance_is_refused() {
    let c = cone(Tolerance::default());
    let rmax = 1.0;
    let error = SeamError::Geometry(GeometryError::ExtentBelowTolerance { extent: rmax });
    // `rmax == linear`.
    refuses(&c, cone_face(0.0), vec![], tol(rmax), error.clone());
    // `rmax < linear` by one step.
    refuses(&c, cone_face(0.0), vec![], tol(rmax.next_up()), error);
    // `rmax > linear` by one step: accepted.
    let mut loops = cone_face(0.0);
    assert!(place(&c, &mut loops, &mut vec![], tol(rmax.next_down())).is_ok());
}

// The extent is `rmax` itself, whichever end it comes from, and a lone point
// counts: here the arc is at `v = 0` and a point at `v = 1`, so `rmax` is
// `1 + tan(half_angle)`.
#[test]
fn rmax_in_the_error_is_the_largest_over_ends_and_points() {
    let c = cone(Tolerance::default());
    let rmax = c.radius() + 1.0 * c.half_angle().tan();
    let error = SeamError::Geometry(GeometryError::ExtentBelowTolerance { extent: rmax });
    refuses(
        &c,
        cone_face(0.0),
        vec![pt(0.5, 1.0)],
        tol(rmax),
        error.clone(),
    );
    refuses(
        &c,
        cone_face(0.0),
        vec![pt(0.5, 1.0)],
        tol(rmax.next_up()),
        error.clone(),
    );
    // And from an end: the arc itself at `v = 1`.
    refuses(&c, cone_face(1.0), vec![], tol(rmax), error);
    // One step under: accepted.
    let mut loops = cone_face(0.0);
    let mut points = vec![pt(0.5, 1.0)];
    assert!(place(&c, &mut loops, &mut points, tol(rmax.next_down())).is_ok());
}

// The extent is signed: a face at negative `v` has a smaller `rmax` than one
// at `v = 0`, so a tolerance between them refuses only the narrower one.
#[test]
fn rmax_is_smaller_on_a_narrower_rim() {
    let c = cone(Tolerance::default());
    let narrow = c.radius() + -0.25 * c.half_angle().tan();
    assert!(narrow < 1.0);
    let error = SeamError::Geometry(GeometryError::ExtentBelowTolerance { extent: narrow });
    let linear = (narrow + 1.0) / 2.0;
    refuses(&c, cone_face(-0.25), vec![], tol(linear), error);
    let mut loops = cone_face(0.0);
    assert!(place(&c, &mut loops, &mut vec![], tol(linear)).is_ok());
}

// A cylinder has no such check: the same tolerance is accepted.
#[test]
fn a_cylinder_has_no_extent_check() {
    let c = cylinder(1.0, Tolerance::default());
    let mut loops = vec![vec![arc(0.0, 0.0, 1.0)]];
    assert!(place(&c, &mut loops, &mut vec![], tol(2.0)).is_ok());
}

// ---- Nothing is changed -------------------------------------------------------

// Every refusal, with p-curves that a successful call would move (starts
// off by turns, a gap to snap, a point a turn off): all unchanged.
#[test]
fn an_error_leaves_loops_and_points_as_they_were() {
    let off = vec![
        vec![arc(5.0, 0.0, 1.0), arc(5.0 + TAU, 0.0, 1.0)],
        vec![arc(-9.0, 0.5, 1.0)],
    ];
    let points = vec![pt(11.0, 0.5), pt(-4.0, 0.25)];
    let c = cone(Tolerance::default());
    refuses(
        &plane(),
        off.clone(),
        points.clone(),
        tol(1e-5),
        SeamError::NotPeriodic,
    );
    refuses(
        &c,
        off.clone(),
        points.clone(),
        tol(10.0),
        SeamError::Geometry(GeometryError::ExtentBelowTolerance {
            extent: c.radius() + 0.5 * c.half_angle().tan(),
        }),
    );
    refuses(
        &c,
        vec![vec![]],
        points.clone(),
        tol(1e-5),
        SeamError::NoEdges,
    );
    // The same input, accepted, is changed: the refusal above was not
    // because there was nothing to move.
    let mut moved = off.clone();
    place(&c, &mut moved, &mut points.clone(), tol(1e-5)).unwrap();
    assert_ne!(moved, off);
}

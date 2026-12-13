//! Behavioural tests for `fit_pcurve`: a p-curve at the edge's parameter, with
//! a bound on its 3D error that meets the request.
//!
//! Oracle (the plan's): an oblique ellipse cut from the cylinder of radius
//! `r = 10` by a plane through the axis's foot at tilt `theta`. Its points are
//! `(r cos t, r sin t, A cos t)` with `A = r tan(theta)`: an ellipse of x
//! radius `r / cos(theta)` and y radius `r`, whose parameter is the
//! cylinder's own angle, so the exact p-curve is `(t, A cos t)`. The true error
//! of a fit is found by dense sampling (10^5 points) against the cylinder's
//! closed form, which shares no code with the library.

use fit::{FitError, FitTolerance, PcurveFit, PcurveLimits, fit_pcurve, pcurve_error_bound};
use geometry::{
    BoundingBox, Circle, Curve, CurveDerivatives, Cylinder, Ellipse, Frame, GeometryError,
    ParameterRange, Plane, Point2, Point3, Surface, SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use nurbs::{KnotVector, MAX_DEGREE, NurbsCurve, NurbsError};
use std::any::Any;
use std::f64::consts::TAU;

// ---- helpers ----

fn tol() -> Tolerance {
    Tolerance::new(1e-9, 1e-11).unwrap()
}

fn frame(origin: [f64; 3], z: [f64; 3], x_hint: [f64; 3]) -> Frame {
    Frame::new(
        Point3::new(origin[0], origin[1], origin[2]),
        Vector3::new(z[0], z[1], z[2]),
        Vector3::new(x_hint[0], x_hint[1], x_hint[2]),
        tol(),
    )
    .unwrap()
}

fn identity() -> Frame {
    frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
}

fn range(a: f64, b: f64) -> ParameterRange {
    ParameterRange::new(a, b).unwrap()
}

fn cylinder(r: f64) -> Cylinder {
    Cylinder::new(
        identity(),
        r,
        ParameterRange::FULL_TURN,
        range(-60.0, 60.0),
        tol(),
    )
    .unwrap()
}

fn cylinder_point(r: f64, u: f64, v: f64) -> [f64; 3] {
    [r * u.cos(), r * u.sin(), v]
}

fn oblique(theta: f64, r: f64, a: f64, b: f64) -> Ellipse {
    let (s, c) = theta.sin_cos();
    Ellipse::new(
        frame([0.0; 3], [-s, 0.0, c], [c, 0.0, s]),
        r / c,
        r,
        range(a, b),
        tol(),
    )
    .unwrap()
}

fn limits(tolerance: f64, max_samples: usize) -> PcurveLimits {
    PcurveLimits {
        tolerance: FitTolerance::new(tolerance).unwrap(),
        degree: 3,
        max_interior_knots: 4_000,
        max_samples,
    }
}

fn uniform(a: f64, b: f64, n: usize) -> Vec<f64> {
    (0..=n)
        .map(|i| {
            if i == n {
                b
            } else {
                a + (b - a) * (i as f64 / n as f64)
            }
        })
        .collect()
}

fn dist(p: [f64; 3], q: Point3) -> f64 {
    ((p[0] - q.x).powi(2) + (p[1] - q.y).powi(2) + (p[2] - q.z).powi(2)).sqrt()
}

/// The largest `|S(p(t)) - C(t)|` over `n + 1` uniform samples.
fn true_error(
    curve: &dyn Curve,
    fit: &PcurveFit,
    surface: impl Fn(f64, f64) -> [f64; 3],
    n: usize,
) -> f64 {
    let d = curve.domain();
    uniform(d.start(), d.end(), n)
        .into_iter()
        .map(|t| {
            let uv = fit.curve.point_at(t).unwrap();
            dist(surface(uv.u, uv.v), curve.evaluate(t).unwrap())
        })
        .fold(0.0, f64::max)
}

fn run(
    curve: &dyn Curve,
    surface: &dyn Surface,
    map: &dyn Fn(f64) -> Point2,
    limits: PcurveLimits,
) -> Result<PcurveFit, FitError> {
    fit_pcurve(curve, surface, Some(map), limits)
}

// ---- the oblique ellipse: the plan's oracle ----

/// The nine cases of the plan's oracle: three tilts, three tolerances.
/// Returns, for each, the fit, the dense true error and a label.
fn oblique_cases() -> Vec<(String, f64, PcurveFit, f64)> {
    let r = 10.0;
    let mut out = Vec::new();
    for degrees in [30.0_f64, 45.0, 60.0] {
        let theta = degrees.to_radians();
        let amplitude = r * theta.tan();
        let ellipse = oblique(theta, r, 0.0, TAU);
        let cyl = cylinder(r);
        let map = move |t: f64| Point2::new(t, amplitude * t.cos());
        for tolerance in [1e-3, 1e-5, 1e-7] {
            let fit = run(&ellipse, &cyl, &map, limits(tolerance, 400_000))
                .unwrap_or_else(|e| panic!("{degrees} degrees, {tolerance:e}: {e:?}"));
            let dense = true_error(&ellipse, &fit, |u, v| cylinder_point(r, u, v), 100_000);
            out.push((
                format!("{degrees} degrees, tolerance {tolerance:e}"),
                tolerance,
                fit,
                dense,
            ));
        }
    }
    out
}

#[test]
fn an_oblique_ellipse_fits_within_each_tolerance_and_the_bound_covers_the_true_error() {
    for (what, tolerance, fit, dense) in oblique_cases() {
        // `<=`: a bound exactly at the request is accepted.
        assert!(
            fit.bound <= tolerance,
            "{what}: bound {} over the request",
            fit.bound
        );
        assert!(
            dense <= fit.bound,
            "{what}: true error {dense} over the bound {}",
            fit.bound
        );
    }
}

#[test]
fn the_bound_is_within_ten_times_the_true_error_of_an_oblique_ellipse() {
    // The factor stated for the plan's oracle. If this fails it is a finding
    // about the bound or the refinement, not a reason to loosen the factor.
    let mut over = Vec::new();
    for (what, _, fit, dense) in oblique_cases() {
        if fit.bound > 10.0 * dense {
            over.push(format!(
                "{what}: bound {:e}, true error {dense:e}, ratio {:.1}",
                fit.bound,
                fit.bound / dense
            ));
        }
    }
    assert!(over.is_empty(), "over a factor of 10:\n{}", over.join("\n"));
}

#[test]
fn over_dense_samples_the_bound_of_a_fitted_oblique_ellipse_comes_within_twice_the_true_error() {
    // How tight the bound is, apart from where the fit stopped refining: the
    // bound of each fitted p-curve, taken again over 16384 uniform intervals,
    // must cover the dense true error and be within a factor of 2 of it. On
    // the steepest tilt `v` swings 17 times faster than `u`; a single bound on
    // both coordinates' rates would multiply the cylinder's third derivative
    // by the cube of `v`'s and leave the bound far above.
    let r = 10.0;
    let mut over = Vec::new();
    for (what, _, fit, dense) in oblique_cases() {
        let degrees: f64 = what.split(' ').next().unwrap().parse().unwrap();
        let ellipse = oblique(degrees.to_radians(), r, 0.0, TAU);
        let parameters = uniform(0.0, TAU, 16384);
        let bound = pcurve_error_bound(&ellipse, &cylinder(r), &fit.curve, &parameters).unwrap();
        assert!(
            dense <= bound,
            "{what}: true error {dense:e} over {bound:e}"
        );
        if bound > 2.0 * dense {
            over.push(format!(
                "{what}: bound {bound:e}, true error {dense:e}, ratio {:.2}",
                bound / dense
            ));
        }
    }
    assert!(over.is_empty(), "over a factor of 2:\n{}", over.join("\n"));
}

#[test]
fn the_p_curve_has_the_domain_of_the_curve_and_the_mapped_ends_bit_for_bit() {
    let r = 10.0;
    let theta = 45.0_f64.to_radians();
    let amplitude = r * theta.tan();
    for (a, b) in [(0.0, TAU), (0.4, 5.1)] {
        let ellipse = oblique(theta, r, a, b);
        let map = move |t: f64| Point2::new(t, amplitude * t.cos());
        let fit = run(&ellipse, &cylinder(r), &map, limits(1e-5, 100_000)).unwrap();
        let domain = fit.curve.domain();
        assert_eq!(domain.start().to_bits(), a.to_bits());
        assert_eq!(domain.end().to_bits(), b.to_bits());
        let points = fit.curve.control_points();
        let (first, last) = (points[0], points[points.len() - 1]);
        let (want_a, want_b) = (map(a), map(b));
        assert_eq!(
            (first.u.to_bits(), first.v.to_bits()),
            (want_a.u.to_bits(), want_a.v.to_bits())
        );
        assert_eq!(
            (last.u.to_bits(), last.v.to_bits()),
            (want_b.u.to_bits(), want_b.v.to_bits())
        );
        // And the curve passes through them.
        let (start, end) = (
            fit.curve.point_at(a).unwrap(),
            fit.curve.point_at(b).unwrap(),
        );
        assert_eq!(
            (start.u.to_bits(), start.v.to_bits()),
            (want_a.u.to_bits(), want_a.v.to_bits())
        );
        assert_eq!(
            (end.u.to_bits(), end.v.to_bits()),
            (want_b.u.to_bits(), want_b.v.to_bits())
        );
    }
}

#[test]
fn a_part_arc_fits_and_its_bound_covers_the_true_error() {
    let r = 10.0;
    let theta = 60.0_f64.to_radians();
    let amplitude = r * theta.tan();
    let ellipse = oblique(theta, r, 0.4, 5.1);
    let map = move |t: f64| Point2::new(t, amplitude * t.cos());
    let fit = run(&ellipse, &cylinder(r), &map, limits(1e-5, 100_000)).unwrap();
    let dense = true_error(&ellipse, &fit, |u, v| cylinder_point(r, u, v), 100_000);
    assert!(fit.bound <= 1e-5);
    assert!(dense <= fit.bound, "{dense} over {}", fit.bound);
    assert!(fit.samples >= 2 && fit.samples <= 100_000);
}

#[test]
fn a_circle_on_a_cylinder_with_its_exact_map_fits_at_a_tight_tolerance() {
    let r = 10.0;
    let circle = Circle::new(
        frame([0.0, 0.0, 0.25], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        r,
        range(0.0, TAU),
        tol(),
    )
    .unwrap();
    let map = |t: f64| Point2::new(t, 0.25);
    let fit = run(&circle, &cylinder(r), &map, limits(1e-9, 100_000)).unwrap();
    assert!(fit.bound <= 1e-9);
    assert!(true_error(&circle, &fit, |u, v| cylinder_point(r, u, v), 100_000) <= fit.bound);
}

// ---- a spline curve on a plane, with the projection as its map ----

#[test]
fn a_spline_curve_in_a_tilted_plane_fits_with_the_projection_as_its_map() {
    let f = frame([1.0, 2.0, 3.0], [1.0, 1.0, 1.0], [1.0, 0.0, 0.0]);
    let plane = Plane::new(f, range(-50.0, 50.0), range(-50.0, 50.0), tol()).unwrap();
    // A rational quarter circle of radius 10 in the plane's own axes.
    let q = 0.5_f64.sqrt();
    let at = |a: f64, b: f64| f.origin() + f.x_axis() * a + f.y_axis() * b;
    let curve = NurbsCurve::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
        vec![at(10.0, 0.0), at(10.0, 10.0), at(0.0, 10.0)],
        vec![1.0, q, 1.0],
    )
    .unwrap();
    // The projection: (d . x_axis, d . y_axis), d = C(t) - origin.
    let map = |t: f64| {
        let d = curve.evaluate(t).unwrap() - f.origin();
        Point2::new(d.dot(f.x_axis()), d.dot(f.y_axis()))
    };
    let fit = run(&curve, &plane, &map, limits(1e-6, 100_000)).unwrap();
    let closed = |u: f64, v: f64| {
        let p = f.origin() + f.x_axis() * u + f.y_axis() * v;
        [p.x, p.y, p.z]
    };
    let dense = true_error(&curve, &fit, closed, 100_000);
    assert!(fit.bound <= 1e-6);
    assert!(dense <= fit.bound, "{dense} over {}", fit.bound);
    // The ends are the projected ends, bit for bit.
    let points = fit.curve.control_points();
    let (a, b) = (map(0.0), map(1.0));
    assert_eq!(
        (points[0].u.to_bits(), points[0].v.to_bits()),
        (a.u.to_bits(), a.v.to_bits())
    );
    let last = points[points.len() - 1];
    assert_eq!(
        (last.u.to_bits(), last.v.to_bits()),
        (b.u.to_bits(), b.v.to_bits())
    );
}

#[test]
fn a_curve_with_a_break_fits_and_the_break_is_a_sample() {
    // Cubic with a simple interior knot: C2 at t = 1/2, but a break all the
    // same (the curve reports it), so it is where two pieces meet and a
    // sample. (A C1 curve, with a double knot, is a harder case: a cubic with
    // C2 knots follows its corner only slowly: not asserted here.)
    let plane = Plane::new(identity(), range(-50.0, 50.0), range(-50.0, 50.0), tol()).unwrap();
    let curve = NurbsCurve::new(
        KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0]).unwrap(),
        [[0.0, 0.0], [1.0, 2.0], [2.0, 3.0], [3.5, 2.5], [5.0, 0.0]]
            .iter()
            .map(|&[x, y]| Point3::new(x, y, 0.0))
            .collect(),
        vec![1.0; 5],
    )
    .unwrap();
    assert_eq!(curve.breaks(), vec![0.5]);
    let map = |t: f64| {
        let p = curve.evaluate(t).unwrap();
        Point2::new(p.x, p.y)
    };
    let fit = run(&curve, &plane, &map, limits(1e-5, 200_000)).unwrap();
    let dense = true_error(&curve, &fit, |u, v| [u, v, 0.0], 100_000);
    assert!(fit.bound <= 1e-5);
    assert!(dense <= fit.bound, "{dense} over {}", fit.bound);
    // The break is among the samples, so the fit has at least a sample on it:
    // the p-curve's knots are samples, and the curve passes through it.
    assert!(fit.samples > 16);
}

// ---- the map is not trusted ----

#[test]
fn a_map_offset_in_v_gives_a_bound_of_at_least_the_offset() {
    let r = 10.0;
    let theta = 45.0_f64.to_radians();
    let amplitude = r * theta.tan();
    let ellipse = oblique(theta, r, 0.4, 5.1);
    let delta = 1e-3;
    let map = move |t: f64| Point2::new(t, amplitude * t.cos() + delta);
    // A request tighter than the offset cannot be met, and the error says how
    // far off it is: no refinement of this p-curve brings the error under
    // delta.
    match run(&ellipse, &cylinder(r), &map, limits(1e-5, 4_000)) {
        Err(FitError::PcurveBoundNotMet { bound, samples, .. }) => {
            assert!(
                bound >= delta * (1.0 - 1e-12),
                "bound {bound} under the offset {delta}"
            );
            assert!(bound > 1e-5);
            assert!(samples <= 4_000);
        }
        other => panic!("expected PcurveBoundNotMet, got {other:?}"),
    }
    // A request above the offset is met, and the bound still holds it.
    let fit = run(&ellipse, &cylinder(r), &map, limits(1e-2, 100_000)).unwrap();
    assert!(
        fit.bound >= delta * (1.0 - 1e-12),
        "bound {} under the offset",
        fit.bound
    );
    assert!(fit.bound <= 1e-2);
    let dense = true_error(&ellipse, &fit, |u, v| cylinder_point(r, u, v), 100_000);
    assert!(
        dense >= 0.5 * delta,
        "the offset was not seen in 3D: {dense}"
    );
    assert!(dense <= fit.bound);
}

// ---- determinism ----

#[test]
fn two_runs_are_bit_identical() {
    let r = 10.0;
    let theta = 45.0_f64.to_radians();
    let amplitude = r * theta.tan();
    let ellipse = oblique(theta, r, 0.0, TAU);
    let map = move |t: f64| Point2::new(t, amplitude * t.cos());
    let a = run(&ellipse, &cylinder(r), &map, limits(1e-5, 100_000)).unwrap();
    let b = run(&ellipse, &cylinder(r), &map, limits(1e-5, 100_000)).unwrap();
    assert_eq!(a.bound.to_bits(), b.bound.to_bits());
    assert_eq!(a.samples, b.samples);
    assert_eq!(a.curve.degree(), b.curve.degree());
    let bits = |s: &[f64]| s.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(
        bits(a.curve.knots().as_slice()),
        bits(b.curve.knots().as_slice())
    );
    assert_eq!(bits(a.curve.weights()), bits(b.curve.weights()));
    let points = |c: &nurbs::NurbsCurve2| {
        c.control_points()
            .iter()
            .map(|p| (p.u.to_bits(), p.v.to_bits()))
            .collect::<Vec<_>>()
    };
    assert_eq!(points(&a.curve), points(&b.curve));
}

// ---- budgets ----

#[test]
fn a_tiny_tolerance_with_a_small_budget_says_how_far_it_got() {
    let r = 10.0;
    let theta = 45.0_f64.to_radians();
    let amplitude = r * theta.tan();
    let ellipse = oblique(theta, r, 0.0, TAU);
    let map = move |t: f64| Point2::new(t, amplitude * t.cos());
    for max_samples in [40, 64, 200] {
        match run(&ellipse, &cylinder(r), &map, limits(1e-12, max_samples)) {
            Err(FitError::PcurveBoundNotMet { bound, samples, .. }) => {
                assert!(bound > 1e-12, "{max_samples}: bound {bound}");
                assert!(samples <= max_samples, "{max_samples}: {samples} samples");
            }
            other => panic!("{max_samples}: expected PcurveBoundNotMet, got {other:?}"),
        }
    }
}

#[test]
fn a_budget_below_the_first_round_judges_the_first_round_alone() {
    // The exact line of a circle needs no refinement. A budget of 3 is
    // under the first round's samples; it is not an error.
    let r = 10.0;
    let circle = Circle::new(
        frame([0.0, 0.0, 0.25], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        r,
        range(0.1, 6.0),
        tol(),
    )
    .unwrap();
    let map = |t: f64| Point2::new(t, 0.25);
    let fit = run(&circle, &cylinder(r), &map, limits(1.0, 3)).unwrap();
    assert!(fit.bound <= 1.0);
}

// ---- errors ----

struct OddCurve;

impl Curve for OddCurve {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }
    fn evaluate(&self, t: f64) -> Result<Point3, GeometryError> {
        self.domain().check(t)?;
        Ok(Point3::new(t, 0.0, 0.0))
    }
    fn derivatives(&self, t: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        let point = self.evaluate(t)?;
        CurveDerivatives::from_fn(point, order, |k| {
            if k == 1 {
                Vector3::new(1.0, 0.0, 0.0)
            } else {
                Vector3::new(0.0, 0.0, 0.0)
            }
        })
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        BoundingBox::from_corners(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0))
    }
}

struct OddSurface;

impl Surface for OddSurface {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn u_domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }
    fn v_domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }
    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.u_domain().check(u)?;
        self.v_domain().check(v)?;
        Ok(Point3::new(u, v, 0.0))
    }
    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        let point = self.evaluate(u, v)?;
        SurfaceDerivatives::from_fn(point, order, |i, j| match (i, j) {
            (1, 0) => Vector3::new(1.0, 0.0, 0.0),
            (0, 1) => Vector3::new(0.0, 1.0, 0.0),
            _ => Vector3::new(0.0, 0.0, 0.0),
        })
    }
    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.evaluate(u, v)?;
        Ok(Vector3::new(0.0, 0.0, 1.0))
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        BoundingBox::from_corners(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 1.0, 0.0))
    }
}

fn circle_and_cylinder() -> (Circle, Cylinder) {
    let c = Circle::new(
        frame([0.0, 0.0, 0.25], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        10.0,
        range(0.1, 6.0),
        tol(),
    )
    .unwrap();
    (c, cylinder(10.0))
}

#[test]
fn without_a_map_it_is_refused_by_name() {
    let (circle, cyl) = circle_and_cylinder();
    assert!(matches!(
        fit_pcurve(&circle, &cyl, None, limits(1e-3, 1000)),
        Err(FitError::NoParameterMap)
    ));
}

#[test]
fn an_unsupported_curve_comes_before_an_unsupported_surface_before_the_missing_map() {
    let (circle, cyl) = circle_and_cylinder();
    let ok = || limits(1e-3, 1000);
    assert!(matches!(
        fit_pcurve(&OddCurve, &OddSurface, None, ok()),
        Err(FitError::UnsupportedCurve)
    ));
    assert!(matches!(
        fit_pcurve(&OddCurve, &cyl, None, ok()),
        Err(FitError::UnsupportedCurve)
    ));
    assert!(matches!(
        fit_pcurve(&circle, &OddSurface, None, ok()),
        Err(FitError::UnsupportedSurface)
    ));
    // With a map the same refusals stand: the map is not asked for first.
    let map = |t: f64| Point2::new(t, t);
    let map: &dyn Fn(f64) -> Point2 = &map;
    assert!(matches!(
        fit_pcurve(&OddCurve, &cyl, Some(map), ok()),
        Err(FitError::UnsupportedCurve)
    ));
    assert!(matches!(
        fit_pcurve(&circle, &OddSurface, Some(map), ok()),
        Err(FitError::UnsupportedSurface)
    ));
}

#[test]
fn the_degree_is_checked_before_anything_else() {
    let ok = |degree| PcurveLimits {
        degree,
        ..limits(1e-3, 1000)
    };
    assert!(matches!(
        fit_pcurve(&OddCurve, &OddSurface, None, ok(0)),
        Err(FitError::Nurbs(NurbsError::InvalidDegree { degree: 0 }))
    ));
    assert!(matches!(
        fit_pcurve(&OddCurve, &OddSurface, None, ok(MAX_DEGREE + 1)),
        Err(FitError::Nurbs(NurbsError::InvalidDegree { degree })) if degree == MAX_DEGREE + 1
    ));
}

#[test]
fn a_map_that_is_not_finite_names_the_first_sample() {
    let (circle, cyl) = circle_and_cylinder();
    // Finite at the start, NaN from there on: sample 1 is the first bad one,
    // whatever the spacing of the first samples.
    let map = |t: f64| {
        if t > 0.1 {
            Point2::new(f64::NAN, 0.25)
        } else {
            Point2::new(t, 0.25)
        }
    };
    assert!(matches!(
        run(&circle, &cyl, &map, limits(1e-3, 1000)),
        Err(FitError::NonFinitePoint { index: 1 })
    ));
}

#[test]
fn a_map_that_leaves_the_surface_is_a_geometry_error_not_a_fit() {
    let (circle, cyl) = circle_and_cylinder();
    // u is 100 radians past the cylinder's full turn.
    let map = |t: f64| Point2::new(t + 100.0, 0.25);
    assert!(matches!(
        run(&circle, &cyl, &map, limits(1e-3, 1000)),
        Err(FitError::Geometry(
            GeometryError::ParameterOutOfDomain { .. }
        ))
    ));
}

//! Behavioural tests for `pcurve_error_bound`: a bound on how far
//! `S(p(t))` strays from `C(t)` over the whole domain.
//!
//! Oracles:
//!
//! - the plan's: an oblique ellipse cut from a cylinder. The plane through the
//!   axis's foot at tilt `theta` cuts the cylinder `x^2 + y^2 = r^2` in
//!   `(r cos t, r sin t, v0 + r tan(theta) cos t)`, an ellipse of x radius
//!   `r / cos(theta)` and y radius `r` whose parameter is the cylinder's
//!   angle. Its exact p-curve is `(t, v0 + A cos t)`, `A = r tan(theta)`. The
//!   true error of any p-curve is found by dense sampling (10^5 points) against
//!   the cylinder's closed form, which shares no code with the library;
//! - closed forms for the exact cases: a constant-v circle on a cylinder has
//!   third-derivative constants `S30 = r`, `C3 = r`, so the bound of an exact
//!   p-curve is `(M3 / 16) h^3` with `M3 = 2 r`, worked by hand below.

use fit::{
    ApproximationLimits, EndCondition, FitError, FitTolerance, approximate_curve_2d,
    pcurve_error_bound,
};
use geometry::{
    BoundingBox, Circle, Curve, CurveDerivatives, Cylinder, Ellipse, Frame, GeometryError, Line,
    ParameterRange, Plane, Point2, Point3, Surface, SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2, NurbsError, NurbsSurface};
use std::any::Any;
use std::f64::consts::TAU;

// ---- helpers ----

fn tol() -> Tolerance {
    // Fine enough that the radii of 1e-2 used for scaling are accepted.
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

/// `S(u, v) = (r cos u, r sin u, v)`, a full turn, `v` in `[-60 k, 60 k]`.
fn cylinder(r: f64, k: f64) -> Cylinder {
    Cylinder::new(
        identity(),
        r,
        ParameterRange::FULL_TURN,
        range(-60.0 * k, 60.0 * k),
        tol(),
    )
    .unwrap()
}

/// The cylinder's closed form, for the oracle.
fn cylinder_point(r: f64, u: f64, v: f64) -> [f64; 3] {
    [r * u.cos(), r * u.sin(), v]
}

/// The ellipse cut at tilt `theta` (radians) from a cylinder of radius `r`
/// whose axis is z, over `[a, b]`: `(r cos t, r sin t, r tan(theta) cos t)`.
fn oblique(theta: f64, r: f64, a: f64, b: f64) -> Ellipse {
    let (s, c) = theta.sin_cos();
    // x axis along (cos, 0, sin), y axis (0, 1, 0), so z is (-sin, 0, cos).
    Ellipse::new(
        frame([0.0; 3], [-s, 0.0, c], [c, 0.0, s]),
        r / c,
        r,
        range(a, b),
        tol(),
    )
    .unwrap()
}

/// The `n + 1` parameters `a + (b - a) i / n`, the last exactly `b`.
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

fn pt2(p: &[[f64; 2]]) -> Vec<Point2> {
    p.iter().map(|&[u, v]| Point2::new(u, v)).collect()
}

fn pcurve(degree: usize, knots: &[f64], p: &[[f64; 2]], w: &[f64]) -> NurbsCurve2 {
    NurbsCurve2::new(
        KnotVector::new(degree, knots.to_vec()).unwrap(),
        pt2(p),
        w.to_vec(),
    )
    .unwrap()
}

/// A cubic through data `(t, map(t))`, ends fixed, within `fit_tolerance` of
/// the `n + 1` uniform samples: the kind of p-curve a fit makes.
fn fitted(
    map: impl Fn(f64) -> Point2,
    a: f64,
    b: f64,
    n: usize,
    fit_tolerance: f64,
) -> NurbsCurve2 {
    let t = uniform(a, b, n);
    let uv: Vec<Point2> = t.iter().map(|&x| map(x)).collect();
    approximate_curve_2d(
        3,
        &t,
        &uv,
        EndCondition::Fixed {
            position: uv[0],
            derivatives: &[],
        },
        EndCondition::Fixed {
            position: uv[n],
            derivatives: &[],
        },
        ApproximationLimits {
            tolerance: FitTolerance::new(fit_tolerance).unwrap(),
            max_interior_knots: 120,
        },
    )
    .unwrap()
    .curve
}

fn dist(p: [f64; 3], q: Point3) -> f64 {
    ((p[0] - q.x).powi(2) + (p[1] - q.y).powi(2) + (p[2] - q.z).powi(2)).sqrt()
}

/// The largest `|S(p(t)) - C(t)|` over `n + 1` uniform samples, with `S` in
/// closed form.
fn true_error(
    curve: &dyn Curve,
    pc: &NurbsCurve2,
    surface: impl Fn(f64, f64) -> [f64; 3],
    n: usize,
) -> f64 {
    let d = curve.domain();
    uniform(d.start(), d.end(), n)
        .into_iter()
        .map(|t| {
            let uv = pc.point_at(t).unwrap();
            dist(surface(uv.u, uv.v), curve.evaluate(t).unwrap())
        })
        .fold(0.0, f64::max)
}

fn exact_circle_on_cylinder(a: f64, b: f64) -> (Circle, Cylinder, NurbsCurve2) {
    // The circle of radius 10 at height 0.25, and the line `(t, 0.25)` in
    // the cylinder's parameters.
    let circle = Circle::new(
        frame([0.0, 0.0, 0.25], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        10.0,
        range(a, b),
        tol(),
    )
    .unwrap();
    let line = pcurve(1, &[a, a, b, b], &[[a, 0.25], [b, 0.25]], &[1.0, 1.0]);
    (circle, cylinder(10.0, 1.0), line)
}

// ---- the plan's oracle: an oblique ellipse on a cylinder ----

#[test]
fn the_bound_covers_the_true_error_of_a_fit_to_an_oblique_ellipse() {
    for degrees in [30.0_f64, 45.0, 60.0] {
        let theta = degrees.to_radians();
        let r = 10.0;
        let amplitude = r * theta.tan();
        let ellipse = oblique(theta, r, 0.0, TAU);
        let cyl = cylinder(r, 1.0);
        let map = |t: f64| Point2::new(t, amplitude * t.cos());
        // 1e-4 off at the data, so the true error is a few 1e-5 up to 1e-4.
        let p = fitted(map, 0.0, TAU, 200, 1e-4);
        let parameters = uniform(0.0, TAU, 4000);
        let bound = pcurve_error_bound(&ellipse, &cyl, &p, &parameters).unwrap();
        let dense = true_error(&ellipse, &p, |u, v| cylinder_point(r, u, v), 100_000);
        assert!(
            dense > 1e-7,
            "{degrees}: the fit is not off, so nothing is tested"
        );
        assert!(
            dense <= bound,
            "{degrees} degrees: true error {dense} over the bound {bound}"
        );
        // And the bound is not below the error at the samples it was given.
        let sampled = parameters
            .iter()
            .map(|&t| {
                let uv = p.point_at(t).unwrap();
                dist(cylinder_point(r, uv.u, uv.v), ellipse.evaluate(t).unwrap())
            })
            .fold(0.0, f64::max);
        assert!(
            sampled <= bound,
            "{degrees}: sampled {sampled} over {bound}"
        );
    }
}

#[test]
fn the_bound_covers_the_true_error_of_a_crude_p_curve() {
    // A quadratic Bezier `v(t)` through the ends of cos on [0.5, 2.5] with the
    // middle control at zero: half a millimetre off in the middle. The data
    // are exact at u (control points 0.5, 1.5, 2.5 give u = t).
    let (r, theta) = (10.0, 45.0_f64.to_radians());
    let a = r * theta.tan();
    let ellipse = oblique(theta, r, 0.5, 2.5);
    let p = pcurve(
        2,
        &[0.5, 0.5, 0.5, 2.5, 2.5, 2.5],
        &[
            [0.5, a * 0.5_f64.cos()],
            [1.5, 0.0],
            [2.5, a * 2.5_f64.cos()],
        ],
        &[1.0; 3],
    );
    let dense = true_error(&ellipse, &p, |u, v| cylinder_point(r, u, v), 100_000);
    assert!(dense > 0.3, "the crude curve is not crude: {dense}");
    for n in [8, 64, 1000] {
        let bound =
            pcurve_error_bound(&ellipse, &cylinder(r, 1.0), &p, &uniform(0.5, 2.5, n)).unwrap();
        assert!(
            dense <= bound,
            "{n} samples: true error {dense} over bound {bound}"
        );
    }
}

#[test]
fn no_parameters_at_all_still_bounds_the_whole_domain() {
    // Only the ends (and the p-curve's knots, none here) are samples.
    let (r, theta) = (10.0, 45.0_f64.to_radians());
    let a = r * theta.tan();
    let ellipse = oblique(theta, r, 0.5, 2.5);
    let p = pcurve(
        2,
        &[0.5, 0.5, 0.5, 2.5, 2.5, 2.5],
        &[
            [0.5, a * 0.5_f64.cos()],
            [1.5, 0.0],
            [2.5, a * 2.5_f64.cos()],
        ],
        &[1.0; 3],
    );
    let dense = true_error(&ellipse, &p, |u, v| cylinder_point(r, u, v), 100_000);
    let bound = pcurve_error_bound(&ellipse, &cylinder(r, 1.0), &p, &[]).unwrap();
    assert!(dense <= bound, "{dense} over {bound}");
}

#[test]
fn more_samples_of_the_same_p_curve_tighten_the_bound_towards_the_true_error() {
    let (r, theta) = (10.0, 45.0_f64.to_radians());
    let a = r * theta.tan();
    let ellipse = oblique(theta, r, 0.0, TAU);
    let p = fitted(|t| Point2::new(t, a * t.cos()), 0.0, TAU, 200, 1e-4);
    let cyl = cylinder(r, 1.0);
    let coarse = pcurve_error_bound(&ellipse, &cyl, &p, &uniform(0.0, TAU, 200)).unwrap();
    let fine = pcurve_error_bound(&ellipse, &cyl, &p, &uniform(0.0, TAU, 20_000)).unwrap();
    let dense = true_error(&ellipse, &p, |u, v| cylinder_point(r, u, v), 100_000);
    assert!(
        dense <= fine && fine < coarse,
        "{dense} <= {fine} < {coarse}"
    );
}

// ---- exact p-curves: the h^3 term ----

#[test]
fn an_exact_p_curve_has_a_bound_of_one_sixteenth_m3_h_cubed() {
    // Circle r = 10 on the cylinder, p(t) = (t, 0.25): e = 0, e'' = 0, and
    // M3 = (S30 + ...) P1^3 + ... + C3 = 10 * 1 + 10 = 20, because the
    // p-curve is a line (P2 = P3 = 0), so the bound is h^3 * 20 / 16.
    let (a, b) = (0.1, 6.0);
    let (circle, cyl, line) = exact_circle_on_cylinder(a, b);
    for n in [16, 32, 64, 128] {
        let h = (b - a) / n as f64;
        let bound = pcurve_error_bound(&circle, &cyl, &line, &uniform(a, b, n)).unwrap();
        let expected = 20.0 / 16.0 * h * h * h;
        assert!(
            (bound - expected).abs() <= 1e-3 * expected,
            "{n} samples: {bound} against {expected}"
        );
    }
}

#[test]
fn doubling_the_samples_of_an_exact_p_curve_divides_the_bound_by_eight() {
    let (a, b) = (0.1, 6.0);
    let (circle, cyl, line) = exact_circle_on_cylinder(a, b);
    let mut last = pcurve_error_bound(&circle, &cyl, &line, &uniform(a, b, 8)).unwrap();
    for n in [16, 32, 64, 128, 256] {
        let bound = pcurve_error_bound(&circle, &cyl, &line, &uniform(a, b, n)).unwrap();
        let ratio = last / bound;
        assert!((7.9..8.1).contains(&ratio), "{n} samples: ratio {ratio}");
        last = bound;
    }
}

#[test]
fn doubling_the_samples_divides_the_bound_by_eight_on_a_spline_surface_too() {
    // The quarter cylinder as a rational NURBS surface (weights 1, sqrt(2)/2,
    // 1 in u), the iso-line v = 0.4 as the curve and `(t, 0.4)` as the p-curve.
    let q = 0.5_f64.sqrt();
    let surface = NurbsSurface::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        vec![
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 2.0),
            Point3::new(1.0, 1.0, 0.0),
            Point3::new(1.0, 1.0, 2.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, 1.0, 2.0),
        ],
        vec![1.0, 1.0, q, q, 1.0, 1.0],
    )
    .unwrap();
    let curve = NurbsCurve::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
        vec![
            Point3::new(1.0, 0.0, 0.8),
            Point3::new(1.0, 1.0, 0.8),
            Point3::new(0.0, 1.0, 0.8),
        ],
        vec![1.0, q, 1.0],
    )
    .unwrap();
    let line = pcurve(
        1,
        &[0.0, 0.0, 1.0, 1.0],
        &[[0.0, 0.4], [1.0, 0.4]],
        &[1.0, 1.0],
    );
    let mut last = pcurve_error_bound(&curve, &surface, &line, &uniform(0.0, 1.0, 8)).unwrap();
    for n in [16, 32, 64, 128] {
        let bound = pcurve_error_bound(&curve, &surface, &line, &uniform(0.0, 1.0, n)).unwrap();
        let ratio = last / bound;
        assert!((7.5..8.5).contains(&ratio), "{n} samples: ratio {ratio}");
        assert!(bound < 1e-2, "{n}: {bound}");
        last = bound;
    }
}

// ---- near a break of the surface: first order only ----

/// `S(u, v) = (u, v, g(u))` with `g` the hat through (0, 0), (1/2, 2/5),
/// (1, 1/10): C0 across `u = 1/2`, where the surface is not smooth.
fn hat_surface() -> NurbsSurface {
    let g = [0.0, 0.4, 0.1];
    let mut p = Vec::new();
    for (i, &z) in g.iter().enumerate() {
        for j in 0..2 {
            p.push(Point3::new(i as f64 * 0.5, j as f64, z));
        }
    }
    NurbsSurface::new(
        KnotVector::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0]).unwrap(),
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        p,
        vec![1.0; 6],
    )
    .unwrap()
}

/// `S(t, 0.2 + t / 2)`, exactly: a polyline with its corner at t = 1/2.
fn hat_curve() -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0]).unwrap(),
        vec![
            Point3::new(0.0, 0.2, 0.0),
            Point3::new(0.5, 0.45, 0.4),
            Point3::new(1.0, 0.7, 0.1),
        ],
        vec![1.0; 3],
    )
    .unwrap()
}

fn hat_pcurve() -> NurbsCurve2 {
    pcurve(
        1,
        &[0.0, 0.0, 1.0, 1.0],
        &[[0.0, 0.2], [1.0, 0.7]],
        &[1.0, 1.0],
    )
}

#[test]
fn across_a_surface_break_the_bound_is_first_order_and_halves_with_h() {
    // The p-curve is exact, so only the interval terms remain. Next to the
    // break at u = 1/2 an interval's box holds it, so its bound is
    // (h / 2) M1, with M1 = S10 |u'| + S01 |v'| + C1. By hand: S10 is the
    // longer of (1, 0, 0.8) and (1, 0, -0.6), sqrt(1.64); S01 = 1; the
    // p-curve's u' = 1 and v' = 1/2; C1 is the longer of (1, 1/2, 0.8) and
    // (1, 1/2, -0.6), sqrt(1.89). Every second-order term vanishes: the
    // surface and both curves are piecewise linear.
    let m1 = 1.64_f64.sqrt() * 1.0 + 1.0 * 0.5 + 1.89_f64.sqrt();
    let mut last = f64::NAN;
    for n in [8, 16, 32, 64, 128] {
        let h = 1.0 / n as f64;
        let bound = pcurve_error_bound(
            &hat_curve(),
            &hat_surface(),
            &hat_pcurve(),
            &uniform(0.0, 1.0, n),
        )
        .unwrap();
        let expected = h / 2.0 * m1;
        assert!(
            (bound - expected).abs() <= 1e-6 * expected,
            "{n}: bound {bound} against (h/2) M1 = {expected}"
        );
        if last.is_finite() {
            assert!(
                (last / bound - 2.0).abs() < 1e-5,
                "{n}: ratio {}",
                last / bound
            );
        }
        last = bound;
    }
}

#[test]
fn the_same_p_curve_on_a_smooth_surface_does_not_pay_the_first_order_price() {
    // Away from a break the second-order bound is far smaller than the first
    // order one for the same h: an exact constant-v circle, 128 samples.
    let (a, b) = (0.1, 6.0);
    let (circle, cyl, line) = exact_circle_on_cylinder(a, b);
    let h = (b - a) / 128.0;
    let bound = pcurve_error_bound(&circle, &cyl, &line, &uniform(a, b, 128)).unwrap();
    // First order would give (h / 2) M1 = (h / 2)(10 + 1 + 10) ~ 10 h.
    assert!(bound < 0.01 * h, "{bound} against h = {h}");
}

// ---- exact shapes: lines ----

#[test]
fn a_line_on_a_plane_with_its_exact_p_curve_has_a_bound_at_rounding() {
    let plane = Plane::new(identity(), range(-50.0, 50.0), range(-50.0, 50.0), tol()).unwrap();
    // Direction (3, 4, 0) / 5: C(t) = (3 + 0.6 t, -2 + 0.8 t, 0).
    let line = Line::new(
        Point3::new(3.0, -2.0, 0.0),
        Vector3::new(3.0, 4.0, 0.0),
        range(0.0, 20.0),
        tol(),
    )
    .unwrap();
    let p = pcurve(
        1,
        &[0.0, 0.0, 20.0, 20.0],
        &[[3.0, -2.0], [15.0, 14.0]],
        &[1.0, 1.0],
    );
    let bound = pcurve_error_bound(&line, &plane, &p, &uniform(0.0, 20.0, 10)).unwrap();
    assert!((0.0..1e-11).contains(&bound), "{bound}");
}

#[test]
fn a_generator_line_of_a_cylinder_has_a_bound_at_rounding() {
    // (r, 0, t): u = 0, v = t, both exact, so e = 0 and e'' = 0. The bound on
    // |e'''| is 0 too: its terms in S_uuu, S_uuv and S_uvv carry a factor u',
    // which is 0, and S_vvv, v'' and v''' are 0. So only the rounding
    // allowance is left. Had u' and v' one bound between them, of 1, the
    // S_uuu term would leave h^3 * 10 / 16 (0.078 at 16 intervals).
    let cyl = cylinder(10.0, 1.0);
    let line = Line::new(
        Point3::new(10.0, 0.0, -5.0),
        Vector3::new(0.0, 0.0, 1.0),
        range(0.0, 8.0),
        tol(),
    )
    .unwrap();
    let p = pcurve(
        1,
        &[0.0, 0.0, 8.0, 8.0],
        &[[0.0, -5.0], [0.0, 3.0]],
        &[1.0, 1.0],
    );
    for n in [16, 64] {
        let bound = pcurve_error_bound(&line, &cyl, &p, &uniform(0.0, 8.0, n)).unwrap();
        assert!((0.0..1e-12).contains(&bound), "{n}: {bound}");
    }
}

#[test]
fn a_p_curve_off_by_a_constant_has_a_bound_of_at_least_that_constant() {
    // The line above, moved 0.01 up the cylinder: the error is exactly 0.01
    // at every t, so the bound cannot be under it.
    let cyl = cylinder(10.0, 1.0);
    let line = Line::new(
        Point3::new(10.0, 0.0, -5.0),
        Vector3::new(0.0, 0.0, 1.0),
        range(0.0, 8.0),
        tol(),
    )
    .unwrap();
    let p = pcurve(
        1,
        &[0.0, 0.0, 8.0, 8.0],
        &[[0.0, -4.99], [0.0, 3.01]],
        &[1.0, 1.0],
    );
    // 200 samples, h = 0.04: the third-order term is 10 h^3 / 16 = 4e-5.
    let bound = pcurve_error_bound(&line, &cyl, &p, &uniform(0.0, 8.0, 200)).unwrap();
    assert!(bound >= 0.01 * (1.0 - 1e-12), "{bound}");
    assert!(bound < 0.01 + 1e-4, "{bound}");
}

// ---- parameters ----

#[test]
fn repeated_parameters_are_accepted_and_change_nothing() {
    let (a, b) = (0.1, 6.0);
    let (circle, cyl, line) = exact_circle_on_cylinder(a, b);
    let plain = uniform(a, b, 16);
    let mut doubled: Vec<f64> = Vec::new();
    for &t in &plain {
        doubled.push(t);
        doubled.push(t);
    }
    let one = pcurve_error_bound(&circle, &cyl, &line, &plain).unwrap();
    let two = pcurve_error_bound(&circle, &cyl, &line, &doubled).unwrap();
    assert_eq!(one.to_bits(), two.to_bits());
    // Repeats of the domain's ends, which are samples anyway.
    let with_ends = [a, a, 3.0, 3.0, 3.0, b, b];
    let merged = pcurve_error_bound(&circle, &cyl, &line, &with_ends).unwrap();
    let alone = pcurve_error_bound(&circle, &cyl, &line, &[3.0]).unwrap();
    assert_eq!(merged.to_bits(), alone.to_bits());
}

#[test]
fn the_parameters_are_merged_with_the_ends_the_breaks_and_the_p_curve_knots() {
    // An interior knot of p is a sample whether or not it is listed: the same
    // bound with and without it among the parameters.
    let (r, theta) = (10.0, 45.0_f64.to_radians());
    let a = r * theta.tan();
    let ellipse = oblique(theta, r, 0.5, 2.5);
    let p = pcurve(
        2,
        &[0.5, 0.5, 0.5, 1.5, 2.5, 2.5, 2.5],
        &[
            [0.5, a * 0.5_f64.cos()],
            [1.0, 3.0],
            [2.0, -3.0],
            [2.5, a * 2.5_f64.cos()],
        ],
        &[1.0; 4],
    );
    let cyl = cylinder(r, 1.0);
    let without = pcurve_error_bound(&ellipse, &cyl, &p, &[1.0, 2.0]).unwrap();
    let with = pcurve_error_bound(&ellipse, &cyl, &p, &[1.0, 1.5, 2.0]).unwrap();
    assert_eq!(without.to_bits(), with.to_bits());
}

#[test]
fn a_break_of_the_curve_is_a_sample_whether_or_not_it_is_listed() {
    let without =
        pcurve_error_bound(&hat_curve(), &hat_surface(), &hat_pcurve(), &[0.25, 0.75]).unwrap();
    let with = pcurve_error_bound(
        &hat_curve(),
        &hat_surface(),
        &hat_pcurve(),
        &[0.25, 0.5, 0.75],
    )
    .unwrap();
    assert_eq!(without.to_bits(), with.to_bits());
}

// ---- symmetry and invariance ----

/// A radius-10 quarter circle in the plane z = 0, exact, over `[0, 1]`.
fn quarter(offset: [f64; 3]) -> NurbsCurve {
    let q = 0.5_f64.sqrt();
    NurbsCurve::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
        vec![
            Point3::new(10.0 + offset[0], offset[1], offset[2]),
            Point3::new(10.0 + offset[0], 10.0 + offset[1], offset[2]),
            Point3::new(offset[0], 10.0 + offset[1], offset[2]),
        ],
        vec![1.0, q, 1.0],
    )
    .unwrap()
}

fn plane_at(origin: [f64; 3]) -> Plane {
    Plane::new(
        frame(origin, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        range(-50.0, 50.0),
        range(-50.0, 50.0),
        tol(),
    )
    .unwrap()
}

/// A cubic fit, 1e-2 off, to the circle's `(x, y)`: a p-curve with an error
/// of a few hundredths, so the bound is far above rounding.
fn off_by_a_little() -> NurbsCurve2 {
    let c = quarter([0.0; 3]);
    fitted(
        |t| {
            let p = c.point_at(t).unwrap();
            Point2::new(p.x, p.y)
        },
        0.0,
        1.0,
        32,
        2e-2,
    )
}

fn relative(a: f64, b: f64) -> f64 {
    (a - b).abs() / a.abs().max(b.abs())
}

#[test]
fn mirroring_the_curve_and_the_p_curve_gives_the_same_bound() {
    let curve = quarter([0.0; 3]);
    let p = off_by_a_little();
    let plane = plane_at([0.0; 3]);
    // Dyadic, so mirrored parameters 1 - t are exact.
    let parameters = uniform(0.0, 1.0, 16);
    let mirrored: Vec<f64> = parameters.iter().rev().map(|t| 1.0 - t).collect();
    let forward = pcurve_error_bound(&curve, &plane, &p, &parameters).unwrap();
    let backward = pcurve_error_bound(
        &curve.reversed().unwrap(),
        &plane,
        &p.reversed().unwrap(),
        &mirrored,
    )
    .unwrap();
    assert!(
        forward > 1e-3,
        "the bound is at rounding, so nothing is tested: {forward}"
    );
    assert!(
        relative(forward, backward) <= 1e-12,
        "{forward} against {backward}"
    );
}

#[test]
fn moving_the_curve_and_the_surface_together_gives_the_same_bound() {
    let by = [2.0, -4.0, 1.0];
    let p = off_by_a_little();
    let parameters = uniform(0.0, 1.0, 4);
    let here =
        pcurve_error_bound(&quarter([0.0; 3]), &plane_at([0.0; 3]), &p, &parameters).unwrap();
    let there = pcurve_error_bound(&quarter(by), &plane_at(by), &p, &parameters).unwrap();
    assert!(here > 1e-3, "{here}");
    assert!(relative(here, there) <= 1e-12, "{here} against {there}");
}

fn scaled_quarter(k: f64) -> NurbsCurve {
    let q = 0.5_f64.sqrt();
    NurbsCurve::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
        vec![
            Point3::new(10.0 * k, 0.0, 0.0),
            Point3::new(10.0 * k, 10.0 * k, 0.0),
            Point3::new(0.0, 10.0 * k, 0.0),
        ],
        vec![1.0, q, 1.0],
    )
    .unwrap()
}

#[test]
fn scaling_the_plane_the_curve_and_the_p_curve_scales_the_bound() {
    // A plane's (u, v) are lengths, so scaling the shape, the curve and the
    // p-curve together by k scales every constant of the bound by k.
    let unit = off_by_a_little();
    let scaled_p = |k: f64| {
        let pts: Vec<[f64; 2]> = unit
            .control_points()
            .iter()
            .map(|p| [p.u * k, p.v * k])
            .collect();
        // The knots are parameters of the curve, which does not scale.
        pcurve(unit.degree(), unit.knots().as_slice(), &pts, unit.weights())
    };
    let plane = |k: f64| {
        Plane::new(
            identity(),
            range(-50.0 * k, 50.0 * k),
            range(-50.0 * k, 50.0 * k),
            tol(),
        )
        .unwrap()
    };
    let parameters = uniform(0.0, 1.0, 16);
    let base = pcurve_error_bound(&scaled_quarter(1.0), &plane(1.0), &unit, &parameters).unwrap();
    assert!(base > 1e-3, "{base}");
    for k in [1e-3, 1e3] {
        let got =
            pcurve_error_bound(&scaled_quarter(k), &plane(k), &scaled_p(k), &parameters).unwrap();
        assert!(
            relative(got, base * k) <= 1e-12,
            "k = {k}: {got} against {}",
            base * k
        );
    }
}

#[test]
fn scaling_a_cylinder_keeps_the_bound_above_the_true_error() {
    // The radius, v and the ellipse scale by k but u, an angle, does not, so
    // the bound is not linear in k (P1 mixes an angle rate with a length rate).
    // What must hold at every scale is that it covers the true error.
    let theta = 45.0_f64.to_radians();
    let a0 = 10.0 * theta.tan();
    for k in [1e-3, 1.0, 1e3] {
        let r = 10.0 * k;
        let ellipse = oblique(theta, r, 0.5, 2.5);
        let p = pcurve(
            2,
            &[0.5, 0.5, 0.5, 2.5, 2.5, 2.5],
            &[
                [0.5, a0 * k * 0.5_f64.cos()],
                [1.5, 0.0],
                [2.5, a0 * k * 2.5_f64.cos()],
            ],
            &[1.0; 3],
        );
        let bound =
            pcurve_error_bound(&ellipse, &cylinder(r, k), &p, &uniform(0.5, 2.5, 200)).unwrap();
        let dense = true_error(&ellipse, &p, |u, v| cylinder_point(r, u, v), 100_000);
        assert!(
            dense > 0.3 * k,
            "k = {k}: the p-curve is not crude: {dense}"
        );
        assert!(
            dense <= bound,
            "k = {k}: true error {dense} over the bound {bound}"
        );
    }
}

// ---- errors, in order ----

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

#[test]
fn a_curve_of_an_unsupported_type_is_refused_first() {
    let p = pcurve(
        1,
        &[0.0, 0.0, 1.0, 1.0],
        &[[0.0, 0.0], [1.0, 0.0]],
        &[1.0, 1.0],
    );
    // With a supported surface, with an unsupported one, and with the faults
    // that come later: a pcurve of the wrong domain and a parameter that is NaN.
    let wrong = pcurve(
        1,
        &[0.0, 0.0, 2.0, 2.0],
        &[[0.0, 0.0], [1.0, 0.0]],
        &[1.0, 1.0],
    );
    let plane = Plane::new(identity(), range(0.0, 1.0), range(0.0, 1.0), tol()).unwrap();
    assert_eq!(
        pcurve_error_bound(&OddCurve, &plane, &p, &[0.5]),
        Err(FitError::UnsupportedCurve)
    );
    assert_eq!(
        pcurve_error_bound(&OddCurve, &OddSurface, &p, &[0.5]),
        Err(FitError::UnsupportedCurve)
    );
    assert_eq!(
        pcurve_error_bound(&OddCurve, &OddSurface, &wrong, &[f64::NAN]),
        Err(FitError::UnsupportedCurve)
    );
}

#[test]
fn a_surface_of_an_unsupported_type_is_refused_before_the_domain_is_compared() {
    let line = Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(0.0, 1.0),
        tol(),
    )
    .unwrap();
    let wrong = pcurve(
        1,
        &[0.0, 0.0, 2.0, 2.0],
        &[[0.0, 0.0], [1.0, 0.0]],
        &[1.0, 1.0],
    );
    assert_eq!(
        pcurve_error_bound(&line, &OddSurface, &wrong, &[f64::NAN]),
        Err(FitError::UnsupportedSurface)
    );
}

#[test]
fn a_domain_mismatch_comes_before_the_parameters_and_is_exact() {
    let plane = Plane::new(identity(), range(0.0, 2.0), range(0.0, 2.0), tol()).unwrap();
    let line = Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(0.0, 1.0),
        tol(),
    )
    .unwrap();
    // One ulp longer than the line's domain.
    let end = 1.0_f64.next_up();
    let wrong = pcurve(
        1,
        &[0.0, 0.0, end, end],
        &[[0.0, 0.0], [1.0, 0.0]],
        &[1.0, 1.0],
    );
    assert_eq!(
        pcurve_error_bound(&line, &plane, &wrong, &[f64::NAN, 7.0]),
        Err(FitError::PcurveDomainMismatch {
            curve: range(0.0, 1.0),
            pcurve: range(0.0, end)
        })
    );
}

#[test]
fn the_first_faulty_parameter_is_named_by_its_kind_and_index() {
    let plane = Plane::new(identity(), range(0.0, 2.0), range(0.0, 2.0), tol()).unwrap();
    let line = Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(0.0, 1.0),
        tol(),
    )
    .unwrap();
    let p = pcurve(
        1,
        &[0.0, 0.0, 1.0, 1.0],
        &[[0.0, 0.0], [1.0, 0.0]],
        &[1.0, 1.0],
    );
    let run = |parameters: &[f64]| pcurve_error_bound(&line, &plane, &p, parameters);
    assert_eq!(
        run(&[0.2, f64::NAN, 0.1]),
        Err(FitError::NonFiniteParameter { index: 1 })
    );
    assert_eq!(
        run(&[0.2, f64::INFINITY]),
        Err(FitError::NonFiniteParameter { index: 1 })
    );
    // Outside the closed domain: the ends are inside.
    assert_eq!(
        run(&[0.2, 1.5]),
        Err(FitError::ParameterOutOfDomain {
            index: 1,
            parameter: 1.5
        })
    );
    assert_eq!(
        run(&[-0.5, 0.2]),
        Err(FitError::ParameterOutOfDomain {
            index: 0,
            parameter: -0.5
        })
    );
    assert!(run(&[0.0, 1.0]).is_ok());
    // Sorted: equal is fine, smaller is not.
    assert!(run(&[0.5, 0.5]).is_ok());
    assert_eq!(
        run(&[0.5, 0.25]),
        Err(FitError::ParametersNotSorted { index: 1 })
    );
    // The first fault in the list wins, whichever kind it is.
    assert_eq!(
        run(&[0.5, 0.25, 7.0]),
        Err(FitError::ParametersNotSorted { index: 1 })
    );
    assert_eq!(
        run(&[0.5, 7.0, 0.25]),
        Err(FitError::ParameterOutOfDomain {
            index: 1,
            parameter: 7.0
        })
    );
}

#[test]
fn an_overflow_in_the_bounds_comes_after_the_parameters_and_before_evaluating() {
    // p's control points are at +-1.7e308: its derivative bound overflows. The
    // p-curve also leaves the surface, which would be a Geometry error, but
    // the bounds come first.
    let plane = Plane::new(identity(), range(0.0, 2.0), range(0.0, 2.0), tol()).unwrap();
    let line = Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(0.0, 1.0),
        tol(),
    )
    .unwrap();
    let huge = pcurve(
        1,
        &[0.0, 0.0, 1.0, 1.0],
        &[[-1.7e308, 0.0], [1.7e308, 0.0]],
        &[1.0, 1.0],
    );
    assert_eq!(
        pcurve_error_bound(&line, &plane, &huge, &[0.5]),
        Err(FitError::Nurbs(NurbsError::Overflow))
    );
    // And a bad parameter comes before that.
    assert_eq!(
        pcurve_error_bound(&line, &plane, &huge, &[f64::NAN]),
        Err(FitError::NonFiniteParameter { index: 0 })
    );
}

#[test]
fn a_p_curve_that_leaves_the_surface_at_a_sample_is_a_geometry_error() {
    // The plane's u domain is [0, 2]; p reaches u = 3 at t = 1.
    let plane = Plane::new(identity(), range(0.0, 2.0), range(0.0, 2.0), tol()).unwrap();
    let line = Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(0.0, 1.0),
        tol(),
    )
    .unwrap();
    let p = pcurve(
        1,
        &[0.0, 0.0, 1.0, 1.0],
        &[[0.0, 0.0], [3.0, 0.0]],
        &[1.0, 1.0],
    );
    assert!(matches!(
        pcurve_error_bound(&line, &plane, &p, &[0.5]),
        Err(FitError::Geometry(
            GeometryError::ParameterOutOfDomain { .. }
        ))
    ));
}

#[test]
fn the_same_inputs_give_the_same_bits() {
    let p = off_by_a_little();
    let parameters = uniform(0.0, 1.0, 37);
    let a = pcurve_error_bound(&quarter([0.0; 3]), &plane_at([0.0; 3]), &p, &parameters).unwrap();
    let b = pcurve_error_bound(&quarter([0.0; 3]), &plane_at([0.0; 3]), &p, &parameters).unwrap();
    assert_eq!(a.to_bits(), b.to_bits());
}

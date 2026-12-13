//! Boundary cases of `pcurve_error_bound` and `fit_pcurve`: the request
//! against the bound, the sample budget, the closed break box, the checks on
//! the parameters, the domains, and the order of the errors.
//!
//! Where a threshold appears, the case at it, just under and just over are all
//! here, made with `f64::next_down` and `f64::next_up`, and a comment says
//! whether the comparison is `<` or `<=`.
//!
//! Nothing here depends on a tolerance through rounding: the curves are in the
//! surface (a cubic in a plane, a line in a plane, a segment in an affine
//! spline surface, a curve in its own isoline), so the p-curve data are exact
//! and the bound is whatever the algorithm adds, which each test reads from a
//! first run.

use fit::{FitError, FitTolerance, PcurveFit, PcurveLimits, fit_pcurve, pcurve_error_bound};
use geometry::{
    BoundingBox, Curve, Cylinder, Frame, GeometryError, Line, ParameterRange, Plane, Point2,
    Point3, Surface, SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use nurbs::{KnotVector, MAX_DEGREE, NurbsCurve, NurbsCurve2, NurbsError, NurbsSurface};
use std::any::Any;

fn tol() -> Tolerance {
    Tolerance::default()
}

fn range(a: f64, b: f64) -> ParameterRange {
    ParameterRange::new(a, b).unwrap()
}

fn xy_frame() -> Frame {
    Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        tol(),
    )
    .unwrap()
}

fn plane(u: (f64, f64), v: (f64, f64)) -> Plane {
    Plane::new(xy_frame(), range(u.0, u.1), range(v.0, v.1), tol()).unwrap()
}

/// `C(t) = (t, 0, 0)` over `[a, b]`.
fn x_line(a: f64, b: f64) -> Line {
    Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(a, b),
        tol(),
    )
    .unwrap()
}

/// The straight p-curve through `(u0, v0)` and `(u1, v1)` over `[a, b]`.
fn straight(a: f64, b: f64, from: (f64, f64), to: (f64, f64)) -> NurbsCurve2 {
    NurbsCurve2::new(
        KnotVector::new(1, vec![a, a, b, b]).unwrap(),
        vec![Point2::new(from.0, from.1), Point2::new(to.0, to.1)],
        vec![1.0, 1.0],
    )
    .unwrap()
}

// ---------------------------------------------------------------------
// (1) The break box is closed.
// ---------------------------------------------------------------------

/// A surface of degree 2 in `u` and 3 in `v`, with an interior `u` knot at
/// 1/2 (a `u` break) and no `v` break. Degree 3 in `v` keeps the third
/// derivative of its isolines `u = u0` from vanishing, so their second order
/// bound is not mere rounding.
fn broken_surface() -> NurbsSurface {
    let mut points = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            points.push(Point3::new(
                1.5 * i as f64 + 0.1 * (j * j) as f64,
                2.0 * j as f64 - 0.3 * i as f64,
                ((7 * i + 3 * j) % 5) as f64 - 2.0,
            ));
        }
    }
    NurbsSurface::new(
        KnotVector::new(2, vec![0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0]).unwrap(),
        KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]).unwrap(),
        points,
        vec![1.0; 16],
    )
    .unwrap()
}

/// The bound of the p-curve `(u0, t)` of the isoline `u = u0`, which is exact,
/// at `count` equal intervals of `[0, 1]`. Its `u` does not move, so the box
/// of every interval is the single value `u0` in `u`.
fn isoline_bound(u0: f64, count: usize) -> f64 {
    let surface = broken_surface();
    let curve = surface.curve_at_u(u0).unwrap();
    let pcurve = straight(0.0, 1.0, (u0, 0.0), (u0, 1.0));
    let parameters: Vec<f64> = (0..=count).map(|k| k as f64 / count as f64).collect();
    pcurve_error_bound(&curve, &surface, &pcurve, &parameters).unwrap()
}

/// With `u` exactly at the knot, the box holds the break, and the bound is
/// first order: it halves when `h` halves.
#[test]
fn on_a_break_the_bound_halves_with_the_interval() {
    let (a, b, c) = (
        isoline_bound(0.5, 8),
        isoline_bound(0.5, 16),
        isoline_bound(0.5, 32),
    );
    assert!(
        a > 1e-6,
        "a first order bound is far over the rounding: {a}"
    );
    for (coarse, fine) in [(a, b), (b, c)] {
        let ratio = fine / coarse;
        assert!((0.49..=0.51).contains(&ratio), "ratio {ratio}");
    }
}

/// With `u` away from the break, on either side, the bound is second order:
/// the exact p-curve has no second derivative of the error, so it is the
/// `h^3 / 16 M3` term alone and a halving gives a division by 8.
#[test]
fn off_a_break_the_bound_falls_by_about_eight() {
    for u0 in [0.6, 0.4] {
        let (a, b, c) = (
            isoline_bound(u0, 8),
            isoline_bound(u0, 16),
            isoline_bound(u0, 32),
        );
        assert!(c > 1e-9, "far over the rounding: {c}");
        for (coarse, fine) in [(a, b), (b, c)] {
            let ratio = fine / coarse;
            assert!((0.11..=0.14).contains(&ratio), "u0 = {u0}: ratio {ratio}");
        }
    }
}

/// Threshold, with no padding: the isoline's box in `u` is `[u0, u0]`, and
/// the break `1/2` is in it when `u0 <= 1/2 <= u0` (both closed). At `u0 =
/// 1/2`: first order. One ulp under and one ulp over: second order, which is
/// far smaller (here by more than a factor of 20).
#[test]
fn a_box_that_is_exactly_the_break_counts_it() {
    let at = isoline_bound(0.5, 8);
    let under = isoline_bound(0.5_f64.next_down(), 8);
    let over = isoline_bound(0.5_f64.next_up(), 8);
    assert!(
        at > 20.0 * under,
        "at the break {at} against under it {under}"
    );
    assert!(at > 20.0 * over, "at the break {at} against over it {over}");
}

/// The affine spline surface `S(u, v) = (2u, 3v, 0)` on `[0, 1]^2`, of degree
/// 1, with an interior `u` knot at 1/2: a `u` break, though `S` is smooth
/// across it.
fn affine_broken_surface() -> NurbsSurface {
    let mut points = Vec::new();
    for u in [0.0, 0.5, 1.0] {
        for v in [0.0, 1.0] {
            points.push(Point3::new(2.0 * u, 3.0 * v, 0.0));
        }
    }
    NurbsSurface::new(
        KnotVector::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0]).unwrap(),
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        points,
        vec![1.0; 6],
    )
    .unwrap()
}

/// The bound of the exact p-curve `(u0 + t / 16, t)` of the segment
/// `S(u0 + t / 16, t)`, at 8 equal intervals of `[0, 1]`. The segment is a
/// spline of degree 1, so that its parameter is `t` (a `Line` is at unit
/// speed).
fn sloped_bound(u0: f64) -> f64 {
    let surface = affine_broken_surface();
    let u1 = u0 + 1.0 / 16.0;
    let segment = NurbsCurve::new(
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        vec![
            Point3::new(2.0 * u0, 0.0, 0.0),
            Point3::new(2.0 * u1, 3.0, 0.0),
        ],
        vec![1.0, 1.0],
    )
    .unwrap();
    let pcurve = straight(0.0, 1.0, (u0, 0.0), (u1, 1.0));
    let parameters: Vec<f64> = (0..=8).map(|k| k as f64 / 8.0).collect();
    pcurve_error_bound(&segment, &surface, &pcurve, &parameters).unwrap()
}

/// Threshold, with padding: `u` moves at the rate `1/16`, so the box of an
/// interval of length `h = 1/8` reaches `1/16 * h / 2 = 1/256` past the
/// interval's own `u` values. The last interval ends at `u = u0 + 16/256`, so
/// its box ends at `u0 + 17/256`, and the break `1/2` is in it when
/// `u0 + 17/256 >= 1/2` (closed). At `u0 = 111/256` the box ends exactly on
/// the break: first order. One ulp over: inside, first order. One ulp under:
/// outside, second order, which on this affine surface is rounding alone.
/// All the values here are exact in binary.
#[test]
fn a_padded_box_that_ends_exactly_on_a_break_counts_it() {
    let edge = 111.0 / 256.0;
    let at = sloped_bound(edge);
    let over = sloped_bound(edge.next_up());
    let under = sloped_bound(edge.next_down());
    assert!(at > 1e-3, "first order: {at}");
    assert!(over > 1e-3, "first order: {over}");
    assert!(under < 1e-12, "second order, rounding alone: {under}");
}

// ---------------------------------------------------------------------
// (2) The parameters given to `pcurve_error_bound`.
// ---------------------------------------------------------------------

const A: f64 = 0.25;
const B: f64 = 2.25;

fn line_case() -> (Line, Plane, NurbsCurve2) {
    (
        x_line(A, B),
        plane((-10.0, 10.0), (-10.0, 10.0)),
        straight(A, B, (A, 0.0), (B, 0.0)),
    )
}

fn bound_of(parameters: &[f64]) -> Result<f64, FitError> {
    let (curve, surface, pcurve) = line_case();
    pcurve_error_bound(&curve, &surface, &pcurve, parameters)
}

/// The domain is closed: both ends are in, one ulp outside either is not.
/// Equality with the one before is allowed (`<` refuses, `==` is fine); one
/// ulp under the one before is not.
#[test]
fn parameters_at_the_ends_and_one_ulp_outside() {
    assert!(bound_of(&[]).is_ok());
    assert!(bound_of(&[A]).is_ok());
    assert!(bound_of(&[B]).is_ok());
    assert!(bound_of(&[A, B]).is_ok());
    assert_eq!(
        bound_of(&[B.next_up()]),
        Err(FitError::ParameterOutOfDomain {
            index: 0,
            parameter: B.next_up()
        })
    );
    assert_eq!(
        bound_of(&[A.next_down()]),
        Err(FitError::ParameterOutOfDomain {
            index: 0,
            parameter: A.next_down()
        })
    );
    assert_eq!(
        bound_of(&[1.0, B.next_up()]),
        Err(FitError::ParameterOutOfDomain {
            index: 1,
            parameter: B.next_up()
        })
    );
}

#[test]
fn parameters_equal_to_the_one_before_and_one_ulp_under_it() {
    assert!(bound_of(&[1.0, 1.0]).is_ok());
    assert!(bound_of(&[1.0, 1.0, 1.0]).is_ok());
    assert!(bound_of(&[1.0, 1.0f64.next_up()]).is_ok());
    assert_eq!(
        bound_of(&[1.0, 1.0f64.next_down()]),
        Err(FitError::ParametersNotSorted { index: 1 })
    );
    assert_eq!(
        bound_of(&[0.5, 1.0, 1.0, 1.0f64.next_down()]),
        Err(FitError::ParametersNotSorted { index: 3 })
    );
}

#[test]
fn parameters_that_are_not_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            bound_of(&[bad]),
            Err(FitError::NonFiniteParameter { index: 0 })
        );
        assert_eq!(
            bound_of(&[0.5, 1.0, bad]),
            Err(FitError::NonFiniteParameter { index: 2 })
        );
    }
}

/// When several entries are at fault, the first faulty index is the one
/// reported, whatever kind of fault each is.
#[test]
fn the_first_faulty_parameter_is_the_one_reported() {
    let out = B.next_up();
    // not finite at 1, out of domain at 2, unsorted at 3
    assert_eq!(
        bound_of(&[0.5, f64::NAN, out, 0.4]),
        Err(FitError::NonFiniteParameter { index: 1 })
    );
    // out of domain at 1, then not finite at 2
    assert_eq!(
        bound_of(&[0.5, out, f64::NAN]),
        Err(FitError::ParameterOutOfDomain {
            index: 1,
            parameter: out
        })
    );
    // not sorted at 2, then out of domain at 3, then not finite at 4
    assert_eq!(
        bound_of(&[1.0, 1.5, 1.25, out, f64::INFINITY]),
        Err(FitError::ParametersNotSorted { index: 2 })
    );
    // not sorted at 1, then not finite at 2
    assert_eq!(
        bound_of(&[1.0, 0.5, f64::NAN]),
        Err(FitError::ParametersNotSorted { index: 1 })
    );
}

// ---------------------------------------------------------------------
// (3) The p-curve's domain against the curve's.
// ---------------------------------------------------------------------

/// Equal domains are fine; one ulp off at either end, in either direction,
/// is `PcurveDomainMismatch` (an exact comparison), and the check comes
/// before the one on the parameters.
#[test]
fn a_pcurve_domain_one_ulp_off_is_a_mismatch() {
    let (curve, surface, _) = line_case();
    let good = straight(A, B, (A, 0.0), (B, 0.0));
    assert!(pcurve_error_bound(&curve, &surface, &good, &[]).is_ok());
    for (a, b) in [
        (A.next_up(), B),
        (A.next_down(), B),
        (A, B.next_up()),
        (A, B.next_down()),
    ] {
        let off = straight(a, b, (A, 0.0), (B, 0.0));
        let expected = Err(FitError::PcurveDomainMismatch {
            curve: curve.domain(),
            pcurve: off.domain(),
        });
        assert_eq!(
            pcurve_error_bound(&curve, &surface, &off, &[]),
            expected,
            "pcurve over [{a}, {b}]"
        );
        // A bad parameter as well: the domain is reported first.
        assert_eq!(
            pcurve_error_bound(&curve, &surface, &off, &[f64::NAN]),
            expected
        );
    }
}

// ---------------------------------------------------------------------
// (4) The p-curve against the surface's domain edge.
// ---------------------------------------------------------------------

/// `C(t) = (t, 0, 0)` over `[0, 3]` with the p-curve `(t, 1)` built by hand.
/// The edge of the surface's domain is hit exactly at `t = 0` (`v = 1`, the
/// start of the `v` domain) and at `t = 3` (`u = 3`, the end of the `u`
/// domain): the comparison is exact and closed. One ulp inside the domain
/// fails; one ulp past it is fine.
#[test]
fn a_sample_on_the_surface_domain_edge_is_inside_and_an_ulp_past_is_not() {
    let curve = x_line(0.0, 3.0);
    let pcurve = straight(0.0, 3.0, (0.0, 1.0), (3.0, 1.0));
    let check =
        |u: (f64, f64), v: (f64, f64)| pcurve_error_bound(&curve, &plane(u, v), &pcurve, &[]);

    // On the edges: Ok.
    assert!(check((0.0, 3.0), (1.0, 5.0)).is_ok());
    // One ulp further out: Ok.
    assert!(
        check(
            (0.0f64.next_down(), 3.0f64.next_up()),
            (1.0f64.next_down(), 5.0)
        )
        .is_ok()
    );

    // One ulp inside at the end of u: the sample at t = 3 has u = 3.
    let u_end = 3.0f64.next_down();
    assert_eq!(
        check((0.0, u_end), (1.0, 5.0)),
        Err(FitError::Geometry(GeometryError::ParameterOutOfDomain {
            parameter: 3.0,
            domain: range(0.0, u_end),
        }))
    );
    // One ulp inside at the start of v: every sample has v = 1; the first is
    // reported.
    let v_start = 1.0f64.next_up();
    assert_eq!(
        check((0.0, 3.0), (v_start, 5.0)),
        Err(FitError::Geometry(GeometryError::ParameterOutOfDomain {
            parameter: 1.0,
            domain: range(v_start, 5.0),
        }))
    );
    // One ulp inside at the start of u (the first sample has u = 0).
    let u_start = 0.0f64.next_up();
    assert_eq!(
        check((u_start, 3.0), (1.0, 5.0)),
        Err(FitError::Geometry(GeometryError::ParameterOutOfDomain {
            parameter: 0.0,
            domain: range(u_start, 3.0),
        }))
    );
}

// ---------------------------------------------------------------------
// Shapes the bound does not know, for the error order.
// ---------------------------------------------------------------------

/// A line that `fit` does not recognize: the same values, another type.
struct OpaqueCurve(Line);

impl Curve for OpaqueCurve {
    fn domain(&self) -> ParameterRange {
        self.0.domain()
    }
    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        self.0.evaluate(u)
    }
    fn derivatives(
        &self,
        u: f64,
        order: usize,
    ) -> Result<geometry::CurveDerivatives, GeometryError> {
        self.0.derivatives(u, order)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.0.bounding_box()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A plane that `fit` does not recognize.
struct OpaqueSurface(Plane);

impl Surface for OpaqueSurface {
    fn u_domain(&self) -> ParameterRange {
        self.0.u_domain()
    }
    fn v_domain(&self) -> ParameterRange {
        self.0.v_domain()
    }
    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.0.evaluate(u, v)
    }
    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.0.derivatives(u, v, order)
    }
    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.0.normal(u, v)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.0.bounding_box()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn the_bound_names_the_curve_before_the_surface() {
    let curve = OpaqueCurve(x_line(A, B));
    let surface = OpaqueSurface(plane((-10.0, 10.0), (-10.0, 10.0)));
    let pcurve = straight(A, B, (A, 0.0), (B, 0.0));
    assert_eq!(
        pcurve_error_bound(&curve, &surface, &pcurve, &[f64::NAN]),
        Err(FitError::UnsupportedCurve)
    );
    let (line, _, _) = line_case();
    assert_eq!(
        pcurve_error_bound(&line, &surface, &pcurve, &[f64::NAN]),
        Err(FitError::UnsupportedSurface)
    );
}

// ---------------------------------------------------------------------
// The fit: shared helpers.
// ---------------------------------------------------------------------

fn fit_tolerance(x: f64) -> FitTolerance {
    FitTolerance::new(x).unwrap()
}

fn same_fit(a: &PcurveFit, b: &PcurveFit) -> bool {
    a.curve == b.curve && a.bound.to_bits() == b.bound.to_bits() && a.samples == b.samples
}

// ---------------------------------------------------------------------
// (5) The request against the bound.
// ---------------------------------------------------------------------

/// The initial sample count: one piece, `max(8, degree)` intervals, ends
/// included.
const INITIAL: usize = 9;

/// A cubic polynomial curve in the plane `z = 0`.
fn cubic() -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]).unwrap(),
        vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 2.0, 0.0),
            Point3::new(3.0, -1.0, 0.0),
            Point3::new(4.0, 1.0, 0.0),
        ],
        vec![1.0; 4],
    )
    .unwrap()
}

/// Fit the cubic to the plane with its exact projection. The `(u, v)` data
/// are then cubic polynomials, so the first fit does not depend on the
/// tolerance (no interior knots are allowed, so a fit that wanted any would be
/// an error, not a different curve).
fn run_cubic(tolerance: f64, max_samples: usize) -> Result<PcurveFit, FitError> {
    let curve = cubic();
    let surface = plane((-10.0, 10.0), (-10.0, 10.0));
    let map = |t: f64| {
        let p = cubic().point_at(t).unwrap();
        Point2::new(p.x, p.y)
    };
    fit_pcurve(
        &curve,
        &surface,
        Some(&map),
        PcurveLimits {
            tolerance: fit_tolerance(tolerance),
            degree: 3,
            max_interior_knots: 0,
            max_samples,
        },
    )
}

/// With `max_samples = 0`, which is under the initial count, only the first
/// round is judged. Success is `<=`: a request equal to the bound is met.
/// The request is the bound, one ulp under it, and one ulp over it.
#[test]
fn the_request_against_the_bound_of_the_first_round() {
    let reference = run_cubic(1e30, 0).unwrap();
    let b0 = reference.bound;
    assert!(b0.is_finite() && b0 > 0.0);
    assert_eq!(reference.samples, INITIAL);

    // At it: accepted (`bound <= tolerance`), the same bits, the same curve.
    let at = run_cubic(b0, 0).unwrap();
    assert!(same_fit(&at, &reference));

    // Just under: refused, with the bound, the request and the count.
    let under = b0.next_down();
    assert_eq!(
        run_cubic(under, 0).err(),
        Some(FitError::PcurveBoundNotMet {
            bound: b0,
            tolerance: under,
            samples: INITIAL,
        })
    );

    // Just over: accepted, nothing else changes.
    let over = run_cubic(b0.next_up(), 0).unwrap();
    assert!(same_fit(&over, &reference));
}

/// The same with the budget not at zero but at the initial count (`>` is
/// what refuses, see below): a first round that already meets the request is
/// returned for every budget from 0 up, and the budget does not change it.
#[test]
fn a_budget_under_at_and_over_the_initial_count_does_not_change_a_met_request() {
    let reference = run_cubic(1e30, 0).unwrap();
    for max_samples in [0, INITIAL - 1, INITIAL, INITIAL + 1, 100_000] {
        let fit = run_cubic(1e30, max_samples).unwrap();
        assert!(same_fit(&fit, &reference), "budget {max_samples}");
    }
}

// ---------------------------------------------------------------------
// (6) The budget.
// ---------------------------------------------------------------------

/// An ellipse (radii 3 and 2) in a plane that is oblique to the axes, with
/// the exact map `(3 cos t, 2 sin t)`: the p-curve is not polynomial, so a
/// tight request needs refinement.
fn run_ellipse(tolerance: f64, max_samples: usize) -> Result<PcurveFit, FitError> {
    let frame = Frame::new(
        Point3::new(1.0, 2.0, 3.0),
        Vector3::new(1.0, 2.0, 2.0),
        Vector3::new(2.0, -1.0, 0.0),
        tol(),
    )
    .unwrap();
    let ellipse =
        geometry::Ellipse::new(frame, 3.0, 2.0, range(0.0, std::f64::consts::TAU), tol()).unwrap();
    let surface = Plane::new(frame, range(-5.0, 5.0), range(-5.0, 5.0), tol()).unwrap();
    let map = |t: f64| Point2::new(3.0 * t.cos(), 2.0 * t.sin());
    fit_pcurve(
        &ellipse,
        &surface,
        Some(&map),
        PcurveLimits {
            tolerance: fit_tolerance(tolerance),
            degree: 3,
            max_interior_knots: 400,
            max_samples,
        },
    )
}

/// Refinement stops before going over the budget: the budget `N` that a run
/// ended on is enough (`count > max_samples` refuses, so `N` itself is
/// fine), and `N - 1` is not.
#[test]
fn the_budget_is_refused_only_above_it() {
    let tolerance = 1e-6;
    let reference = run_ellipse(tolerance, 1_000_000).unwrap();
    let n = reference.samples;
    assert!(n > INITIAL, "the request must need refinement: {n} samples");
    assert!(reference.bound <= tolerance);

    // At the count it ended on: identical.
    let at = run_ellipse(tolerance, n).unwrap();
    assert!(same_fit(&at, &reference));
    // Over it: identical.
    let over = run_ellipse(tolerance, n + 1).unwrap();
    assert!(same_fit(&over, &reference));

    // Under it: refused, with this round's bound, not met, and its count,
    // which is not over the budget.
    match run_ellipse(tolerance, n - 1).err() {
        Some(FitError::PcurveBoundNotMet {
            bound,
            tolerance: asked,
            samples,
        }) => {
            assert_eq!(asked, tolerance);
            assert!(bound > tolerance, "{bound} meets {tolerance}");
            assert!(samples < n, "{samples} samples over a budget of {}", n - 1);
        }
        other => panic!("{other:?}"),
    }
}

/// The budget at the initial count lets the first round be judged and
/// forbids any refinement (a refinement adds at least one sample): the count
/// in the error is the initial one.
#[test]
fn a_budget_equal_to_the_initial_count_allows_no_refinement() {
    for max_samples in [0, INITIAL - 1, INITIAL] {
        match run_ellipse(1e-6, max_samples).err() {
            Some(FitError::PcurveBoundNotMet { samples, .. }) => {
                assert_eq!(samples, INITIAL, "budget {max_samples}");
            }
            other => panic!("budget {max_samples}: {other:?}"),
        }
    }
}

/// The line `C(t) = (t, 0, 0)` over `[0, 8]` in the plane `z = 0`, with its
/// exact map `(t, 0)` and a p-curve of degree 1 with no interior knots: the
/// chord, fixed by its two ends, so every round fits the same p-curve. At the
/// samples, which are whole numbers and their halves, everything is exact:
/// the error is 0, its second derivative is 0, and the bound on `|e'''|` is 0.
/// So an interval's bound is the larger of its two ends' rounding allowances,
/// `32 eps (|S(p(t))| + |C(t)|) = 64 eps t`: the interval `[k, k + 1]` has the
/// bound `64 eps (k + 1)`, exactly.
fn run_counted_line(tolerance: f64, max_samples: usize) -> Result<PcurveFit, FitError> {
    let map = |t: f64| Point2::new(t, 0.0);
    fit_pcurve(
        &x_line(0.0, 8.0),
        &plane((-10.0, 10.0), (-10.0, 10.0)),
        Some(&map),
        PcurveLimits {
            tolerance: fit_tolerance(tolerance),
            degree: 1,
            max_interior_knots: 0,
            max_samples,
        },
    )
}

fn refused_samples(result: Result<PcurveFit, FitError>) -> usize {
    match result {
        Err(FitError::PcurveBoundNotMet { samples, .. }) => samples,
        other => panic!("{other:?}"),
    }
}

/// An interval whose bound equals the request is not over it: `c > tolerance`
/// is what counts against the budget and what is cut in two, in both places.
///
/// On `run_counted_line` the two largest interval bounds are `512 eps`
/// (`[7, 8]`) and `448 eps` (`[6, 7]`). The request is `448 eps`, so `[6, 7]`
/// is exactly at it, and the budget is the first round's 9 samples plus 1.
/// At the request: one interval is over, so the round's 9 + 1 fits the
/// budget and `[7, 8]` alone is cut; the next round, of 10 samples, still has
/// `[7.5, 8]` over (`512 eps`), and is refused with its 10. One ulp under the
/// request: two intervals are over, 9 + 2 is over the budget, and the first
/// round is refused with its 9. One ulp over: as at it.
///
/// A count of `>=` would refuse at the request with 9; a cut of `>=` would
/// cut `[6, 7]` too and report 11.
#[test]
fn an_interval_exactly_at_the_request_is_not_over_it() {
    let eps = f64::EPSILON;
    // The closed form, checked against the largest interval bound.
    match run_counted_line(1e-30, 0) {
        Err(FitError::PcurveBoundNotMet { bound, samples, .. }) => {
            assert_eq!(bound.to_bits(), (512.0 * eps).to_bits());
            assert_eq!(samples, INITIAL);
        }
        other => panic!("{other:?}"),
    }
    let c2 = 448.0 * eps;
    let budget = INITIAL + 1;
    assert_eq!(refused_samples(run_counted_line(c2, budget)), INITIAL + 1);
    assert_eq!(
        refused_samples(run_counted_line(c2.next_up(), budget)),
        INITIAL + 1
    );
    assert_eq!(
        refused_samples(run_counted_line(c2.next_down(), budget)),
        INITIAL
    );
}

/// The target of each fit of `(u, v)` is the request over four times the
/// surface's bound on `|S_u| + |S_v|`, exactly: 2 on a plane, `r + 1` on a
/// cylinder of radius `r`. A fit that cannot reach it (no interior knots for
/// an ellipse) reports that target as its tolerance.
#[test]
fn the_fit_of_u_v_aims_at_a_quarter_of_the_request_over_the_surface_speed() {
    let circle = |frame: Frame, radius: f64| {
        geometry::Ellipse::new(
            frame,
            radius * 1.5,
            radius,
            range(0.0, std::f64::consts::TAU),
            tol(),
        )
        .unwrap()
    };
    let limits = |tolerance: f64| PcurveLimits {
        tolerance: fit_tolerance(tolerance),
        degree: 3,
        max_interior_knots: 0,
        max_samples: 100_000,
    };
    let target_of = |result: Result<PcurveFit, FitError>| match result {
        Err(FitError::ToleranceNotMet { tolerance, .. }) => tolerance,
        other => panic!("{other:?}"),
    };
    let tolerance = 1e-6;

    // A plane: the ellipse in it, mapped to its own coordinates.
    let surface = plane((-5.0, 5.0), (-5.0, 5.0));
    let map = |t: f64| Point2::new(3.0 * t.cos(), 2.0 * t.sin());
    let got = target_of(fit_pcurve(
        &circle(xy_frame(), 2.0),
        &surface,
        Some(&map),
        limits(tolerance),
    ));
    assert_eq!(got.to_bits(), (tolerance / (4.0 * 2.0)).to_bits());

    // A cylinder of radius 10: an oblique ellipse cut from it, at its angle.
    let r = 10.0;
    let theta = 0.5_f64;
    let (s, c) = theta.sin_cos();
    let tilted = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(-s, 0.0, c),
        Vector3::new(c, 0.0, s),
        tol(),
    )
    .unwrap();
    let ellipse =
        geometry::Ellipse::new(tilted, r / c, r, range(0.0, std::f64::consts::TAU), tol()).unwrap();
    let cylinder = Cylinder::new(
        xy_frame(),
        r,
        ParameterRange::FULL_TURN,
        range(-20.0, 20.0),
        tol(),
    )
    .unwrap();
    let amplitude = r * theta.tan();
    let map = move |t: f64| Point2::new(t, amplitude * t.cos());
    let got = target_of(fit_pcurve(
        &ellipse,
        &cylinder,
        Some(&map),
        limits(tolerance),
    ));
    assert_eq!(got.to_bits(), (tolerance / (4.0 * (r + 1.0))).to_bits());
}

// ---------------------------------------------------------------------
// (7) The degree of `fit_pcurve`.
// ---------------------------------------------------------------------

fn limits(degree: usize) -> PcurveLimits {
    PcurveLimits {
        tolerance: fit_tolerance(1e-6),
        degree,
        max_interior_knots: 4,
        max_samples: 1000,
    }
}

/// `C(t) = (t, 0, 0)` over `[0, 8]` in a plane, map `(t, 0)`.
fn line_fit(degree: usize, map: Option<&dyn Fn(f64) -> Point2>) -> Result<PcurveFit, FitError> {
    let curve = x_line(0.0, 8.0);
    let surface = plane((-10.0, 10.0), (-10.0, 10.0));
    fit_pcurve(&curve, &surface, map, limits(degree))
}

fn is_invalid_degree(result: &Result<PcurveFit, FitError>, degree: usize) -> bool {
    matches!(
        result,
        Err(FitError::Nurbs(NurbsError::InvalidDegree { degree: d })) if *d == degree
    )
}

/// Degree 0 and `MAX_DEGREE + 1` are refused (`degree == 0 || degree >
/// MAX_DEGREE`); degree 1 and `MAX_DEGREE` are not refused for their degree.
#[test]
fn the_degree_range_of_a_pcurve_fit() {
    let map = |t: f64| Point2::new(t, 0.0);
    assert!(is_invalid_degree(&line_fit(0, Some(&map)), 0));
    assert!(is_invalid_degree(
        &line_fit(MAX_DEGREE + 1, Some(&map)),
        MAX_DEGREE + 1
    ));
    let one = line_fit(1, Some(&map)).unwrap();
    assert!(one.bound.is_finite());
    assert!(!is_invalid_degree(
        &line_fit(MAX_DEGREE, Some(&map)),
        MAX_DEGREE
    ));
}

// ---------------------------------------------------------------------
// (8) The order of the errors of `fit_pcurve`.
// ---------------------------------------------------------------------

fn opaque_fit(
    curve_opaque: bool,
    surface_opaque: bool,
    degree: usize,
    map: Option<&dyn Fn(f64) -> Point2>,
) -> Result<PcurveFit, FitError> {
    let line = x_line(0.0, 8.0);
    let base = plane((-10.0, 10.0), (-10.0, 10.0));
    let opaque_curve = OpaqueCurve(line);
    let opaque_surface = OpaqueSurface(base);
    let curve: &dyn Curve = if curve_opaque { &opaque_curve } else { &line };
    let surface: &dyn Surface = if surface_opaque {
        &opaque_surface
    } else {
        &base
    };
    fit_pcurve(curve, surface, map, limits(degree))
}

/// Each error beats the ones after it, with everything after it also wrong:
/// `InvalidDegree`, `UnsupportedCurve`, `UnsupportedSurface`,
/// `NoParameterMap`.
#[test]
fn the_errors_of_a_pcurve_fit_come_in_order() {
    let map = |t: f64| Point2::new(t, 0.0);

    // All four wrong, with and without a map.
    assert!(is_invalid_degree(&opaque_fit(true, true, 0, None), 0));
    assert!(is_invalid_degree(
        &opaque_fit(true, true, MAX_DEGREE + 1, Some(&map)),
        MAX_DEGREE + 1
    ));
    // The degree is right.
    assert_eq!(
        opaque_fit(true, true, 3, None).err(),
        Some(FitError::UnsupportedCurve)
    );
    assert_eq!(
        opaque_fit(true, true, 3, Some(&map)).err(),
        Some(FitError::UnsupportedCurve)
    );
    // The curve is known.
    assert_eq!(
        opaque_fit(false, true, 3, None).err(),
        Some(FitError::UnsupportedSurface)
    );
    assert_eq!(
        opaque_fit(false, true, 3, Some(&map)).err(),
        Some(FitError::UnsupportedSurface)
    );
    // The surface is known too: only the map is missing.
    assert_eq!(
        opaque_fit(false, false, 3, None).err(),
        Some(FitError::NoParameterMap)
    );
    // An unsupported curve with a known surface.
    assert_eq!(
        opaque_fit(true, false, 3, None).err(),
        Some(FitError::UnsupportedCurve)
    );
}

/// A cylinder is a known shape too, so it gets as far as the map.
#[test]
fn a_known_curve_and_surface_without_a_map_need_a_map() {
    let cylinder =
        Cylinder::new(xy_frame(), 1.0, range(0.0, 1.0), range(-5.0, 5.0), tol()).unwrap();
    let result = fit_pcurve(&x_line(0.0, 1.0), &cylinder, None, limits(3));
    assert_eq!(result.err(), Some(FitError::NoParameterMap));
}

/// A map point that is not finite is reported by the index of its sample;
/// the first index wins. With one piece of domain `[0, 8]` and degree 3 there
/// are 8 intervals and the sample `j` is `t = j`.
#[test]
fn a_map_point_that_is_not_finite_is_reported_by_index() {
    let at_or_after = |first: f64, value: Point2| {
        move |t: f64| {
            if t >= first {
                value
            } else {
                Point2::new(t, 0.0)
            }
        }
    };
    for (first, index) in [(0.0, 0), (1.0, 1), (3.0, 3), (7.0, 7), (8.0, 8)] {
        for bad in [
            Point2::new(f64::NAN, 0.0),
            Point2::new(0.0, f64::INFINITY),
            Point2::new(f64::NEG_INFINITY, f64::NAN),
        ] {
            let map = at_or_after(first, bad);
            assert_eq!(
                line_fit(3, Some(&map)).err(),
                Some(FitError::NonFinitePoint { index }),
                "from t = {first}"
            );
        }
    }
    // Two separate faults: the lower index is the one reported.
    let map = |t: f64| {
        if t == 5.0 {
            Point2::new(f64::INFINITY, 0.0)
        } else if t == 3.0 {
            Point2::new(0.0, f64::NAN)
        } else {
            Point2::new(t, 0.0)
        }
    };
    assert_eq!(
        line_fit(3, Some(&map)).err(),
        Some(FitError::NonFinitePoint { index: 3 })
    );
}

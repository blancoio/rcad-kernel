//! Fitting a p-curve at its edge's parameter.

use crate::pcurve_bound::{Setup, check_shapes, surface_speed};
use crate::{ApproximationLimits, EndCondition, FitError, FitTolerance, approximate_curve_2d};
use geometry::{Curve, Point2, Surface};
use nurbs::{MAX_DEGREE, NurbsCurve2, NurbsError};

/// The intervals each piece of the domain is first cut into, at least.
const INITIAL_INTERVALS: usize = 8;

/// What [`fit_pcurve`] is allowed, and what it must reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PcurveLimits {
    /// The largest bound on the 3D error accepted. A bound exactly at it is
    /// accepted.
    pub tolerance: FitTolerance,
    /// The degree of the p-curve, from 1 to [`MAX_DEGREE`].
    pub degree: usize,
    /// The most interior knots each fit of `(u, v)` to the samples may use.
    pub max_interior_knots: usize,
    /// Refinement stops before the samples go over this many. A value below
    /// the number of the first round means no refinement: that round is
    /// judged alone, and it is not an error. It is also the only limit on
    /// the work and memory of a request that cannot be met, as with a map
    /// that is wrong: refinement goes on until it would pass this count, so a
    /// value near `usize::MAX` runs out of memory before it refuses.
    pub max_samples: usize,
}

/// What [`fit_pcurve`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct PcurveFit {
    /// The p-curve. Its domain is the curve's, and its ends are the map's
    /// values at the ends, bit for bit.
    pub curve: NurbsCurve2,
    /// A bound on `|S(p(t)) - C(t)|` over the domain: what
    /// [`pcurve_error_bound`](crate::pcurve_error_bound) gives for `curve`
    /// over the final samples. Not over the request's `tolerance`: a bound
    /// exactly at it meets it. See
    /// [`pcurve_error_bound`](crate::pcurve_error_bound) for what it assumes
    /// and for how a caller stores it.
    pub bound: f64,
    /// How many parameters the last round sampled.
    pub samples: usize,
}

/// A p-curve `p` of the given degree for `curve` on `surface`, at the same
/// parameter: `S(p(t))` is near `C(t)` for each `t` of the curve's domain.
/// The result carries a bound on the 3D error that is at most the request.
///
/// `map` gives the `(u, v)` of the surface point of `curve` at `t`, from the
/// caller's own knowledge of the two shapes. It is not trusted: the bound
/// measures the 3D error of the fitted p-curve, whatever the map says. Without
/// a map, `NoParameterMap` is the error for every surface for now.
///
/// The domain is cut at the curve's [breaks](Curve::breaks); each piece into
/// at least 8 equal intervals, and as many as `degree`. A p-curve is fitted
/// through the mapped points, with its ends fixed at the mapped ends, bit
/// for bit, so that p-curves that meet there meet exactly. The fit chooses its
/// knots among the sample parameters, as [`approximate_curve_2d`] does; its
/// target is a distance in `(u, v)` of the request over four times a bound on
/// how far `S` moves for a unit step, which is only a target. Then
/// [`pcurve_error_bound`](crate::pcurve_error_bound) judges it, over the
/// samples. If the bound is over the request, each interval over it is cut in
/// two and the fit is made again from scratch, until it is met or a limit is.
/// Nothing is random, so equal inputs give the same bits.
///
/// Success is `bound <= tolerance`, as a fit does. The geometric check of an
/// edge against its faces (S3) compares strictly (`<`), so a caller that stores
/// the bound as the edge's tolerance stores `bound.next_up()`.
///
/// The bound is one on the 3D error, not the largest sampled error. It holds
/// to rounding beyond the allowance described for
/// [`pcurve_error_bound`](crate::pcurve_error_bound), and assumes that the
/// p-curve stays inside the surface's domain between samples; the samples are
/// checked. The shapes with bounds are those of
/// [`pcurve_error_bound`](crate::pcurve_error_bound); any other is refused by
/// name.
///
/// Fails, in this order:
///
/// 1. `Nurbs(InvalidDegree)` for degree 0 or above [`MAX_DEGREE`].
/// 2. `UnsupportedCurve`, then `UnsupportedSurface`.
/// 3. `NoParameterMap` if `map` is `None`.
/// 4. `Geometry`, from evaluating `curve` at a sample.
/// 5. `NonFinitePoint { index }`, if `map` gives a point that is not finite
///    at sample `index`, the first.
/// 6. The errors of [`approximate_curve_2d`], as they are. Their residuals and
///    tolerance are in `(u, v)`, not in millimetres.
/// 7. The errors of the bound, from `Nurbs(Overflow)` on, as
///    [`pcurve_error_bound`](crate::pcurve_error_bound) lists them. They
///    include `Geometry` for a map that leaves the surface.
/// 8. `PcurveBoundNotMet`, with the round's bound and number of samples, if
///    refining would go over `max_samples`, or a midpoint is no longer
///    between its ends.
///
/// ```
/// use fit::{FitTolerance, PcurveLimits, fit_pcurve};
/// use geometry::{Circle, Cylinder, Frame, ParameterRange, Point2, Point3, Vector3};
/// use numeric::Tolerance;
///
/// let tolerance = Tolerance::new(1e-9, 1e-11)?;
/// let at = |z: f64| {
///     Frame::new(
///         Point3::new(0.0, 0.0, z),
///         Vector3::new(0.0, 0.0, 1.0),
///         Vector3::new(1.0, 0.0, 0.0),
///         tolerance,
///     )
/// };
/// // A circle of radius 10 at height 0.25 on the cylinder of radius 10: the
/// // cylinder's angle is the circle's parameter, and v is the height.
/// let circle = Circle::new(at(0.25)?, 10.0, ParameterRange::FULL_TURN, tolerance)?;
/// let cylinder = Cylinder::new(
///     at(0.0)?,
///     10.0,
///     ParameterRange::FULL_TURN,
///     ParameterRange::new(-1.0, 1.0)?,
///     tolerance,
/// )?;
/// let limits = PcurveLimits {
///     tolerance: FitTolerance::new(1e-6)?,
///     degree: 3,
///     max_interior_knots: 100,
///     max_samples: 10_000,
/// };
/// let map = |t: f64| Point2::new(t, 0.25);
/// let fit = fit_pcurve(&circle, &cylinder, Some(&map), limits)?;
/// assert!(fit.bound <= 1e-6);
/// // An edge's tolerance is stored one step above, since the check is strict.
/// let stored = fit.bound.next_up();
/// assert!(fit.bound < stored);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn fit_pcurve(
    curve: &dyn Curve,
    surface: &dyn Surface,
    map: Option<&dyn Fn(f64) -> Point2>,
    limits: PcurveLimits,
) -> Result<PcurveFit, FitError> {
    let degree = limits.degree;
    if degree == 0 || degree > MAX_DEGREE {
        return Err(NurbsError::InvalidDegree { degree }.into());
    }
    check_shapes(curve, surface)?;
    let Some(map) = map else {
        return Err(FitError::NoParameterMap);
    };

    let tolerance = limits.tolerance.distance();
    let mut samples = initial_samples(curve, degree);
    for &t in &samples {
        curve.evaluate(t)?;
    }

    // The request in `(u, v)`: a quarter of it over how far the surface moves
    // for a unit step. A bound that cannot be worked out is reported later,
    // by the bound itself.
    let speed = surface_speed(surface).unwrap_or(1.0);
    let target =
        (tolerance / (4.0 * speed.max(f64::MIN_POSITIVE))).clamp(f64::MIN_POSITIVE, f64::MAX);
    let approximation = ApproximationLimits {
        tolerance: FitTolerance::new(target)?,
        max_interior_knots: limits.max_interior_knots,
    };

    loop {
        let mut uv = Vec::with_capacity(samples.len());
        for (index, &t) in samples.iter().enumerate() {
            let point = map(t);
            if !(point.u.is_finite() && point.v.is_finite()) {
                return Err(FitError::NonFinitePoint { index });
            }
            uv.push(point);
        }
        let (first, last) = (uv[0], uv[uv.len() - 1]);
        let fixed = |position| EndCondition::Fixed {
            position,
            derivatives: &[],
        };
        let pcurve = approximate_curve_2d(
            degree,
            &samples,
            &uv,
            fixed(first),
            fixed(last),
            approximation,
        )?
        .curve;

        let setup = Setup::new(curve, surface, &pcurve, &[])?;
        let intervals = setup.intervals(&samples)?;
        let bound = intervals.iter().copied().fold(0.0, f64::max);
        if bound <= tolerance {
            return Ok(PcurveFit {
                curve: pcurve,
                bound,
                samples: samples.len(),
            });
        }

        let refused = || FitError::PcurveBoundNotMet {
            bound,
            tolerance,
            samples: samples.len(),
        };
        let over = intervals.iter().filter(|&&c| c > tolerance).count();
        if samples.len().saturating_add(over) > limits.max_samples {
            return Err(refused());
        }
        let mut refined = Vec::with_capacity(samples.len() + over);
        for (window, &c) in samples.windows(2).zip(&intervals) {
            refined.push(window[0]);
            if c > tolerance {
                let middle = window[0] + (window[1] - window[0]) / 2.0;
                if !(window[0] < middle && middle < window[1]) {
                    return Err(refused());
                }
                refined.push(middle);
            }
        }
        refined.push(samples[samples.len() - 1]);
        samples = refined;
    }
}

/// The ends of the domain and the curve's breaks, each piece cut into
/// `max(8, degree)` equal intervals.
fn initial_samples(curve: &dyn Curve, degree: usize) -> Vec<f64> {
    let domain = curve.domain();
    let mut cuts = vec![domain.start()];
    cuts.extend(curve.breaks());
    cuts.push(domain.end());
    let count = INITIAL_INTERVALS.max(degree);
    let mut samples = vec![domain.start()];
    for window in cuts.windows(2) {
        let (a, b) = (window[0], window[1]);
        for i in 1..count {
            samples.push(a + (b - a) * (i as f64 / count as f64));
        }
        samples.push(b);
    }
    // Pieces too short to cut apart collapse to their ends.
    samples.dedup();
    samples
}

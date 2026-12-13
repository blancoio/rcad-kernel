//! A bound on the 3D error of a p-curve: how far `S(p(t))` is from `C(t)`.
//!
//! The error `e(t) = S(p(t)) - C(t)` is a vector function of `t`. On a sample
//! interval `[t0, t1]` of length `h`, on which `e` is twice differentiable,
//! linear interpolation of `e` between its ends is off by at most
//! `h^2 / 8` times the largest `|e''|`, so
//! `|e(t)| <= max(|e(t0)|, |e(t1)|) + h^2/8 sup|e''|`.
//! The second derivative is itself bounded by its value at the nearer end plus
//! `h / 2` times a bound on `|e'''|`. At each sample `e` and `e''` are worked
//! out; the bound on `|e'''|` is one number for the whole curve, from the
//! chain rule and bounds on the derivatives of `C`, of `S` and of each of
//! `p`'s two coordinates, `u` and `v`, taken apart.
//!
//! The shapes' bounds are closed forms for the analytic ones, and come from
//! control points for splines (`nurbs`'s `derivative_bounds` and
//! `partial_bounds`).

use crate::FitError;
use geometry::{
    Circle, Curve, Curve2, Curve2Derivatives, CurveDerivatives, Cylinder, Ellipse, GeometryError,
    Line, ParameterRange, Plane, Point2, Side, Surface, SurfaceDerivatives, Vector3,
};
use nurbs::{NurbsCurve, NurbsCurve2, NurbsSurface};

/// The allowance for rounding in each sampled quantity, times the magnitudes
/// it was computed from.
const GAMMA: f64 = 32.0 * f64::EPSILON;

/// Bounds on the derivatives of a curve, orders 0 to 3, whose order 0 is not
/// used.
enum CurveShape<'a> {
    Known([f64; 4]),
    Spline(&'a NurbsCurve),
}

enum SurfaceShape<'a> {
    Known([[f64; 4]; 4]),
    Spline(&'a NurbsSurface),
}

impl CurveShape<'_> {
    /// The shape of `curve`, from its type alone, or `UnsupportedCurve`.
    fn of(curve: &dyn Curve) -> Result<CurveShape<'_>, FitError> {
        let any = curve.as_any();
        if let Some(line) = any.downcast_ref::<Line>() {
            Ok(CurveShape::Known([
                0.0,
                line.direction().length().max(1.0),
                0.0,
                0.0,
            ]))
        } else if let Some(circle) = any.downcast_ref::<Circle>() {
            let r = circle.radius();
            Ok(CurveShape::Known([r, r, r, r]))
        } else if let Some(ellipse) = any.downcast_ref::<Ellipse>() {
            let m = ellipse.x_radius().max(ellipse.y_radius());
            Ok(CurveShape::Known([m, m, m, m]))
        } else if let Some(spline) = any.downcast_ref::<NurbsCurve>() {
            Ok(CurveShape::Spline(spline))
        } else {
            Err(FitError::UnsupportedCurve)
        }
    }

    fn bounds(&self) -> Result<[f64; 4], FitError> {
        match self {
            CurveShape::Known(b) => Ok(*b),
            CurveShape::Spline(spline) => Ok(spline.derivative_bounds()?),
        }
    }
}

impl SurfaceShape<'_> {
    /// The shape of `surface`, from its type alone, or `UnsupportedSurface`.
    fn of(surface: &dyn Surface) -> Result<SurfaceShape<'_>, FitError> {
        let any = surface.as_any();
        if any.is::<Plane>() {
            let mut b = [[0.0; 4]; 4];
            b[1][0] = 1.0;
            b[0][1] = 1.0;
            Ok(SurfaceShape::Known(b))
        } else if let Some(cylinder) = any.downcast_ref::<Cylinder>() {
            let mut b = [[0.0; 4]; 4];
            for row in b.iter_mut().skip(1) {
                row[0] = cylinder.radius();
            }
            b[0][1] = 1.0;
            Ok(SurfaceShape::Known(b))
        } else if let Some(spline) = any.downcast_ref::<NurbsSurface>() {
            Ok(SurfaceShape::Spline(spline))
        } else {
            Err(FitError::UnsupportedSurface)
        }
    }

    fn bounds(&self) -> Result<[[f64; 4]; 4], FitError> {
        match self {
            SurfaceShape::Known(b) => Ok(*b),
            SurfaceShape::Spline(spline) => Ok(spline.partial_bounds()?),
        }
    }
}

/// Fails with `UnsupportedCurve`, then `UnsupportedSurface`, if either is of a
/// type with no bounds.
pub(crate) fn check_shapes(curve: &dyn Curve, surface: &dyn Surface) -> Result<(), FitError> {
    CurveShape::of(curve)?;
    SurfaceShape::of(surface)?;
    Ok(())
}

/// A bound on `|S_u| + |S_v|` over the whole surface: how far a point of the
/// surface moves for a unit change of `u` and `v`. Fails with
/// `UnsupportedSurface`, or `Nurbs(Overflow)` for a spline.
pub(crate) fn surface_speed(surface: &dyn Surface) -> Result<f64, FitError> {
    let b = SurfaceShape::of(surface)?.bounds()?;
    Ok(b[1][0] + b[0][1])
}

/// What the chain rule needs from the shapes: the bounds on the first and the
/// third derivative of the error.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Constants {
    /// A bound on `|e'|`, for intervals next to a break of the surface.
    first: f64,
    /// A bound on `|e'''|`.
    third: f64,
    /// A bound on `|u'|` of the p-curve.
    u_speed: f64,
    /// A bound on `|v'|` of the p-curve.
    v_speed: f64,
}

impl Constants {
    /// `s[i][j]` bounds the `(i, j)` partial of `S`, `c[k]` the `k`-th
    /// derivative of `C`, and `u[k]` and `v[k]` those of the p-curve's two
    /// coordinates, for `k` up to 3.
    ///
    /// The coordinates are bounded apart, not by one bound on `|p^(k)|`: on a
    /// cylinder `u` often moves at a unit rate while `v` swings widely, and one
    /// bound for both would multiply `S_uuu` by the cube of `v`'s rate.
    fn new(s: &[[f64; 4]; 4], c: &[f64; 4], u: &[f64; 4], v: &[f64; 4]) -> Self {
        let (u1, u2, u3) = (u[1], u[2], u[3]);
        let (v1, v2, v3) = (v[1], v[2], v[3]);
        let first = s[1][0] * u1 + s[0][1] * v1 + c[1];
        let cubic = s[3][0] * u1 * u1 * u1
            + 3.0 * s[2][1] * u1 * u1 * v1
            + 3.0 * s[1][2] * u1 * v1 * v1
            + s[0][3] * v1 * v1 * v1;
        let mixed = s[2][0] * u1 * u2 + s[1][1] * (u1 * v2 + u2 * v1) + s[0][2] * v1 * v2;
        let third = cubic + 3.0 * mixed + s[1][0] * u3 + s[0][1] * v3 + c[3];
        Self {
            first,
            third,
            u_speed: u1,
            v_speed: v1,
        }
    }
}

/// Bounds on the derivatives of the p-curve's `u` and of its `v`, orders 0 to
/// 3: each coordinate is bounded as a curve of its own, with the same knots
/// and weights, and the bound on the whole p-curve caps both.
fn coordinate_bounds(pcurve: &NurbsCurve2) -> Result<([f64; 4], [f64; 4]), FitError> {
    let whole = pcurve.derivative_bounds()?;
    let along = |pick: fn(&Point2) -> Point2| -> Result<[f64; 4], FitError> {
        let points = pcurve.control_points().iter().map(pick).collect();
        let part = NurbsCurve2::new(pcurve.knots().clone(), points, pcurve.weights().to_vec())?;
        let mut b = part.derivative_bounds()?;
        for (bk, wk) in b.iter_mut().zip(whole) {
            *bk = bk.min(wk);
        }
        Ok(b)
    };
    Ok((
        along(|p| Point2::new(p.u, 0.0))?,
        along(|p| Point2::new(0.0, p.v))?,
    ))
}

/// Everything a bound needs about the three shapes, found once.
pub(crate) struct Setup<'a> {
    curve: &'a dyn Curve,
    surface: &'a dyn Surface,
    pcurve: &'a NurbsCurve2,
    constants: Constants,
    u_breaks: Vec<f64>,
    v_breaks: Vec<f64>,
    /// Where a derivative of the curve or the p-curve may jump.
    breaks: Vec<f64>,
}

impl<'a> Setup<'a> {
    /// Classifies the shapes, checks the domains and `parameters`, then works
    /// out the constants: the order of the errors of [`pcurve_error_bound`],
    /// as far as they are about the shapes and the parameters.
    pub(crate) fn new(
        curve: &'a dyn Curve,
        surface: &'a dyn Surface,
        pcurve: &'a NurbsCurve2,
        parameters: &[f64],
    ) -> Result<Self, FitError> {
        let curve_shape = CurveShape::of(curve)?;
        let surface_shape = SurfaceShape::of(surface)?;
        if pcurve.domain() != curve.domain() {
            return Err(FitError::PcurveDomainMismatch {
                curve: curve.domain(),
                pcurve: pcurve.domain(),
            });
        }
        check_parameters(curve.domain(), parameters)?;
        Self::from_shapes(curve, surface, pcurve, &curve_shape, &surface_shape)
    }

    fn from_shapes(
        curve: &'a dyn Curve,
        surface: &'a dyn Surface,
        pcurve: &'a NurbsCurve2,
        curve_shape: &CurveShape<'_>,
        surface_shape: &SurfaceShape<'_>,
    ) -> Result<Self, FitError> {
        let (u, v) = coordinate_bounds(pcurve)?;
        let constants = Constants::new(&surface_shape.bounds()?, &curve_shape.bounds()?, &u, &v);
        let mut breaks = curve.breaks();
        breaks.extend(pcurve.knots().as_slice().iter().copied().filter(|&k| {
            let d = pcurve.domain();
            k > d.start() && k < d.end()
        }));
        breaks.sort_by(f64::total_cmp);
        breaks.dedup();
        Ok(Self {
            curve,
            surface,
            pcurve,
            constants,
            u_breaks: surface.u_breaks(),
            v_breaks: surface.v_breaks(),
            breaks,
        })
    }

    /// The samples: `parameters` (checked), the two ends of the domain, the
    /// breaks of the curve and the distinct interior knots of the p-curve,
    /// sorted, without repeats.
    pub(crate) fn merged(&self, parameters: &[f64]) -> Vec<f64> {
        let d = self.curve.domain();
        let mut all = Vec::with_capacity(parameters.len() + self.breaks.len() + 2);
        all.push(d.start());
        all.extend_from_slice(parameters);
        all.extend_from_slice(&self.breaks);
        all.push(d.end());
        all.sort_by(f64::total_cmp);
        all.dedup();
        all
    }

    /// For each sample interval, a bound on `|S(p(t)) - C(t)|` over it.
    /// `samples` is ascending, without repeats, with the domain's ends first
    /// and last, and includes every break of the curve and knot of the p-curve.
    pub(crate) fn intervals(&self, samples: &[f64]) -> Result<Vec<f64>, FitError> {
        let count = samples.len();
        let mut points = Vec::with_capacity(count);
        for (j, &t) in samples.iter().enumerate() {
            points.push(self.sample(t, j + 1 < count, j > 0)?);
        }
        let mut out = Vec::with_capacity(count.saturating_sub(1));
        for (pair, window) in points.windows(2).zip(samples.windows(2)) {
            let (a, b) = (&pair[0], &pair[1]);
            let h = window[1] - window[0];
            let value = self.interval(h, a, b);
            if !value.is_finite() {
                return Err(FitError::Overflow);
            }
            out.push(value);
        }
        Ok(out)
    }

    fn interval(&self, h: f64, a: &Sample, b: &Sample) -> f64 {
        let c = &self.constants;
        let (u_pad, v_pad) = (c.u_speed * h / 2.0, c.v_speed * h / 2.0);
        let (u_lo, u_hi) = (a.uv.u.min(b.uv.u) - u_pad, a.uv.u.max(b.uv.u) + u_pad);
        let (v_lo, v_hi) = (a.uv.v.min(b.uv.v) - v_pad, a.uv.v.max(b.uv.v) + v_pad);
        let touches = |breaks: &[f64], lo: f64, hi: f64| breaks.iter().any(|&k| lo <= k && k <= hi);
        let ends = a.error.max(b.error);
        if touches(&self.u_breaks, u_lo, u_hi) || touches(&self.v_breaks, v_lo, v_hi) {
            ends + h / 2.0 * c.first
        } else {
            ends + h * h / 8.0 * (a.after.max(b.before) + h / 2.0 * c.third)
        }
    }

    /// The error at `t` and its second derivative from the sides asked for,
    /// each with its allowance for rounding. The curve is evaluated before
    /// the p-curve, and both before the surface.
    fn sample(&self, t: f64, after: bool, before: bool) -> Result<Sample, FitError> {
        // Where a derivative can jump, both sides are worked out apart.
        let apart = after && before && self.breaks.binary_search_by(|k| k.total_cmp(&t)).is_ok();
        let sides: &[Side] = match (after, apart) {
            (true, true) => &[Side::After, Side::Before],
            (true, false) => &[Side::After],
            (false, _) => &[Side::Before],
        };
        let mut curves = Vec::with_capacity(2);
        for &side in sides {
            curves.push(self.curve.derivatives_from(t, 2, side)?);
        }
        let mut pcurves = Vec::with_capacity(2);
        for &side in sides {
            pcurves.push(self.pcurve.derivatives_from(t, 2, side)?);
        }
        let uv = pcurves[0].point();
        let s = self.surface.derivatives(uv.u, uv.v, 2)?;

        let (x, c) = (s.point(), curves[0].point());
        let gap = norm3(x.x - c.x, x.y - c.y, x.z - c.z);
        let magnitude = norm3(x.x, x.y, x.z) + norm3(c.x, c.y, c.z);

        let first = second_derivative(&s, &curves[0], &pcurves[0])?;
        let last = if sides.len() == 2 {
            second_derivative(&s, &curves[1], &pcurves[1])?
        } else {
            first
        };
        let (after_value, before_value) = if sides.len() == 2 {
            (first, last)
        } else {
            (first, first)
        };
        Ok(Sample {
            uv,
            error: gap + GAMMA * magnitude,
            after: after_value,
            before: before_value,
        })
    }
}

/// One sample: where the p-curve is, the bounded error there and the bounded
/// second derivative of the error from either side.
struct Sample {
    uv: Point2,
    error: f64,
    after: f64,
    before: f64,
}

fn norm3(x: f64, y: f64, z: f64) -> f64 {
    x.hypot(y).hypot(z)
}

/// `|e''|`, its rounding allowance added, with
/// `e'' = S_uu u'^2 + 2 S_uv u' v' + S_vv v'^2 + S_u u'' + S_v v'' - C''`.
fn second_derivative(
    s: &SurfaceDerivatives,
    c: &CurveDerivatives,
    p: &Curve2Derivatives,
) -> Result<f64, FitError> {
    // A shape that gives fewer derivatives than asked for breaks the trait's
    // contract; it is reported as one that cannot give order 2.
    let order = |value: Option<Vector3>| {
        value.ok_or(FitError::Geometry(
            GeometryError::UnsupportedDerivativeOrder {
                requested: 2,
                max: 1,
            },
        ))
    };
    let (s_u, s_v) = (order(s.get(1, 0))?, order(s.get(0, 1))?);
    let (s_uu, s_uv, s_vv) = (
        order(s.get(2, 0))?,
        order(s.get(1, 1))?,
        order(s.get(0, 2))?,
    );
    let c2 = order(c.get(2))?;
    let (Some(p1), Some(p2)) = (p.get(1), p.get(2)) else {
        return Err(FitError::Geometry(
            GeometryError::UnsupportedDerivativeOrder {
                requested: 2,
                max: 1,
            },
        ));
    };
    let (u1, v1, u2, v2) = (p1.u, p1.v, p2.u, p2.v);
    let terms = [
        s_uu * (u1 * u1),
        s_uv * (2.0 * u1 * v1),
        s_vv * (v1 * v1),
        s_u * u2,
        s_v * v2,
        c2 * -1.0,
    ];
    let mut sum = Vector3::ZERO;
    let mut magnitude = 0.0;
    for term in terms {
        sum = sum + term;
        magnitude += term.length();
    }
    Ok(sum.length() + GAMMA * magnitude)
}

/// A bound on `|S(p(t)) - C(t)|` over the curve's whole domain, with `S` the
/// surface, `C` the curve and `p` the p-curve, at the same parameter `t`.
///
/// The bound is not the largest error at the samples: between two samples
/// `h` apart it adds `h^2 / 8` times a bound on the error's second
/// derivative, which the sampled second derivatives and a bound on the third
/// give (see this module's notes). So it is above the true error wherever
/// the p-curve and the curve lie in the pieces assumed, and it comes down by
/// a factor of 8 each time the samples are doubled, for a p-curve that is
/// close to exact. Next to a break of the surface, where `S` has no second
/// derivative to bound, an interval's term is first order, `h / 2` times a
/// bound on `|e'|`: it comes down by 2.
///
/// The samples are `parameters` together with the two ends of the domain,
/// every [break](Curve::breaks) of the curve, and every distinct interior
/// knot of `pcurve`, in order, so that on each interval both curves are
/// smooth. `parameters` must be sorted ascending, may repeat a value, and lie
/// in the curve's domain.
///
/// The bound holds to rounding beyond an allowance: each sampled quantity
/// gets `32 * f64::EPSILON` times the magnitudes it was computed from. It
/// assumes that `p(t)` stays inside the surface's domain between samples;
/// samples are checked, with an exact comparison.
///
/// A bound meets a request `tolerance` with `<=`, as a fit does. The
/// geometric check of an edge against its faces compares strictly (`<`), so
/// a caller that stores this bound as the edge's tolerance stores
/// `bound.next_up()`.
///
/// The shapes with bounds are `Line`, `Circle`, `Ellipse` and `NurbsCurve`,
/// and `Plane`, `Cylinder` and `NurbsSurface`; any other is refused by name.
///
/// Fails, in this order:
///
/// 1. `UnsupportedCurve`, then `UnsupportedSurface`.
/// 2. `PcurveDomainMismatch`, if the domains are not equal exactly.
/// 3. At the first faulty entry of `parameters`: `NonFiniteParameter`,
///    `ParameterOutOfDomain` or `ParametersNotSorted`.
/// 4. `Nurbs(Overflow)`, from the bounds of a spline shape or of the p-curve.
/// 5. `Geometry`, from evaluating a shape at a sample, in sample order, the
///    curve before the p-curve before the surface. It includes a p-curve
///    that is outside the surface's domain at a sample.
/// 6. `Overflow`, if the bound is not finite.
///
/// ```
/// use fit::pcurve_error_bound;
/// use geometry::{Frame, Line, ParameterRange, Plane, Point2, Point3, Vector3};
/// use numeric::Tolerance;
/// use nurbs::{KnotVector, NurbsCurve2};
///
/// let tolerance = Tolerance::new(1e-9, 1e-11)?;
/// let frame = Frame::new(
///     Point3::new(0.0, 0.0, 0.0),
///     Vector3::new(0.0, 0.0, 1.0),
///     Vector3::new(1.0, 0.0, 0.0),
///     tolerance,
/// )?;
/// let range = ParameterRange::new(0.0, 2.0)?;
/// let plane = Plane::new(frame, range, range, tolerance)?;
/// let line = Line::new(Point3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 0.0, 0.0), range, tolerance)?;
/// // The exact p-curve of the line, u = t, v = 0, is within rounding.
/// let knots = KnotVector::new(1, vec![0.0, 0.0, 2.0, 2.0])?;
/// let pcurve = NurbsCurve2::new(
///     knots,
///     vec![Point2::new(0.0, 0.0), Point2::new(2.0, 0.0)],
///     vec![1.0, 1.0],
/// )?;
/// let bound = pcurve_error_bound(&line, &plane, &pcurve, &[1.0])?;
/// assert!(bound < 1e-12);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn pcurve_error_bound(
    curve: &dyn Curve,
    surface: &dyn Surface,
    pcurve: &NurbsCurve2,
    parameters: &[f64],
) -> Result<f64, FitError> {
    let setup = Setup::new(curve, surface, pcurve, parameters)?;
    let samples = setup.merged(parameters);
    let intervals = setup.intervals(&samples)?;
    Ok(intervals.into_iter().fold(0.0, f64::max))
}

/// Fails at the first entry of `parameters` that is not finite, outside the
/// closed `domain`, or smaller than the one before it.
fn check_parameters(domain: ParameterRange, parameters: &[f64]) -> Result<(), FitError> {
    let mut previous = f64::NEG_INFINITY;
    for (index, &parameter) in parameters.iter().enumerate() {
        if !parameter.is_finite() {
            return Err(FitError::NonFiniteParameter { index });
        }
        if domain.check(parameter).is_err() {
            return Err(FitError::ParameterOutOfDomain { index, parameter });
        }
        if parameter < previous {
            return Err(FitError::ParametersNotSorted { index });
        }
        previous = parameter;
    }
    Ok(())
}

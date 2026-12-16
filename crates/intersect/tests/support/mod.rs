//! A checker for the results of intersecting two surfaces.
//!
//! It takes two surfaces, planes or cylinders, and a [`SurfaceIntersection`]
//! claimed for them, samples the result densely, and compares it with what
//! the surfaces say, using only closed forms and `geometry`'s nearest points.
//! It needs nothing from NURBS. Every rule is a [`Violation`], and
//! [`intersection_violations`] returns all of those it finds, so that a test
//! on a damaged result can assert that the rule it broke is among them.
//! [`check_intersection`] panics with the list.
//!
//! The rules, with the thresholds. `tol` is the tolerance's linear value,
//! and a distance equal to it is within it (`<=`).
//!
//! For each curve, at `samples` parameters evenly spaced over its domain:
//! - the point is within `tol` of each surface, else `CurveOffSurface`;
//! - each p-curve has the curve's domain exactly, else `PcurveDomainDiffers`;
//! - each p-curve's parameters are inside the surface's domains, taking a
//!   periodic `u` (a cylinder's, whatever its domain) modulo its period,
//!   else `PcurveOutsideDomain`; one that cannot be evaluated is
//!   `PcurveUnevaluable`;
//! - the surface at the p-curve is within `tol` of the curve, else
//!   `PcurveOffCurve`;
//! - the stated error is at least the largest of the four distances above,
//!   less `roundoff`, else `ErrorUnderstated`;
//! - the flag `closed` is true exactly when the curve's ends are within
//!   `tol`, else `ClosedFlagWrong`.
//!
//! For each point: on both surfaces within `tol` (`PointOffSurface`); its
//! parameters give the point within `tol` on each (`PointParametersOff`); an
//! isolated point lists no curve and a crossing lists at least two
//! (`PointKindWrong`); each listed curve exists and has the point at the
//! listed parameter, within `tol` (`CrossingNotOnCurve`); no two entries name
//! one curve at one parameter (`CrossingEntryRepeated`).
//!
//! A `Found` result with no curve and no point is `FoundWithNoParts`.
//!
//! These are the core rules. The rules that compare the result with the
//! surfaces as a whole (a sign grid for missing branches and contacts,
//! duplicate branches, and coincidence) come in a later part of the checker.

use geometry::{
    Cylinder, GeometryError, ParameterRange, Plane, Point2, Point3, Surface, SurfaceNearest,
};
use intersect::{
    CurveParameter, IntersectionCurve, IntersectionPoint, PointKind, SurfaceIntersection,
};
use numeric::Tolerance;
use std::f64::consts::TAU;

/// Which of the two surfaces a violation is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    First,
    Second,
}

/// One rule a result breaks. Indices are positions in the result's lists.
#[derive(Debug, Clone, PartialEq)]
pub enum Violation {
    /// The surface is neither a plane nor a cylinder.
    Unsupported {
        which: Which,
    },
    /// The curve could not be evaluated over its own domain.
    CurveUnevaluable {
        curve: usize,
    },
    CurveOffSurface {
        curve: usize,
        which: Which,
        parameter: f64,
        distance: f64,
    },
    ErrorUnderstated {
        curve: usize,
        error: f64,
        measured: f64,
    },
    /// A p-curve could not be evaluated at a sample of its own domain.
    PcurveUnevaluable {
        curve: usize,
        which: Which,
    },
    PcurveOffCurve {
        curve: usize,
        which: Which,
        parameter: f64,
        distance: f64,
    },
    PcurveOutsideDomain {
        curve: usize,
        which: Which,
        parameter: f64,
    },
    PcurveDomainDiffers {
        curve: usize,
        which: Which,
    },
    ClosedFlagWrong {
        curve: usize,
        claimed: bool,
    },
    PointOffSurface {
        point: usize,
        which: Which,
        distance: f64,
    },
    PointParametersOff {
        point: usize,
        which: Which,
        distance: f64,
    },
    PointKindWrong {
        point: usize,
    },
    CrossingNotOnCurve {
        point: usize,
        entry: usize,
        distance: f64,
    },
    /// Two entries of one crossing name the same curve at the same
    /// parameter, so they are one branch and not two.
    CrossingEntryRepeated {
        point: usize,
        entry: usize,
        of: usize,
    },
    FoundWithNoParts,
}

/// How densely the checker looks, and its two allowances.
#[derive(Debug, Clone)]
pub struct CheckOptions {
    /// Samples of each curve.
    pub samples: usize,
    /// What a stated error or deviation may fall short of what was measured
    /// by, in millimetres: the rounding of evaluating closed forms.
    pub roundoff: f64,
}

impl Default for CheckOptions {
    fn default() -> Self {
        Self {
            samples: 400,
            roundoff: 1e-9,
        }
    }
}

impl CheckOptions {
    #[must_use]
    pub fn with_samples(mut self, samples: usize) -> Self {
        self.samples = samples;
        self
    }

    #[must_use]
    pub fn with_roundoff(mut self, roundoff: f64) -> Self {
        self.roundoff = roundoff;
        self
    }
}

/// Every rule that `result` breaks for these two surfaces.
pub fn intersection_violations(
    first: &dyn Surface,
    second: &dyn Surface,
    result: &SurfaceIntersection,
    tolerance: Tolerance,
    options: &CheckOptions,
) -> Vec<Violation> {
    let mut out = Vec::new();
    let (Some(a), Some(b)) = (Shape::of(first), Shape::of(second)) else {
        for (which, surface) in [(Which::First, first), (Which::Second, second)] {
            if Shape::of(surface).is_none() {
                out.push(Violation::Unsupported { which });
            }
        }
        return out;
    };
    let checker = Checker {
        surfaces: [(first, a), (second, b)],
        tol: tolerance,
        options,
    };
    checker.run(result, &mut out);
    out
}

/// Panics, listing every violation, if `result` is wrong for the surfaces.
pub fn check_intersection(
    first: &dyn Surface,
    second: &dyn Surface,
    result: &SurfaceIntersection,
    tolerance: Tolerance,
    options: &CheckOptions,
) {
    let violations = intersection_violations(first, second, result, tolerance, options);
    assert!(
        violations.is_empty(),
        "intersection result rejected: {violations:#?}"
    );
}

/// A surface the checker knows in closed form.
#[derive(Clone, Copy)]
enum Shape<'a> {
    Plane(&'a Plane),
    Cylinder(&'a Cylinder),
}

impl<'a> Shape<'a> {
    fn of(surface: &'a dyn Surface) -> Option<Self> {
        let any = surface.as_any();
        any.downcast_ref::<Plane>()
            .map(Self::Plane)
            .or_else(|| any.downcast_ref::<Cylinder>().map(Self::Cylinder))
    }

    fn nearest(&self, p: Point3, tol: Tolerance) -> Result<SurfaceNearest, GeometryError> {
        match self {
            Self::Plane(plane) => plane.nearest_point(p),
            Self::Cylinder(cylinder) => cylinder.nearest_point(p, tol),
        }
    }
}

/// Whether `value <= limit`; false for NaN, which no limit contains.
fn within(value: f64, limit: f64) -> bool {
    value <= limit
}

fn gap(a: Point3, b: Point3) -> f64 {
    (a - b).length()
}

/// `x` brought into `domain`: as it is, or if `periodic` then moved by whole
/// turns to where it lies in the domain, or if it is outside by no more than
/// rounding then clamped.
fn into_domain(domain: ParameterRange, x: f64, periodic: bool) -> Option<f64> {
    const SLACK: f64 = 1e-9;
    if x >= domain.start() && x <= domain.end() {
        return Some(x);
    }
    if periodic {
        let moved = domain.start() + (x - domain.start()).rem_euclid(TAU);
        if moved <= domain.end() + SLACK {
            return Some(moved.min(domain.end()));
        }
    }
    if x >= domain.start() - SLACK && x <= domain.end() + SLACK {
        return Some(x.clamp(domain.start(), domain.end()));
    }
    None
}

/// The point of `surface` at `uv`, `None` if `uv` is outside its domains. A
/// cylinder's `u` is an angle and is taken modulo a turn.
fn point_at(surface: &dyn Surface, shape: Shape<'_>, uv: Point2) -> Option<Point3> {
    let periodic = matches!(shape, Shape::Cylinder(_));
    let u = into_domain(surface.u_domain(), uv.u, periodic)?;
    let v = into_domain(surface.v_domain(), uv.v, false)?;
    surface.evaluate(u, v).ok()
}

/// A curve as a polyline.
type Polyline = Vec<Point3>;

/// The distance from `p` to curve `on.curve` at `on.parameter`, infinite if
/// there is no such curve or parameter.
fn curve_gap(p: Point3, on: &CurveParameter, curves: &[IntersectionCurve]) -> f64 {
    curves
        .get(on.curve)
        .and_then(|c| c.curve.evaluate(on.parameter).ok())
        .map_or(f64::INFINITY, |q| gap(p, q))
}

const BOTH: [Which; 2] = [Which::First, Which::Second];

struct Checker<'a> {
    surfaces: [(&'a dyn Surface, Shape<'a>); 2],
    tol: Tolerance,
    options: &'a CheckOptions,
}

impl Checker<'_> {
    fn limit(&self) -> f64 {
        self.tol.linear()
    }

    fn surface(&self, which: Which) -> &dyn Surface {
        self.surfaces[which as usize].0
    }

    fn shape(&self, which: Which) -> Shape<'_> {
        self.surfaces[which as usize].1
    }

    /// The distance from `p` to the patch of one surface, infinite if it
    /// cannot be told.
    fn distance(&self, which: Which, p: Point3) -> f64 {
        self.shape(which)
            .nearest(p, self.tol)
            .map_or(f64::INFINITY, |n| n.distance)
    }

    /// Whether a distance breaks the limit; an unknown one does.
    fn too_far(&self, distance: f64) -> bool {
        !within(distance, self.limit())
    }

    fn run(&self, result: &SurfaceIntersection, out: &mut Vec<Violation>) {
        let curves = result.curves();
        for (i, c) in curves.iter().enumerate() {
            self.check_curve(i, c, out);
        }
        for (i, point) in result.points().iter().enumerate() {
            self.check_point(i, point, curves, out);
        }
        if matches!(result, SurfaceIntersection::Found { .. })
            && curves.is_empty()
            && result.points().is_empty()
        {
            out.push(Violation::FoundWithNoParts);
        }
    }

    fn check_curve(&self, i: usize, c: &IntersectionCurve, out: &mut Vec<Violation>) {
        let domain = c.curve.domain();
        let n = self.options.samples.max(2);
        let pcurves = [&c.pcurve_first, &c.pcurve_second];
        let differs = pcurves.map(|p| p.domain() != domain);
        // The worst distance and where, of the curve from each surface and
        // of each p-curve's surface point from the curve.
        let mut off = [(0.0_f64, 0.0_f64); 2];
        let mut pcurve_off = [(0.0_f64, 0.0_f64); 2];
        let mut outside = [None; 2];
        let mut unevaluable = [false; 2];
        let mut line = Polyline::with_capacity(n);
        for (s, which) in BOTH.into_iter().enumerate() {
            if differs[s] {
                out.push(Violation::PcurveDomainDiffers { curve: i, which });
            }
        }
        for k in 0..n {
            let t = if k + 1 == n {
                domain.end()
            } else {
                domain.start() + domain.length() * k as f64 / (n - 1) as f64
            };
            let Ok(p) = c.curve.evaluate(t) else {
                out.push(Violation::CurveUnevaluable { curve: i });
                return;
            };
            line.push(p);
            for (s, which) in BOTH.into_iter().enumerate() {
                let d = self.distance(which, p);
                if d > off[s].0 || d.is_nan() {
                    off[s] = (d, t);
                }
                if differs[s] {
                    continue;
                }
                let Ok(uv) = pcurves[s].evaluate(t) else {
                    unevaluable[s] = true;
                    continue;
                };
                match point_at(self.surface(which), self.shape(which), uv) {
                    None => outside[s] = outside[s].or(Some(t)),
                    Some(q) => {
                        let d = gap(p, q);
                        if d > pcurve_off[s].0 || d.is_nan() {
                            pcurve_off[s] = (d, t);
                        }
                    }
                }
            }
        }
        for (s, which) in BOTH.into_iter().enumerate() {
            if self.too_far(off[s].0) {
                out.push(Violation::CurveOffSurface {
                    curve: i,
                    which,
                    parameter: off[s].1,
                    distance: off[s].0,
                });
            }
            if unevaluable[s] {
                out.push(Violation::PcurveUnevaluable { curve: i, which });
            }
            if let Some(parameter) = outside[s] {
                out.push(Violation::PcurveOutsideDomain {
                    curve: i,
                    which,
                    parameter,
                });
            }
            if self.too_far(pcurve_off[s].0) {
                out.push(Violation::PcurveOffCurve {
                    curve: i,
                    which,
                    parameter: pcurve_off[s].1,
                    distance: pcurve_off[s].0,
                });
            }
        }
        let measured = off
            .iter()
            .chain(&pcurve_off)
            .map(|w| w.0)
            .fold(0.0, f64::max);
        if !within(measured, c.error + self.options.roundoff) {
            out.push(Violation::ErrorUnderstated {
                curve: i,
                error: c.error,
                measured,
            });
        }
        let closed = gap(line[0], line[n - 1]) <= self.limit();
        if c.closed != closed {
            out.push(Violation::ClosedFlagWrong {
                curve: i,
                claimed: c.closed,
            });
        }
    }

    fn check_point(
        &self,
        i: usize,
        point: &IntersectionPoint,
        curves: &[IntersectionCurve],
        out: &mut Vec<Violation>,
    ) {
        for (which, uv) in [
            (Which::First, point.uv_first),
            (Which::Second, point.uv_second),
        ] {
            let distance = self.distance(which, point.point);
            if self.too_far(distance) {
                out.push(Violation::PointOffSurface {
                    point: i,
                    which,
                    distance,
                });
            }
            let distance = point_at(self.surface(which), self.shape(which), uv)
                .map_or(f64::INFINITY, |q| gap(point.point, q));
            if self.too_far(distance) {
                out.push(Violation::PointParametersOff {
                    point: i,
                    which,
                    distance,
                });
            }
        }
        let kind_right = match point.kind {
            PointKind::Isolated => point.on_curves.is_empty(),
            PointKind::Crossing => point.on_curves.len() >= 2,
            _ => false,
        };
        if !kind_right {
            out.push(Violation::PointKindWrong { point: i });
        }
        for (entry, on) in point.on_curves.iter().enumerate() {
            if let Some(of) = point.on_curves[..entry]
                .iter()
                .position(|e| e.curve == on.curve && (e.parameter - on.parameter).abs() <= 1e-9)
            {
                out.push(Violation::CrossingEntryRepeated {
                    point: i,
                    entry,
                    of,
                });
            }
            let distance = curve_gap(point.point, on, curves);
            if self.too_far(distance) {
                out.push(Violation::CrossingNotOnCurve {
                    point: i,
                    entry,
                    distance,
                });
            }
        }
    }
}

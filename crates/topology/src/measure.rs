//! Area by integrals on the exact shapes. A face's area is the integral of
//! `|S_u × S_v|` over its region of (u, v); by Green's theorem that is a sum
//! over the loops of the face, each an integral along its p-curves of
//! `F(u, v) dv`, where `F` is the integral of the integrand along `u` from a
//! reference `u₀` of the loop. Both integrals are Gauss-Legendre.
//!
//! A side that is collapsed to a point, at a pole or an apex, runs along a
//! constant `v`, so `dv` is zero there and it needs no special case; a seam is
//! two sides that cancel or add as the loop says.

use crate::{Body, Face, Handle, Loop, LoopBoundary, TopologyError};
use geometry::{Curve2, GeometryError, Surface};
use std::fmt;

/// `2^-53`, the largest relative error of one rounded operation.
const UNIT_ROUNDOFF: f64 = 1.0 / 9_007_199_254_740_992.0;

/// The fewest points per piece that the first estimate uses. The count doubles
/// until the target is met or [`MeasureOptions::max_points`] is passed.
const FIRST_POINTS: usize = 4;

/// A measured quantity and a bound on how far it can be from the exact one.
///
/// The error covers the quadrature, estimated from the change between a rule
/// and one of twice the points, and the rounding in the arithmetic. It does
/// not cover [`Curve2::evaluate`] or [`Surface::derivatives`] being a few ulps
/// off, and for an integrand that is not a polynomial the quadrature part is
/// an estimate and not a proof.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Measure {
    value: f64,
    error: f64,
}

impl Measure {
    pub(crate) fn new(value: f64, error: f64) -> Self {
        Self { value, error }
    }

    /// The measured value, in mm² for an area.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// The achieved error: how far the exact value can be from
    /// [`value`](Self::value), in the same unit. Never negative. The target
    /// that was asked for is [`MeasureOptions::error`].
    pub fn error(&self) -> f64 {
        self.error
    }

    fn plus(self, other: Self) -> Self {
        Self::new(self.value + other.value, self.error + other.error)
    }
}

/// How accurately to measure, and how hard to try.
///
/// `Default` asks for an error of at most `1e-6` of the unit measured, with at
/// most 1024 points per piece in each of the two integrals.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct MeasureOptions {
    error: f64,
    max_points: usize,
}

impl Default for MeasureOptions {
    fn default() -> Self {
        Self {
            error: 1e-6,
            max_points: 1024,
        }
    }
}

impl MeasureOptions {
    /// The largest error to accept, in the unit measured. A result whose error
    /// is `<=` this is returned; for a shell or body it is shared equally
    /// between the faces. Must be finite and zero or more.
    pub fn with_error(mut self, error: f64) -> Self {
        self.error = error;
        self
    }

    /// The most points per piece in each integral, at least 8. Counts of 4, 8,
    /// 16 and so on up to this are tried, and the first estimate needs a
    /// second, so 8 is the least that gives an error.
    pub fn with_max_points(mut self, max_points: usize) -> Self {
        self.max_points = max_points;
        self
    }

    /// The target error that was set: what a result's
    /// [`Measure::error`], the error actually achieved, must be `<=`.
    pub fn error(&self) -> f64 {
        self.error
    }

    /// The most points per piece that was set.
    pub fn max_points(&self) -> usize {
        self.max_points
    }

    fn check(&self) -> Result<()> {
        if self.error.is_finite() && self.error >= 0.0 && self.max_points >= 2 * FIRST_POINTS {
            Ok(())
        } else {
            Err(MeasureError::InvalidOptions)
        }
    }
}

/// Why a measure could not be made.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum MeasureError {
    /// The target error is negative or not finite, or `max_points` is under 8.
    InvalidOptions,
    /// The error asked for was not reached with `max_points`. This is the
    /// best measure found, whose error is above the target.
    ErrorNotReached(Measure),
    /// A handle or link of the body is not live.
    Topology(TopologyError),
    /// A curve or surface failed to evaluate.
    Geometry(GeometryError),
    /// The measure overflowed or is not a number.
    NonFinite,
}

impl fmt::Display for MeasureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOptions => write!(
                f,
                "target error must be finite and zero or more, and max_points at least 8"
            ),
            Self::ErrorNotReached(best) => {
                write!(f, "target error not reached; best error {}", best.error)
            }
            Self::Topology(e) => write!(f, "{e}"),
            Self::Geometry(e) => write!(f, "{e}"),
            Self::NonFinite => write!(f, "the measure is not a finite number"),
        }
    }
}

impl std::error::Error for MeasureError {}

impl From<TopologyError> for MeasureError {
    fn from(e: TopologyError) -> Self {
        Self::Topology(e)
    }
}

impl From<GeometryError> for MeasureError {
    fn from(e: GeometryError) -> Self {
        Self::Geometry(e)
    }
}

type Result<T> = std::result::Result<T, MeasureError>;

impl Body {
    /// The area of a face, in mm², from the integral of its surface's
    /// `|S_u × S_v|` over its loops. Positive for a face whose loops wind the
    /// way its [sense](Face::same_sense) says; a face whose loops wind the
    /// other way has a negative area.
    ///
    /// Fails with [`MeasureError::ErrorNotReached`], carrying the best result,
    /// if no count of points up to [`MeasureOptions::max_points`] reaches the
    /// target error.
    pub fn face_area(&self, face: Handle<Face>, options: &MeasureOptions) -> Result<Measure> {
        options.check()?;
        self.face_measure(face, options)
    }

    /// The area of a shell: the sum of its faces', each to an equal share of
    /// the target error. A sheet or an open shell has an area too.
    pub fn shell_area(
        &self,
        shell: Handle<crate::Shell>,
        options: &MeasureOptions,
    ) -> Result<Measure> {
        options.check()?;
        let faces = self.shells.get(shell)?.faces();
        self.sum_areas(faces.iter().copied(), faces.len(), options)
    }

    /// The area of a body: the sum of its faces', each to an equal share of
    /// the target error.
    pub fn area(&self, options: &MeasureOptions) -> Result<Measure> {
        options.check()?;
        let faces = self.faces.iter().map(|(face, _)| face);
        self.sum_areas(faces, self.faces.len(), options)
    }

    fn sum_areas(
        &self,
        faces: impl Iterator<Item = Handle<Face>>,
        count: usize,
        options: &MeasureOptions,
    ) -> Result<Measure> {
        let share = MeasureOptions {
            error: options.error / count.max(1) as f64,
            ..*options
        };
        let mut total = Measure::new(0.0, 0.0);
        for face in faces {
            total = total.plus(self.face_measure(face, &share)?);
        }
        Ok(total)
    }

    fn face_measure(&self, face: Handle<Face>, options: &MeasureOptions) -> Result<Measure> {
        let face = self.faces.get(face)?;
        let plans = [face.outer]
            .into_iter()
            .chain(face.inner.iter().copied())
            .map(|bound| self.plan(bound, face.surface()))
            .collect::<Result<Vec<_>>>()?;
        let sense = if face.same_sense { 1.0 } else { -1.0 };

        let mut previous: Option<f64> = None;
        let mut best = Measure::new(0.0, f64::INFINITY);
        let mut points = FIRST_POINTS;
        while points <= options.max_points {
            let rule = Rule::new(points);
            let (mut value, mut absolute) = (0.0, 0.0);
            for plan in &plans {
                let part = plan.integrate(face.surface(), &rule)?;
                value += part.value;
                absolute += part.absolute;
            }
            value *= sense;
            if let Some(coarse) = previous {
                let rounding = (2 * points + 32) as f64 * UNIT_ROUNDOFF * absolute;
                let error = (value - coarse).abs() + rounding;
                if !value.is_finite() || !error.is_finite() {
                    return Err(MeasureError::NonFinite);
                }
                best = Measure::new(value, error);
                if error <= options.error {
                    return Ok(best);
                }
            }
            previous = Some(value);
            points *= 2;
        }
        Err(MeasureError::ErrorNotReached(best))
    }

    /// The pieces of one loop to integrate along.
    fn plan<'a>(&'a self, bound: Handle<Loop>, surface: &dyn Surface) -> Result<LoopPlan<'a>> {
        let LoopBoundary::HalfEdges(first) = self.loops.get(bound)?.boundary else {
            return Ok(LoopPlan::default());
        };
        let v_breaks = surface.v_breaks();
        let mut pieces = Vec::new();
        let mut at = first;
        loop {
            let halfedge = self.halfedges.get(at)?;
            let pcurve = halfedge.pcurve().ok_or(TopologyError::FreeHalfEdge)?;
            let forward = self.edges.get(halfedge.edge)?.halfedge == at;
            pieces.push(Piece::new(pcurve, forward, &v_breaks)?);
            at = halfedge.next;
            if at == first {
                break;
            }
        }
        let start = pieces[0].start()?;
        Ok(LoopPlan {
            origin: start.u,
            pieces,
        })
    }
}

/// The value of an integral and the sum of the magnitudes of its terms, from
/// which rounding is bounded.
#[derive(Clone, Copy, Default)]
struct Sum {
    value: f64,
    absolute: f64,
}

#[derive(Default)]
struct LoopPlan<'a> {
    /// The `u` that each inner integral starts from.
    origin: f64,
    pieces: Vec<Piece<'a>>,
}

impl LoopPlan<'_> {
    fn integrate(&self, surface: &dyn Surface, rule: &Rule) -> Result<Sum> {
        let u_breaks = surface.u_breaks();
        let mut total = Sum::default();
        for piece in &self.pieces {
            for &(from, to) in &piece.ranges {
                let part = rule.integrate(from, to, |t| {
                    let at = piece.pcurve.evaluate(t)?;
                    let dv = piece.pcurve.derivatives(t, 1)?.get(1).map_or(0.0, |d| d.v);
                    let (u, v) = clamp(surface, at.u, at.v);
                    let inner = self.inner(surface, &u_breaks, rule, u, v)?;
                    Ok(Sum {
                        value: piece.sign * inner.value * dv,
                        absolute: inner.absolute * dv.abs(),
                    })
                })?;
                total.value += part.value;
                total.absolute += part.absolute;
            }
        }
        Ok(total)
    }

    /// The integral of the area element along `u` from the loop's origin to
    /// `u`, at this `v`, split at the surface's breaks in between.
    fn inner(
        &self,
        surface: &dyn Surface,
        u_breaks: &[f64],
        rule: &Rule,
        u: f64,
        v: f64,
    ) -> Result<Sum> {
        let (low, high) = (self.origin.min(u), self.origin.max(u));
        let direction = if u >= self.origin { 1.0 } else { -1.0 };
        let mut cuts = vec![low];
        cuts.extend(u_breaks.iter().copied().filter(|&b| b > low && b < high));
        cuts.push(high);
        let mut total = Sum::default();
        for pair in cuts.windows(2) {
            let part = rule.integrate(pair[0], pair[1], |s| {
                let (s, v) = clamp(surface, s, v);
                let derivatives = surface.derivatives(s, v, 1)?;
                let (du, dv) = (derivatives.get(1, 0), derivatives.get(0, 1));
                let element = match (du, dv) {
                    (Some(du), Some(dv)) => du.cross(dv).length(),
                    _ => 0.0,
                };
                Ok(Sum {
                    value: element,
                    absolute: element,
                })
            })?;
            total.value += part.value;
            total.absolute += part.absolute;
        }
        total.value *= direction;
        Ok(total)
    }
}

/// One side of a loop: a p-curve, split where it or the surface breaks.
struct Piece<'a> {
    pcurve: &'a (dyn Curve2 + Send + Sync),
    /// `-1` for a halfedge running against the p-curve's parameter.
    sign: f64,
    ranges: Vec<(f64, f64)>,
}

impl<'a> Piece<'a> {
    fn new(
        pcurve: &'a (dyn Curve2 + Send + Sync),
        forward: bool,
        v_breaks: &[f64],
    ) -> Result<Self> {
        let domain = pcurve.domain();
        let mut cuts = vec![domain.start()];
        cuts.extend(
            pcurve
                .breaks()
                .into_iter()
                .filter(|&t| t > domain.start() && t < domain.end()),
        );
        cuts.push(domain.end());
        let mut ranges = Vec::new();
        for pair in cuts.windows(2) {
            let mut at = vec![pair[0]];
            for &level in v_breaks {
                at.extend(crossings(pcurve, pair[0], pair[1], level)?);
            }
            at.push(pair[1]);
            at.sort_by(f64::total_cmp);
            ranges.extend(at.windows(2).filter(|w| w[1] > w[0]).map(|w| (w[0], w[1])));
        }
        Ok(Self {
            pcurve,
            sign: if forward { 1.0 } else { -1.0 },
            ranges,
        })
    }

    /// Where a halfedge on this piece starts in (u, v).
    fn start(&self) -> Result<geometry::Point2> {
        let domain = self.pcurve.domain();
        let at = if self.sign > 0.0 {
            domain.start()
        } else {
            domain.end()
        };
        Ok(self.pcurve.evaluate(at)?)
    }
}

/// The parameters in `[from, to]` where the p-curve's `v` crosses `level`,
/// found by bisection in each of 16 equal steps whose ends are on opposite
/// sides. A crossing pair inside one step, or a touch, is not found.
fn crossings(pcurve: &dyn Curve2, from: f64, to: f64, level: f64) -> Result<Vec<f64>> {
    const STEPS: usize = 16;
    let side = |t: f64| -> Result<f64> { Ok(pcurve.evaluate(t)?.v - level) };
    let mut found = Vec::new();
    let mut a = from;
    let mut fa = side(a)?;
    for step in 1..=STEPS {
        let b = from + (to - from) * step as f64 / STEPS as f64;
        let fb = side(b)?;
        if fa * fb < 0.0 {
            let (mut lo, mut hi) = (a, b);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if side(mid)? * fa > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            found.push(0.5 * (lo + hi));
        }
        a = b;
        fa = fb;
    }
    Ok(found)
}

/// The point clamped into the surface's domain: rounding can put the end of a
/// p-curve a few ulps outside it.
fn clamp(surface: &dyn Surface, u: f64, v: f64) -> (f64, f64) {
    let (ud, vd) = (surface.u_domain(), surface.v_domain());
    (u.clamp(ud.start(), ud.end()), v.clamp(vd.start(), vd.end()))
}

/// A Gauss-Legendre rule on `[-1, 1]`.
struct Rule {
    nodes: Vec<f64>,
    weights: Vec<f64>,
}

impl Rule {
    fn new(points: usize) -> Self {
        let n = points as f64;
        let mut nodes = Vec::with_capacity(points);
        let mut weights = Vec::with_capacity(points);
        for i in 0..points {
            let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n + 0.5)).cos();
            let mut derivative = 1.0;
            for _ in 0..100 {
                let (mut previous, mut current) = (1.0, x);
                for k in 2..=points {
                    let k = k as f64;
                    (previous, current) = (
                        current,
                        ((2.0 * k - 1.0) * x * current - (k - 1.0) * previous) / k,
                    );
                }
                derivative = n * (x * current - previous) / (x * x - 1.0);
                let step = current / derivative;
                x -= step;
                if step.abs() < 1e-16 {
                    break;
                }
            }
            nodes.push(x);
            weights.push(2.0 / ((1.0 - x * x) * derivative * derivative));
        }
        Self { nodes, weights }
    }

    fn integrate(&self, from: f64, to: f64, mut f: impl FnMut(f64) -> Result<Sum>) -> Result<Sum> {
        let (middle, half) = (0.5 * (from + to), 0.5 * (to - from));
        let mut total = Sum::default();
        for (x, w) in self.nodes.iter().zip(&self.weights) {
            let term = f(middle + half * x)?;
            total.value += w * half * term.value;
            total.absolute += w * half.abs() * term.absolute;
        }
        Ok(total)
    }
}

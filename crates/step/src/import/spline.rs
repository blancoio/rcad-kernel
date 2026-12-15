//! Spline curves as the curves of edges: `B_SPLINE_CURVE_WITH_KNOTS`, and with
//! weights the combined instance that adds `RATIONAL_B_SPLINE_CURVE`, as
//! `export_body` writes them. Read here into a clamped [`NurbsCurve`], and cut
//! to the part between the edge's vertices.

use super::file::{self, Inst};
use super::model::Tag;
use super::units::Scale;
use crate::{ImportError, Part21File, RawInstance};
use geometry::{Curve, ParameterRange, Point3};
use numeric::Tolerance;
use nurbs::{KnotVector, MAX_DEGREE, NurbsCurve, NurbsError};

/// The parts a combined instance of a spline curve may have. Another part, such
/// as `QUASI_UNIFORM_CURVE`, is a form the importer does not read.
const PARTS: [&str; 7] = [
    "BOUNDED_CURVE",
    "B_SPLINE_CURVE",
    "B_SPLINE_CURVE_WITH_KNOTS",
    "CURVE",
    "GEOMETRIC_REPRESENTATION_ITEM",
    "RATIONAL_B_SPLINE_CURVE",
    "REPRESENTATION_ITEM",
];

/// How many samples of the curve's distance to a point are taken in each knot
/// span, per degree plus one.
const SAMPLES_PER_ORDER: usize = 8;

/// A spline curve as the file gives it, made clamped.
pub(crate) struct Spline {
    /// The keyword of its instance; a combined instance's parts, separated by
    /// spaces.
    pub keyword: String,
    pub instance: u32,
    pub curve: NurbsCurve,
    /// Whether the file's knots were clamped already.
    pub clamped: bool,
}

/// Whether `raw` is a spline curve of any form, which the importer then reads or
/// refuses by name.
pub(crate) fn is_spline(raw: &RawInstance) -> bool {
    raw.parts
        .iter()
        .any(|p| p.keyword == "B_SPLINE_CURVE" || p.keyword == "B_SPLINE_CURVE_WITH_KNOTS")
}

pub(crate) fn read(
    file: &Part21File,
    raw: &RawInstance,
    unit: Scale,
) -> Result<Spline, ImportError> {
    let keyword = raw
        .parts
        .iter()
        .map(|p| p.keyword.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let instance = raw.id.get();
    let unsupported = || ImportError::Unsupported {
        keyword: keyword.clone(),
        instance,
    };
    let malformed = |detail: String| ImportError::Malformed {
        keyword: keyword.clone(),
        instance,
        detail,
    };
    let parts = file::parts(raw);
    if !parts.iter().all(|p| PARTS.contains(&p.keyword)) {
        return Err(unsupported());
    }
    let find = |name: &str| parts.iter().find(|p| p.keyword == name).copied();
    // The part that holds the degree and the points, the part that holds the
    // knots, and where their parameters start.
    let (base, with_knots, base_at, knots_at): (Inst<'_>, Inst<'_>, usize, usize) = if raw.complex {
        let base = find("B_SPLINE_CURVE").ok_or_else(unsupported)?.arity(5)?;
        let with_knots = find("B_SPLINE_CURVE_WITH_KNOTS")
            .ok_or_else(unsupported)?
            .arity(3)?;
        (base, with_knots, 0, 0)
    } else {
        let only = parts[0].one_of(&["B_SPLINE_CURVE_WITH_KNOTS"])?.arity(9)?;
        (only, only, 1, 6)
    };

    let degree = usize::try_from(base.integer(base_at)?)
        .map_err(|_| malformed("its degree is negative".to_string()))?;
    if degree > MAX_DEGREE {
        return Err(unsupported());
    }
    let mut points = Vec::new();
    for id in base.references(base_at + 1)? {
        points.push(file::point(file, id, unit)?);
    }
    let multiplicities = with_knots.integers(knots_at)?;
    let values = with_knots.reals(knots_at + 1)?;
    if multiplicities.len() != values.len() {
        return Err(malformed(format!(
            "has {} multiplicities for {} knots",
            multiplicities.len(),
            values.len()
        )));
    }
    let mut flat = Vec::new();
    for (&m, &knot) in multiplicities.iter().zip(&values) {
        match usize::try_from(m) {
            Ok(m) if (1..=degree + 1).contains(&m) => flat.extend(std::iter::repeat_n(knot, m)),
            _ => {
                return Err(malformed(format!(
                    "a knot multiplicity of {m} is not between 1 and the degree plus one"
                )));
            }
        }
    }
    let weights = match find("RATIONAL_B_SPLINE_CURVE") {
        Some(rational) => rational.arity(1)?.reals(0)?,
        None => vec![1.0; points.len()],
    };
    let clamped = KnotVector::new(degree, flat.clone()).is_ok();
    let curve = NurbsCurve::from_unclamped(degree, flat, points, weights)
        .map_err(|error| malformed(error.to_string()))?;
    Ok(Spline {
        keyword,
        instance,
        curve,
        clamped,
    })
}

/// Where a curve passes a point.
struct Found {
    /// The parameters at which the curve is within the tolerance of the point,
    /// ascending: the distance's local minima, and an end of the domain or a
    /// knot that is near enough, in place of a minimum next to it.
    coincident: Vec<f64>,
    /// The parameter of the nearest of the minima, for a point the curve does
    /// not pass.
    nearest: f64,
}

fn distance(curve: &NurbsCurve, p: Point3, t: f64) -> Result<f64, NurbsError> {
    let d = (curve.point_at(t)? - p).length();
    if d.is_finite() {
        Ok(d)
    } else {
        Err(NurbsError::Overflow)
    }
}

/// The derivative of half the squared distance from `p` at `t`.
fn slope(curve: &NurbsCurve, p: Point3, t: f64) -> Result<f64, NurbsError> {
    let derivatives = curve.derivatives(t, 1).map_err(|_| NurbsError::Overflow)?;
    let tangent = derivatives.get(1).ok_or(NurbsError::Overflow)?;
    Ok((derivatives.point() - p).dot(tangent))
}

/// The parameters at which `curve` passes `p`. Each knot span is sampled, each
/// local minimum of the distance among the samples is refined by bisecting the
/// slope of the squared distance, and a knot that is within the tolerance of
/// `p` and next to a minimum replaces it. Spans at which the curve passes `p`
/// twice, closer together than the samples, can be missed.
fn find(curve: &NurbsCurve, p: Point3, tolerance: Tolerance) -> Result<Found, NurbsError> {
    let mut distinct: Vec<f64> = curve.knots().as_slice().to_vec();
    distinct.dedup();
    let per_span = SAMPLES_PER_ORDER * (curve.degree() + 1);
    let mut times = Vec::new();
    for span in distinct.windows(2) {
        for i in 0..per_span {
            times.push(span[0] + (span[1] - span[0]) * (i as f64 / per_span as f64));
        }
    }
    times.extend(distinct.last().copied());
    let distances = times
        .iter()
        .map(|&t| distance(curve, p, t))
        .collect::<Result<Vec<_>, _>>()?;
    let mut coincident = Vec::new();
    let mut nearest = (times[0], f64::INFINITY);
    for i in 0..times.len() {
        let before = i.checked_sub(1).map(|j| distances[j]);
        let after = distances.get(i + 1).copied();
        let minimum =
            before.is_none_or(|b| distances[i] < b) && after.is_none_or(|a| distances[i] <= a);
        if !minimum {
            continue;
        }
        let low = times[i.saturating_sub(1)];
        let high = times[(i + 1).min(times.len() - 1)];
        let mut t = times[i];
        if slope(curve, p, low)? < 0.0 && slope(curve, p, high)? > 0.0 {
            let (mut lo, mut hi) = (low, high);
            for _ in 0..200 {
                let mid = lo + (hi - lo) / 2.0;
                if mid <= lo || mid >= hi {
                    break;
                }
                if slope(curve, p, mid)? < 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            t = lo + (hi - lo) / 2.0;
        }
        let mut best = distance(curve, p, t)?;
        let near_knot = distinct
            .iter()
            .copied()
            .filter(|k| (low..=high).contains(k))
            .filter_map(|k| {
                let on = curve.point_at(k).ok()?;
                p.coincides_with(on, tolerance).then_some(k)
            })
            .min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()));
        if let Some(k) = near_knot {
            t = k;
            best = distance(curve, p, t)?;
        }
        if best < nearest.1 {
            nearest = (t, best);
        }
        if p.coincides_with(curve.point_at(t)?, tolerance) && coincident.last() != Some(&t) {
            coincident.push(t);
        }
    }
    Ok(Found {
        coincident,
        nearest: nearest.0,
    })
}

/// The part of `spline`'s curve for an edge that runs from `start` to `end`
/// with `edge` as its tag: from the first parameter at which the curve is at
/// `start` to the last at which it is at `end`. The parameters are the curve's
/// own. A vertex off the curve takes the nearest parameter, and the gap is left
/// to the check of vertices.
///
/// A `closed` edge, one vertex that starts and ends it, takes the whole curve
/// if the vertex is at an end of its domain. Otherwise a clamped curve is
/// refused, and an unclamped one is restarted at the vertex over one period
/// of its parameter: the domain starts at the vertex's parameter and is as
/// long as before.
pub(crate) fn trim(
    spline: &Spline,
    start: Point3,
    end: Point3,
    closed: bool,
    edge: &Tag,
    tolerance: Tolerance,
) -> Result<NurbsCurve, ImportError> {
    let malformed = |detail: String| ImportError::Malformed {
        keyword: spline.keyword.clone(),
        instance: spline.instance,
        detail,
    };
    let fail = |error: NurbsError| malformed(error.to_string());
    let curve = &spline.curve;
    let (a, b) = (curve.domain().start(), curve.domain().end());
    let from = find(curve, start, tolerance).map_err(fail)?;
    if closed {
        let at_end = from.coincident.is_empty()
            || from.coincident.first() == Some(&a)
            || from.coincident.last() == Some(&b);
        if at_end {
            return Ok(curve.clone());
        }
        if spline.clamped {
            return Err(ImportError::Unsupported {
                keyword: spline.keyword.clone(),
                instance: spline.instance,
            });
        }
        let at = from.coincident[0];
        let restarted = curve
            .with_start(at, tolerance)
            .map_err(|_| ImportError::Unsupported {
                keyword: spline.keyword.clone(),
                instance: spline.instance,
            })?;
        return shifted(&restarted, at, at + (b - a)).map_err(fail);
    }
    let to = find(curve, end, tolerance).map_err(fail)?;
    let t0 = from.coincident.first().copied().unwrap_or(from.nearest);
    let t1 = to.coincident.last().copied().unwrap_or(to.nearest);
    if t0.partial_cmp(&t1) != Some(std::cmp::Ordering::Less) {
        return Err(ImportError::Malformed {
            keyword: edge.keyword.clone(),
            instance: edge.instance,
            detail: "its vertices run against its curve".to_string(),
        });
    }
    if (t0, t1) == (a, b) {
        return Ok(curve.clone());
    }
    let range = ParameterRange::new(t0, t1).map_err(|e| malformed(e.to_string()))?;
    curve.restrict(range).map_err(fail)
}

/// `curve` with its parameter moved to start at `start` and end at `end`, by
/// adding the same to every knot.
fn shifted(curve: &NurbsCurve, start: f64, end: f64) -> Result<NurbsCurve, NurbsError> {
    let degree = curve.degree();
    let old = curve.domain();
    let shift = start - old.start();
    let mut knots: Vec<f64> = curve.knots().as_slice().iter().map(|k| k + shift).collect();
    let last = knots.len() - 1;
    knots[..=degree].fill(start);
    knots[last - degree..].fill(end);
    NurbsCurve::new(
        KnotVector::new(degree, knots)?,
        curve.control_points().to_vec(),
        curve.weights().to_vec(),
    )
}

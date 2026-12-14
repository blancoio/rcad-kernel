//! Curves with one domain, one degree and one knot vector.
//!
//! The sections of a loft or a ruled surface must share these before a surface
//! can be fitted through them. [`make_compatible`] builds new curves and leaves
//! its input alone; [`CompatibleCurve::map`] says how the old parameter maps onto
//! the new one.
use crate::ConstructError;
use geometry::{ParameterRange, Point3};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve, NurbsError};

/// A curve through step 6: its (unmapped) points, its map, its elevation bound
/// and its knots mapped onto the common domain.
type Staged = (NurbsCurve, DomainMap, f64, Vec<f64>);

/// Knots of the compatible curves that are closer than this times the common
/// domain's length count as one: `2^-44`, about 5.68e-14. The comparison is `<`,
/// so knots exactly this far apart stay two. Kept in this crate: the `nurbs`
/// crate compares knots exactly.
pub const KNOT_MERGE_FRACTION: f64 = 5.684341886080802e-14;

/// The affine map from a curve's own domain onto the common one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DomainMap {
    /// The input curve's domain.
    pub from: ParameterRange,
    /// The common domain: the first curve's.
    pub to: ParameterRange,
}

impl DomainMap {
    /// With `from = [a, b]` and `to = [c, d]`: `u` if the two are equal; `c` at
    /// `a`; `d` at `b`; otherwise `c + (u - a) * ((d - c) / (b - a))`, evaluated
    /// left to right in `f64`. Ends map to ends exactly and the order of the
    /// parameters is kept. `u` is not checked to lie in `from`.
    pub fn apply(&self, u: f64) -> f64 {
        if self.from == self.to {
            return u;
        }
        let (a, b) = (self.from.start(), self.from.end());
        let (c, d) = (self.to.start(), self.to.end());
        if u == a {
            c
        } else if u == b {
            d
        } else {
            c + (u - a) * ((d - c) / (b - a))
        }
    }
}

/// One curve made compatible with the others.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CompatibleCurve {
    /// The new curve: the common domain, degree and knot vector, first and last
    /// weights exactly 1.
    pub curve: NurbsCurve,
    /// The input curve's point at `u` is this curve's point at `map.apply(u)`,
    /// within `bound` (plus rounding) when `knot_shift` is 0.0. Merging a knot
    /// changes the curve by a further amount that `bound` does not cover: it
    /// grows with `knot_shift`, and the closer the curve's own knots are to the
    /// one that moved.
    pub map: DomainMap,
    /// The sum of the `DegreeElevation::bound`s of the elevations this curve
    /// needed; 0.0 when it needed none.
    pub bound: f64,
    /// The largest distance, in the common parameter, that one of this curve's
    /// mapped knots was moved to merge it with a near one; 0.0 when none moved.
    pub knot_shift: f64,
}

/// Give the curves one domain (the first curve's), one degree (the highest), one
/// knot vector, and first and last weights of exactly 1. Returned in input
/// order. The compatible curves are new: no stored curve is changed, and no
/// p-curve is written (the caller follows [`CompatibleCurve::map`]).
///
/// Checks, in this order, and within a check the lowest index first:
/// 1. at least one curve: [`ConstructError::NoCurves`];
/// 2. each curve's first and last weights are equal bit for bit:
///    [`ConstructError::UnequalEndWeights`];
/// 3. all curves open or all closed (closed: first and last control points
///    strictly closer than `tolerance.linear()`):
///    [`ConstructError::MixedClosure`];
/// 4. dividing the weights by the first one stays finite and at least
///    `f64::MIN_POSITIVE`: `Nurbs(WeightsTooFarApart)`;
/// 5. degree elevation (errors pass through);
/// 6. the domain map;
/// 7. a mapped interior knot closer than `KNOT_MERGE_FRACTION * (d - c)` to an end of
///    the common domain `[c, d]`: [`ConstructError::KnotAtEnd`]; then knots
///    closer than that limit to the lowest knot of their group are merged into
///    it (a group is measured from its start, so grouping is not transitive);
///    a merged multiplicity above the degree is
///    `Nurbs(InteriorMultiplicityTooHigh)`;
/// 8. knots inserted until every curve has the largest multiplicity at each.
pub fn make_compatible(
    curves: &[NurbsCurve],
    tolerance: Tolerance,
) -> Result<Vec<CompatibleCurve>, ConstructError> {
    let Some(first) = curves.first() else {
        return Err(ConstructError::NoCurves);
    };
    check_end_weights(curves)?;
    check_closure(curves, tolerance)?;
    let common = first.domain();
    let degree = curves.iter().map(NurbsCurve::degree).max().unwrap_or(1);

    let scaled = curves
        .iter()
        .map(with_first_weight_one)
        .collect::<Result<Vec<_>, _>>()?;
    let mut raised = Vec::with_capacity(curves.len());
    for curve in scaled {
        raised.push(elevated(curve, degree)?);
    }

    let mut staged = Vec::with_capacity(curves.len());
    for (curve, bound) in raised {
        let map = DomainMap {
            from: curve.domain(),
            to: common,
        };
        let knots = mapped_knots(&curve, &map);
        staged.push((curve, map, bound, knots));
    }
    let limit = (common.end() - common.start()) * KNOT_MERGE_FRACTION;
    check_ends(&staged, common, limit)?;
    let values = group_values(&staged, degree, limit);

    let mut merged = Vec::with_capacity(staged.len());
    for (curve, map, bound, knots) in staged {
        let (knots, knot_shift) = merged_knots(knots, degree, &values);
        let curve = NurbsCurve::new(
            KnotVector::new(degree, knots)?,
            curve.control_points().to_vec(),
            curve.weights().to_vec(),
        )?;
        merged.push((curve, map, bound, knot_shift));
    }

    let targets = union_multiplicities(merged.iter().map(|(curve, ..)| curve));
    let mut out = Vec::with_capacity(merged.len());
    for (curve, map, bound, knot_shift) in merged {
        let curve = with_multiplicities(curve, &targets)?;
        out.push(CompatibleCurve {
            curve: with_end_weights_one(curve)?,
            map,
            bound,
            knot_shift,
        });
    }
    Ok(out)
}

/// Step 2: the first and last weights of each curve are equal bit for bit.
fn check_end_weights(curves: &[NurbsCurve]) -> Result<(), ConstructError> {
    for (index, curve) in curves.iter().enumerate() {
        let weights = curve.weights();
        if let (Some(&first), Some(&last)) = (weights.first(), weights.last())
            && first != last
        {
            return Err(ConstructError::UnequalEndWeights { index, first, last });
        }
    }
    Ok(())
}

/// Step 3: all curves are open or all are closed.
fn check_closure(curves: &[NurbsCurve], tolerance: Tolerance) -> Result<(), ConstructError> {
    let closed: Vec<bool> = curves
        .iter()
        .map(|curve| is_closed(curve.control_points(), tolerance))
        .collect();
    let open = closed.iter().position(|&c| !c);
    let shut = closed.iter().position(|&c| c);
    match (open, shut) {
        (Some(open), Some(closed)) => Err(ConstructError::MixedClosure { open, closed }),
        _ => Ok(()),
    }
}

fn is_closed(points: &[Point3], tolerance: Tolerance) -> bool {
    match (points.first(), points.last()) {
        (Some(first), Some(last)) => first.coincides_with(*last, tolerance),
        _ => false,
    }
}

/// Step 4: every weight divided by the first, which is then exactly 1. A curve
/// whose first weight is 1 is returned as it is.
fn with_first_weight_one(curve: &NurbsCurve) -> Result<NurbsCurve, ConstructError> {
    let weights = curve.weights();
    let Some(&first) = weights.first() else {
        return Ok(curve.clone());
    };
    if first == 1.0 {
        return Ok(curve.clone());
    }
    let scaled = scaled_weights(weights, first)?;
    Ok(NurbsCurve::new(
        curve.knots().clone(),
        curve.control_points().to_vec(),
        scaled,
    )?)
}

/// `weights` divided by `first`: each result finite and not under
/// `f64::MIN_POSITIVE`.
fn scaled_weights(weights: &[f64], first: f64) -> Result<Vec<f64>, ConstructError> {
    weights
        .iter()
        .map(|&w| {
            let x = w / first;
            if x.is_finite() && x >= f64::MIN_POSITIVE {
                Ok(x)
            } else {
                Err(ConstructError::Nurbs(NurbsError::WeightsTooFarApart))
            }
        })
        .collect()
}

/// Step 5: `curve` raised to `degree`, and the sum of the bounds.
fn elevated(curve: NurbsCurve, degree: usize) -> Result<(NurbsCurve, f64), ConstructError> {
    let mut curve = curve;
    let mut bound = 0.0;
    while curve.degree() < degree {
        let (next, step) = curve.elevate_degree()?;
        curve = next;
        bound += step.bound;
    }
    Ok((curve, bound))
}

/// Step 6: the curve's knots mapped onto the common domain. Points and
/// weights are unchanged by this step.
fn mapped_knots(curve: &NurbsCurve, map: &DomainMap) -> Vec<f64> {
    curve
        .knots()
        .as_slice()
        .iter()
        .map(|&k| map.apply(k))
        .collect()
}

/// The knots strictly inside the domain, with repeats.
fn interior_of(knots: &[f64], degree: usize) -> &[f64] {
    &knots[degree + 1..knots.len() - degree - 1]
}

/// Step 7a: no interior knot is closer than `limit` to an end of the common
/// domain (`<`), or on or past it. The lowest curve is named, then its lowest knot.
fn check_ends(staged: &[Staged], common: ParameterRange, limit: f64) -> Result<(), ConstructError> {
    let (c, d) = (common.start(), common.end());
    for (index, (curve, _, _, knots)) in staged.iter().enumerate() {
        for &k in interior_of(knots, curve.degree()) {
            if k - c < limit || d - k < limit || k <= c || k >= d {
                return Err(ConstructError::KnotAtEnd { index, knot: k });
            }
        }
    }
    Ok(())
}

/// Step 7b: each distinct interior knot of any curve, lowest first, with the
/// value of its group. A group starts at the lowest knot not yet grouped and
/// takes every knot closer than `limit` to it (`<`): measured from the start of
/// the group, not from the neighbour. Its value is that lowest knot.
fn group_values(staged: &[Staged], degree: usize, limit: f64) -> Vec<(f64, f64)> {
    let mut all: Vec<f64> = staged
        .iter()
        .flat_map(|(_, _, _, knots)| interior_of(knots, degree).iter().copied())
        .collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    let mut values: Vec<(f64, f64)> = Vec::with_capacity(all.len());
    let mut start = f64::NAN;
    for k in all {
        if values.is_empty() || k - start >= limit {
            start = k;
        }
        values.push((k, start));
    }
    values
}

/// Step 7c: the knots with each interior one replaced by its group's value, and
/// the largest distance one of them moved.
fn merged_knots(mut knots: Vec<f64>, degree: usize, values: &[(f64, f64)]) -> (Vec<f64>, f64) {
    let end = knots.len() - degree - 1;
    let mut shift = 0.0_f64;
    for k in &mut knots[degree + 1..end] {
        if let Ok(i) = values.binary_search_by(|(x, _)| x.total_cmp(k)) {
            let value = values[i].1;
            shift = shift.max(*k - value);
            *k = value;
        }
    }
    (knots, shift)
}

/// The knots strictly inside the domain, with repeats.
fn interior(curve: &NurbsCurve) -> &[f64] {
    let degree = curve.degree();
    let knots = curve.knots().as_slice();
    &knots[degree + 1..knots.len() - degree - 1]
}

/// Step 8, first half: each distinct interior knot of any curve, lowest first,
/// with the largest multiplicity any curve has there.
fn union_multiplicities<'a>(curves: impl Iterator<Item = &'a NurbsCurve>) -> Vec<(f64, usize)> {
    let mut targets: Vec<(f64, usize)> = Vec::new();
    for curve in curves {
        for &k in interior(curve) {
            let m = curve.knots().multiplicity(k);
            match targets.binary_search_by(|(t, _)| t.total_cmp(&k)) {
                Ok(i) => targets[i].1 = targets[i].1.max(m),
                Err(i) => targets.insert(i, (k, m)),
            }
        }
    }
    targets
}

/// Step 8, second half: `curve` with each knot inserted up to its target.
fn with_multiplicities(
    curve: NurbsCurve,
    targets: &[(f64, usize)],
) -> Result<NurbsCurve, ConstructError> {
    let mut curve = curve;
    for &(knot, target) in targets {
        let have = curve.knots().multiplicity(knot);
        if have < target {
            curve = curve.insert_knot(knot, target - have)?;
        }
    }
    Ok(curve)
}

/// Step 9: knot insertion and degree elevation scale every weight by 2^52 when
/// a new weight would be subnormal; divide again so the first and last are
/// exactly 1. After step 4 no weight is below `f64::MIN_POSITIVE`, and both
/// operations put each new weight between two old ones, so this does nothing
/// today. It is kept so that the guarantee does not rest on how `nurbs` blends
/// weights.
fn with_end_weights_one(curve: NurbsCurve) -> Result<NurbsCurve, ConstructError> {
    with_first_weight_one(&curve)
}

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
    /// within `bound` (plus rounding).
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
/// 7. knots that are equal after the map count as one;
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
        let curve = remapped(&curve, &map)?;
        staged.push((curve, map, bound));
    }

    let targets = union_multiplicities(staged.iter().map(|(curve, ..)| curve));
    let mut out = Vec::with_capacity(staged.len());
    for (curve, map, bound) in staged {
        let curve = with_multiplicities(curve, &targets)?;
        out.push(CompatibleCurve {
            curve: with_end_weights_one(curve)?,
            map,
            bound,
            knot_shift: 0.0,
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

/// Step 6: the same control points and weights over the knots mapped onto the
/// common domain. A curve already on it comes back unchanged.
fn remapped(curve: &NurbsCurve, map: &DomainMap) -> Result<NurbsCurve, ConstructError> {
    if map.from == map.to {
        return Ok(curve.clone());
    }
    let knots = curve
        .knots()
        .as_slice()
        .iter()
        .map(|&k| map.apply(k))
        .collect();
    Ok(NurbsCurve::new(
        KnotVector::new(curve.degree(), knots)?,
        curve.control_points().to_vec(),
        curve.weights().to_vec(),
    )?)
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

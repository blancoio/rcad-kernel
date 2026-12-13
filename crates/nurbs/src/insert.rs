//! Knot insertion on the shared core, by Boehm's rule (The NURBS Book,
//! ch. 5), with points and weights blended as de Boor's step does.

use crate::shared::{Coords, Core};
use crate::wide::{Real, Wide};
use crate::{KnotVector, NurbsError};

/// 2^52, which makes every subnormal number normal, exactly.
const SUBNORMAL_TO_NORMAL: f64 = 4_503_599_627_370_496.0;

/// A control polygon: points, and as many weights.
pub(crate) type Polygon<P> = (Vec<P>, Vec<f64>);

impl<P: Coords<N>, const N: usize> Core<P, N> {
    /// The same curve with `u` added `times` times to its knots.
    pub(crate) fn insert_knot(&self, u: f64, times: usize) -> Result<Self, NurbsError> {
        let line = (self.points().to_vec(), self.weights().to_vec());
        let (knots, mut lines) = insert_knot(self.knots(), &[line], u, times)?;
        let (points, weights) = lines.remove(0);
        Self::new(knots, points, weights)
    }

    /// Fails unless `u` is strictly inside the domain.
    pub(crate) fn check_inside(&self, u: f64) -> Result<(), NurbsError> {
        check_inside(self.knots(), u)
    }
}

/// Fails unless `u` is strictly inside the domain of `knots`.
pub(crate) fn check_inside(knots: &KnotVector, u: f64) -> Result<(), NurbsError> {
    let domain = knots.domain();
    if domain.start() < u && u < domain.end() {
        Ok(())
    } else {
        Err(NurbsError::KnotNotInside { knot: u, domain })
    }
}

/// `knots` with `u` added `times` times, and each of `lines`, which are
/// control polygons on `knots`, refined to match. All have their weights
/// scaled by 2^52, or none has.
///
/// Fails, in this order, if `u` is not strictly inside the domain, if it
/// would be a knot more than `degree` times, or with `WeightsTooFarApart`.
pub(crate) fn insert_knot<P: Coords<N>, const N: usize>(
    knots: &KnotVector,
    lines: &[Polygon<P>],
    u: f64,
    times: usize,
) -> Result<(KnotVector, Vec<Polygon<P>>), NurbsError> {
    check_inside(knots, u)?;
    let p = knots.degree();
    let multiplicity = knots.multiplicity(u).saturating_add(times);
    if multiplicity > p {
        return Err(NurbsError::InteriorMultiplicityTooHigh {
            knot: u,
            multiplicity,
            max: p,
        });
    }
    let mut new_knots = knots.as_slice().to_vec();
    let after = new_knots.partition_point(|&k| k <= u);
    new_knots.splice(after..after, std::iter::repeat_n(u, times));
    let new_knots = KnotVector::new(p, new_knots)?;

    let refine = |scale: f64| -> Result<Vec<Polygon<P>>, NurbsError> {
        lines
            .iter()
            .map(|(points, weights)| {
                let mut parts = Parts {
                    degree: p,
                    knots: knots.as_slice().to_vec(),
                    points: points.clone(),
                    weights: weights.iter().map(|w| w * scale).collect(),
                };
                parts.insert(u, times)?;
                Ok((parts.points, parts.weights))
            })
            .collect()
    };
    let refined = match refine(1.0) {
        Err(NurbsError::WeightsTooFarApart) => {
            // A common factor on the weights leaves the shape alone, and a
            // power of two leaves their digits alone. It must be the same for
            // every line, since the lines are blended with each other's
            // weights.
            let fits = lines
                .iter()
                .all(|(_, ws)| ws.iter().all(|w| (w * SUBNORMAL_TO_NORMAL).is_finite()));
            if !fits {
                return Err(NurbsError::WeightsTooFarApart);
            }
            refine(SUBNORMAL_TO_NORMAL)?
        }
        done => done?,
    };
    Ok((new_knots, refined))
}

/// A curve's knots, points and weights, taken apart to be changed. The knots
/// need not be clamped. There are always `points.len() + degree + 1` of them,
/// non-decreasing, and the curve they define is the one over
/// `[knots[degree], knots[points.len()]]`, which is not empty.
#[derive(Clone)]
pub(crate) struct Parts<P> {
    pub(crate) degree: usize,
    pub(crate) knots: Vec<f64>,
    pub(crate) points: Vec<P>,
    pub(crate) weights: Vec<f64>,
}

impl<P> Parts<P> {
    pub(crate) fn of<const N: usize>(core: &Core<P, N>) -> Self
    where
        P: Coords<N>,
    {
        Self {
            degree: core.knots().degree(),
            knots: core.knots().as_slice().to_vec(),
            points: core.points().to_vec(),
            weights: core.weights().to_vec(),
        }
    }

    /// The curve, once the knots are clamped.
    pub(crate) fn build<const N: usize>(self) -> Result<Core<P, N>, NurbsError>
    where
        P: Coords<N>,
    {
        let knots = KnotVector::new(self.degree, self.knots)?;
        Core::new(knots, self.points, self.weights)
    }

    /// `change` applied to these parts. If that fails because a new weight
    /// would be subnormal, it is applied to the same curve with all weights
    /// scaled up, if there is room for that.
    pub(crate) fn with_normal_weights(
        mut self,
        change: impl Fn(&mut Self) -> Result<(), NurbsError>,
    ) -> Result<Self, NurbsError>
    where
        P: Clone,
    {
        let mut changed = self.clone();
        match change(&mut changed) {
            Err(NurbsError::WeightsTooFarApart) => {
                // A common factor on the weights leaves the curve alone, and
                // a power of two leaves their digits alone.
                for w in &mut self.weights {
                    *w *= SUBNORMAL_TO_NORMAL;
                }
                if !self.weights.iter().all(|w| w.is_finite()) {
                    return Err(NurbsError::WeightsTooFarApart);
                }
                change(&mut self)?;
                Ok(self)
            }
            done => done.map(|()| changed),
        }
    }

    /// Adds `u` to the knots `times` times. `u` must be in the domain, ends
    /// included, and end up there at most `degree` times.
    ///
    /// Each insertion replaces the control points between those that keep
    /// their full influence. A new one lies between two old neighbours, so
    /// both its coordinates and its weight are kept between theirs, which
    /// also means that nothing overflows.
    ///
    /// Fails with `WeightsTooFarApart` if a new weight is subnormal, where
    /// rounding it would change the curve. The parts are then half changed.
    pub(crate) fn insert<const N: usize>(&mut self, u: f64, times: usize) -> Result<(), NurbsError>
    where
        P: Coords<N>,
    {
        let p = self.degree;
        let Self {
            knots: t,
            points,
            weights,
            ..
        } = self;
        for _ in 0..times {
            // `t[span] <= u < t[span + 1]`, and `u` is already there
            // `span + 1 - below` times, less than `p`. `span >= p`, since
            // `t[p] <= u`, and `below <= points.len()`, since
            // `u <= t[points.len()]`.
            let span = t.partition_point(|&k| k <= u) - 1;
            let below = t.partition_point(|&k| k < u);
            // New point `i` blends old points `i - 1` and `i`, for `i` in
            // `first..=last`. Those before and after are old ones.
            let (first, last) = (span + 1 - p, below - 1);
            let mut new_points = Vec::with_capacity(last - first + 1);
            let mut new_weights = Vec::with_capacity(last - first + 1);
            for i in first..=last {
                // `t[i] < u < t[i + p]`: `i < below`, and `i + p > span`.
                // Each share is divided as a `Wide`, since a quotient of tiny
                // parameters can be too small for an `f64`.
                let width = Wide::of(t[i + p] - t[i]);
                let (w0, w1) = (weights[i - 1], weights[i]);
                let low = Wide::of(w0).mul(Wide::of(t[i + p] - u).div(width));
                let high = Wide::of(w1).mul(Wide::of(u - t[i]).div(width));
                let sum = low.add(high);
                let w = between(sum.to_f64(), w0, w1);
                if w0 != w1 && w < f64::MIN_POSITIVE {
                    return Err(NurbsError::WeightsTooFarApart);
                }
                let beta = high.over(sum);
                let (a, b) = (points[i - 1].to_array(), points[i].to_array());
                let blend = |c: usize| between((1.0 - beta) * a[c] + beta * b[c], a[c], b[c]);
                new_points.push(P::from_array(std::array::from_fn(blend)));
                new_weights.push(w);
            }
            // `last - first + 1` new points take the place of one fewer.
            points.splice(first..last, new_points);
            weights.splice(first..last, new_weights);
            t.insert(span + 1, u);
        }
        Ok(())
    }
}

/// `x`, or the nearer of `a` and `b` if rounding took it out from between.
pub(crate) fn between(x: f64, a: f64, b: f64) -> f64 {
    x.max(a.min(b)).min(a.max(b))
}

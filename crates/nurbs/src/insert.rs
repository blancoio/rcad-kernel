//! Knot insertion on the shared core, by Boehm's rule (The NURBS Book,
//! ch. 5), with points and weights blended as de Boor's step does.

use crate::shared::{Coords, Core};
use crate::wide::{Real, Wide};
use crate::{KnotVector, NurbsError};

/// 2^52, which makes every subnormal number normal, exactly.
const SUBNORMAL_TO_NORMAL: f64 = 4_503_599_627_370_496.0;

impl<P: Coords<N>, const N: usize> Core<P, N> {
    /// The same curve with `u` added `times` times to its knots.
    ///
    /// Each insertion replaces the control points between those that keep
    /// their full influence. A new one lies between two old neighbours, so
    /// both its coordinates and its weight are kept between theirs, which
    /// also means that nothing overflows.
    pub(crate) fn insert_knot(&self, u: f64, times: usize) -> Result<Self, NurbsError> {
        let domain = self.knots().domain();
        if !(domain.start() < u && u < domain.end()) {
            return Err(NurbsError::KnotNotInside { knot: u, domain });
        }
        let p = self.knots().degree();
        let multiplicity = self.knots().multiplicity(u).saturating_add(times);
        if multiplicity > p {
            return Err(NurbsError::InteriorMultiplicityTooHigh {
                knot: u,
                multiplicity,
                max: p,
            });
        }
        match self.insert_with(self.weights().to_vec(), u, times) {
            Err(NurbsError::WeightsTooFarApart) => {
                // A common factor on the weights leaves the curve alone, and
                // a power of two leaves their digits alone.
                let scaled = self.weights().iter().map(|w| w * SUBNORMAL_TO_NORMAL);
                let scaled: Vec<f64> = scaled.collect();
                if scaled.iter().all(|w| w.is_finite()) {
                    self.insert_with(scaled, u, times)
                } else {
                    Err(NurbsError::WeightsTooFarApart)
                }
            }
            done => done,
        }
    }

    /// [`insert_knot`](Self::insert_knot) with `weights` in place of the
    /// curve's own. `u` is inside the domain and there is room for it. Fails
    /// with `WeightsTooFarApart` if a new weight is subnormal, where rounding
    /// it would change the curve.
    fn insert_with(&self, mut weights: Vec<f64>, u: f64, times: usize) -> Result<Self, NurbsError> {
        let p = self.knots().degree();
        let mut t = self.knots().as_slice().to_vec();
        let mut points = self.points().to_vec();
        for _ in 0..times {
            // `t[span] <= u < t[span + 1]`, and `u` is already there
            // `span + 1 - below` times, less than `p`.
            let span = t.partition_point(|&k| k <= u) - 1;
            let below = t.partition_point(|&k| k < u);
            // New point `i` blends old points `i - 1` and `i`, for `i` in
            // `first..=last`. Those before and after are old ones.
            let (first, last) = (span + 1 - p, below - 1);
            let mut new_points = Vec::with_capacity(last - first + 1);
            let mut new_weights = Vec::with_capacity(last - first + 1);
            for i in first..=last {
                // `t[i] < u < t[i + p]`: `i < below`, and `i + p > span`.
                let width = t[i + p] - t[i];
                let (w0, w1) = (weights[i - 1], weights[i]);
                let low = Wide::of(w0).mul(Wide::of((t[i + p] - u) / width));
                let high = Wide::of(w1).mul(Wide::of((u - t[i]) / width));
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
        Self::new(KnotVector::new(p, t)?, points, weights)
    }
}

/// `x`, or the nearer of `a` and `b` if rounding took it out from between.
fn between(x: f64, a: f64, b: f64) -> f64 {
    x.max(a.min(b)).min(a.max(b))
}

//! Degree elevation by Bezier pieces: split, raise each piece, take the added
//! copies of the knots out again (The NURBS Book, ch. 5.5 and 5.4).
use crate::insert::{Parts, between};
use crate::remove::remove;
use crate::shared::{Coords, Core};
use crate::wide::{Real, Wide};
use crate::{MAX_DEGREE, NurbsCurve, NurbsCurve2, NurbsError};
use geometry::ParameterRange;
use std::cell::Cell;

/// What a degree elevation did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DegreeElevation {
    /// No point of the new curve is further than this from the old curve's at
    /// the same parameter. For a p-curve it is a distance in the surface's
    /// parameter space. It is above 0 and finite. It is the sum of the bounds
    /// of the knot removals the route needs and an allowance for the rounding
    /// of the rest. It grows with the degree and the number of interior
    /// knots: a few ulps of the curve's size up to degree 5, about 1e-4 of it
    /// at degree 8 with 10 knots, and large at degree 12 with several knots.
    pub bound: f64,
}

impl NurbsCurve {
    /// The same curve with the degree one higher.
    ///
    /// The domain, the interior knot values, and the first and last control
    /// points and weights are kept bit for bit. Each end knot is there
    /// `degree + 2` times and each distinct interior knot once more than
    /// before, so the continuity is kept. There are `k + 1` more control
    /// points for `k` distinct interior knots. A curve with all weights 1
    /// comes back with all weights exactly 1. If a new weight would be
    /// subnormal, all weights are first scaled by 2^52, as
    /// [`insert_knot`](Self::insert_knot) does.
    ///
    /// The route splits the curve into Bezier pieces, raises each, and takes
    /// the added knots out, so rounding can be large at a high degree: read
    /// [`DegreeElevation::bound`].
    ///
    /// Fails, in this order, with [`NurbsError::InvalidDegree`] (for
    /// `degree + 1`) if that is above [`MAX_DEGREE`], with
    /// [`NurbsError::WeightsTooFarApart`], or with
    /// [`NurbsError::ElevationFailed`] if a copy of a knot would not come out.
    pub fn elevate_degree(&self) -> Result<(Self, DegreeElevation), NurbsError> {
        let (core, info) = self.core.elevate_degree()?;
        Ok((Self { core }, info))
    }
}

impl NurbsCurve2 {
    /// [`NurbsCurve::elevate_degree`] for a curve in a surface's parameter
    /// space: the same rules, with distances in that space.
    pub fn elevate_degree(&self) -> Result<(Self, DegreeElevation), NurbsError> {
        let (core, info) = self.core.elevate_degree()?;
        Ok((Self { core }, info))
    }
}

impl<P: Coords<N>, const N: usize> Core<P, N> {
    /// [`NurbsCurve::elevate_degree`] on the shared core.
    pub(crate) fn elevate_degree(&self) -> Result<(Self, DegreeElevation), NurbsError> {
        let p = self.knots().degree();
        if p + 1 > MAX_DEGREE {
            return Err(NurbsError::InvalidDegree { degree: p + 1 });
        }
        let size = self
            .points()
            .iter()
            .flat_map(|x| x.to_array())
            .fold(0.0, |a: f64, c| a.max(c.abs()));
        let domain = self.knots().domain();
        let bound = Cell::new(0.0);
        let parts = Parts::of(self).with_normal_weights(|parts| {
            bound.set(route(parts, domain)?);
            Ok(())
        })?;
        let allowance = 32.0 * (p + 1) as f64 * (f64::EPSILON * size).max(5e-324);
        Ok((
            parts.build()?,
            DegreeElevation {
                bound: bound.get() + allowance,
            },
        ))
    }
}

/// The distinct interior knots with their multiplicities, ascending.
fn interior<P>(parts: &Parts<P>) -> Vec<(f64, usize)> {
    let p = parts.degree;
    let mut out: Vec<(f64, usize)> = Vec::new();
    for &u in &parts.knots[p + 1..parts.knots.len() - p - 1] {
        match out.last_mut() {
            Some((k, m)) if *k == u => *m += 1,
            _ => out.push((u, 1)),
        }
    }
    out
}

/// `(a x + b y) / (a + b)` on weighted points, blended as an insertion does.
fn blend<P: Coords<N>, const N: usize>(
    (a, b): (f64, f64),
    x: (P, f64),
    y: (P, f64),
) -> Result<(P, f64), NurbsError> {
    let total = Wide::of(a + b);
    let low = Wide::of(x.1).mul(Wide::of(a)).div(total);
    let high = Wide::of(y.1).mul(Wide::of(b)).div(total);
    let sum = low.add(high);
    let w = between(sum.to_f64(), x.1, y.1);
    if x.1 != y.1 && w < f64::MIN_POSITIVE {
        return Err(NurbsError::WeightsTooFarApart);
    }
    let beta = high.over(sum);
    let (c, d) = (x.0.to_array(), y.0.to_array());
    let point = std::array::from_fn(|i| between((1.0 - beta) * c[i] + beta * d[i], c[i], d[i]));
    Ok((P::from_array(point), w))
}

/// Raises `parts` by one degree, returning the sum of the removals' bounds.
/// The parts are half changed on failure.
fn route<P: Coords<N>, const N: usize>(
    parts: &mut Parts<P>,
    domain: ParameterRange,
) -> Result<f64, NurbsError> {
    let p = parts.degree;
    let q = p + 1;
    let inside = interior(parts);
    let (start, end) = (parts.knots[0], parts.knots[parts.knots.len() - 1]);

    // Bezier pieces: every interior knot `p` times.
    for &(u, m) in &inside {
        parts.insert(u, p - m)?;
    }
    // Raise each piece; the ends of a piece are copied.
    let mut points = vec![parts.points[0]];
    let mut weights = vec![parts.weights[0]];
    for s in 0..=inside.len() {
        let at = |j: usize| (parts.points[s * p + j], parts.weights[s * p + j]);
        for j in 1..q {
            let (x, w) = blend((j as f64, (q - j) as f64), at(j - 1), at(j))?;
            points.push(x);
            weights.push(w);
        }
        points.push(at(p).0);
        weights.push(at(p).1);
    }
    let mut knots = vec![start; q + 1];
    for &(u, _) in &inside {
        knots.extend(vec![u; q]);
    }
    knots.extend(vec![end; q + 1]);
    let mut current = Parts {
        degree: q,
        knots,
        points,
        weights,
    };

    // Take the added copies out again: `p - m` of each knot.
    let mut total = 0.0;
    for &(u, m) in &inside {
        let needed = p - m;
        if needed == 0 {
            continue;
        }
        match remove(&current, domain, u, needed, f64::INFINITY)? {
            Some((next, info)) if info.removed == needed => {
                current = next;
                total += info.bound;
            }
            other => {
                return Err(NurbsError::ElevationFailed {
                    knot: u,
                    removed: other.map_or(0, |(_, info)| info.removed),
                    needed,
                });
            }
        }
    }
    *parts = current;
    Ok(total)
}

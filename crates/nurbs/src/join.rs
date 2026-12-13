//! Joining two curves end to start.

use crate::insert::Parts;
use crate::reverse::Pieces;
use crate::shared::{Coords, Core};
use crate::wide::{Real, Wide};
use crate::{KnotVector, NurbsCurve, NurbsCurve2, NurbsError};
use geometry::{Point2, Point3};
use numeric::Tolerance;

/// A point type whose curves can meet end to start.
pub(crate) trait Joint<const N: usize>: Coords<N> {
    /// What decides whether two points are the same: a tolerance in model
    /// space, nothing in a parameter space.
    type Tol: Copy;

    /// Whether the points are close enough to be one.
    fn meet(self, other: Self, tolerance: Self::Tol) -> bool;

    /// How far apart they are, for an error. Nothing is decided by it.
    fn distance(self, other: Self) -> f64;
}

impl Joint<3> for Point3 {
    type Tol = Tolerance;

    fn meet(self, other: Self, tolerance: Tolerance) -> bool {
        self.coincides_with(other, tolerance)
    }

    fn distance(self, other: Self) -> f64 {
        (self - other).length()
    }
}

impl Joint<2> for Point2 {
    type Tol = ();

    fn meet(self, other: Self, (): ()) -> bool {
        self == other
    }

    fn distance(self, other: Self) -> f64 {
        (self.u - other.u).hypot(self.v - other.v)
    }
}

/// `u` moved so that `from` is at `to`.
pub(crate) fn moved(u: f64, from: f64, to: f64) -> f64 {
    if from == to { u } else { to + (u - from) }
}

/// `image` of every knot. Fails if two neighbouring distinct knots, the lowest
/// pair first, no longer have increasing images.
pub(crate) fn move_knots(
    knots: &[f64],
    image: impl Fn(f64) -> f64,
) -> Result<Vec<f64>, NurbsError> {
    let images: Vec<f64> = knots.iter().map(|&u| image(u)).collect();
    for (k, i) in knots.windows(2).zip(images.windows(2)) {
        if k[0] < k[1] && i[1] <= i[0] {
            return Err(NurbsError::KnotsCollide {
                first: k[0],
                second: k[1],
            });
        }
    }
    Ok(images)
}

/// `first` with its knots as `knots`, followed by `next`, whose knots are
/// now `images`. Its first point is dropped, and its weights are scaled to
/// meet `first`'s last.
pub(crate) fn assemble<P: Joint<N>, const N: usize>(
    mut knots: Vec<f64>,
    first: &Core<P, N>,
    next: &Core<P, N>,
    images: &[f64],
) -> Result<Pieces<P>, NurbsError> {
    let p = first.knots().degree();
    // The knot at the join is left there `p` times.
    knots.pop();
    knots.extend_from_slice(&images[p + 1..]);
    let knots = KnotVector::new(p, knots)?;
    let parts = Parts::of(first).with_normal_weights(|parts| {
        // A curve has weights, so there is a last one.
        let last = parts.weights[parts.weights.len() - 1];
        parts.weights.extend(scaled(last, next.weights())?);
        parts.points.extend_from_slice(&next.points()[1..]);
        Ok(())
    })?;
    Ok((knots, parts.points, parts.weights))
}

/// `weights` without the first, times the factor that makes the first `last`.
/// Fails if a result is not finite or is subnormal, unless the factor is 1.
fn scaled(last: f64, weights: &[f64]) -> Result<Vec<f64>, NurbsError> {
    if last == weights[0] {
        return Ok(weights[1..].to_vec());
    }
    // The factor alone can be out of the range of an `f64`.
    let factor = Wide::of(last).div(Wide::of(weights[0]));
    weights[1..]
        .iter()
        .map(|&w| {
            let x = factor.mul(Wide::of(w)).to_f64();
            if x.is_finite() && x >= f64::MIN_POSITIVE {
                Ok(x)
            } else {
                Err(NurbsError::WeightsTooFarApart)
            }
        })
        .collect()
}

/// `first` followed by `next`.
fn join<P: Joint<N>, const N: usize>(
    first: &Core<P, N>,
    next: &Core<P, N>,
    tolerance: P::Tol,
) -> Result<Pieces<P>, NurbsError> {
    let (p, q) = (first.knots().degree(), next.knots().degree());
    if p != q {
        return Err(NurbsError::DegreeMismatch {
            first: p,
            second: q,
        });
    }
    // A curve has control points, so there are a first and a last.
    let end = first.points()[first.points().len() - 1];
    let begin = next.points()[0];
    if !end.meet(begin, tolerance) {
        return Err(NurbsError::JoinGap {
            distance: end.distance(begin),
        });
    }
    let (b, c) = (first.knots().domain().end(), next.knots().domain().start());
    let images = move_knots(next.knots().as_slice(), |u| moved(u, c, b))?;
    assemble(first.knots().as_slice().to_vec(), first, next, &images)
}

impl NurbsCurve {
    /// One curve made of `self` followed by `next`, which must meet.
    ///
    /// The first curve keeps its parameter. The second is moved, not scaled,
    /// so that its start is at the first's end `b`: a parameter `u` of `next`,
    /// whose domain starts at `c`, is `b + (u - c)` in the result, rounded. If
    /// `b == c` its knots are copied, so the two pieces of a
    /// [`split`](Self::split) join without moving a knot. The knot at the join
    /// is there `degree` times, also where the pieces meet smoothly.
    ///
    /// The result has `self`'s control points, then `next`'s without the
    /// first. The point at the join is `self`'s last, bit for bit; the gap to
    /// `next`'s first, under the tolerance, is dropped. `next`'s weights are
    /// all multiplied by the one factor that makes its first equal `self`'s
    /// last, which leaves its shape alone. If a scaled weight would be
    /// subnormal, the weights of both curves are first scaled by 2^52.
    /// Everything else is kept exactly.
    ///
    /// Fails, in this order:
    /// 1. [`NurbsError::DegreeMismatch`];
    /// 2. [`NurbsError::JoinGap`], unless the two points are strictly closer
    ///    than `tolerance.linear()`, as [`Point3::coincides_with`] decides;
    /// 3. [`NurbsError::KnotsCollide`], if two of `next`'s knots, its ends
    ///    included, are so close that the move loses their order;
    /// 4. [`NurbsError::KnotOutOfRange`], for a new knot beyond
    ///    [`MAX_KNOT`](crate::MAX_KNOT);
    /// 5. [`NurbsError::WeightsTooFarApart`], if a scaled weight would be too
    ///    large, or subnormal even so.
    ///
    /// [`Point3::coincides_with`]: geometry::Point3::coincides_with
    pub fn join(&self, next: &Self, tolerance: Tolerance) -> Result<Self, NurbsError> {
        let (knots, points, weights) = join(&core3(self)?, &core3(next)?, tolerance)?;
        Self::new(knots, points, weights)
    }
}

impl NurbsCurve2 {
    /// The p-curve of `self` followed by `next`, as [`NurbsCurve::join`] joins
    /// curves in model space. A parameter space has no tolerance, so the first's
    /// last point and the second's first must be equal: any gap is a
    /// [`NurbsError::JoinGap`], with its length in parameter units.
    pub fn join(&self, next: &Self) -> Result<Self, NurbsError> {
        let (knots, points, weights) = join(&core2(self)?, &core2(next)?, ())?;
        Self::new(knots, points, weights)
    }
}

pub(crate) fn core3(curve: &NurbsCurve) -> Result<Core<Point3, 3>, NurbsError> {
    Core::new(
        curve.knots().clone(),
        curve.control_points().to_vec(),
        curve.weights().to_vec(),
    )
}

pub(crate) fn core2(curve: &NurbsCurve2) -> Result<Core<Point2, 2>, NurbsError> {
    Core::new(
        curve.knots().clone(),
        curve.control_points().to_vec(),
        curve.weights().to_vec(),
    )
}

//! Splitting a curve, restricting it to a range, and clamping an unclamped
//! one. All three insert a knot until it is there `degree` times, where the
//! curve then passes through a control point, and cut there.

use crate::NurbsError;
use crate::insert::Parts;
use crate::knots::{check_interior, check_order};
use crate::shared::{Coords, Core, check_points};
use geometry::{GeometryError, ParameterRange};

/// A failure of `restrict` as a [`GeometryError`], for the `Curve` and
/// `Curve2` traits. Weights too far apart to insert a knot are an
/// [`GeometryError::Overflow`]: the blend has no digits left in an `f64`.
/// An end outside the domain, which `restrict` checks before inserting
/// anything, keeps its parameter and domain. `restrict` documents no other
/// failure; anything else is reported as an overflow too.
pub(crate) fn restrict_error(e: NurbsError) -> GeometryError {
    match e {
        NurbsError::ParameterOutOfDomain { parameter, domain } => {
            GeometryError::ParameterOutOfDomain { parameter, domain }
        }
        _ => GeometryError::Overflow,
    }
}

impl<P: Coords<N>, const N: usize> Core<P, N> {
    /// The parts before and after `u`, which share its control point.
    pub(crate) fn split(&self, u: f64) -> Result<(Self, Self), NurbsError> {
        self.check_inside(u)?;
        let times = self.knots().degree() - self.knots().multiplicity(u);
        let mut before = Parts::of(self).with_normal_weights(|parts| parts.insert(u, times))?;
        let mut after = before.clone();
        before.cut_after(u);
        after.cut_before(u);
        Ok((before.build()?, after.build()?))
    }

    /// The part over `range`.
    pub(crate) fn restrict(&self, range: ParameterRange) -> Result<Self, NurbsError> {
        let domain = self.knots().domain();
        for parameter in [range.start(), range.end()] {
            if !(domain.start() <= parameter && parameter <= domain.end()) {
                return Err(NurbsError::ParameterOutOfDomain { parameter, domain });
            }
        }
        Parts::of(self).clamp(range.start(), range.end())?.build()
    }

    /// The clamped curve equal to the one of any non-decreasing `knots` over
    /// `[knots[degree], knots[points.len()]]`.
    pub(crate) fn from_unclamped(
        degree: usize,
        knots: Vec<f64>,
        points: Vec<P>,
        weights: Vec<f64>,
    ) -> Result<Self, NurbsError> {
        check_order(degree, &knots)?;
        // There are at least `2 * (degree + 1)` knots. Once the points are
        // counted, `count` is `points.len()`.
        let count = knots.len() - degree - 1;
        let (start, end) = (knots[degree], knots[count]);
        if start == end {
            return Err(NurbsError::EmptyDomain { knot: start });
        }
        let inside = knots.partition_point(|&k| k <= start)..knots.partition_point(|&k| k < end);
        check_interior(degree, &knots[inside])?;
        check_points(count, &points, &weights)?;
        let parts = Parts {
            degree,
            knots,
            points,
            weights,
        };
        parts.clamp(start, end)?.build()
    }
}

impl<P> Parts<P> {
    /// The part over `[start, end]`, which is inside the domain and not
    /// empty, with clamped knots. An end that is there `degree + 1` times or
    /// more needs no new control points.
    fn clamp<const N: usize>(mut self, start: f64, end: f64) -> Result<Self, NurbsError>
    where
        P: Coords<N>,
    {
        self.drop_unused(start, end);
        let times = |parts: &Self, u: f64| {
            let there = parts.knots.iter().filter(|&&k| k == u).count();
            parts.degree.saturating_sub(there)
        };
        let mut parts = self.with_normal_weights(|parts| {
            parts.insert(start, times(parts, start))?;
            parts.insert(end, times(parts, end))
        })?;
        parts.cut_after(end);
        parts.cut_before(start);
        Ok(parts)
    }

    /// Drops the control points that do not act on `[start, end]`, and the
    /// knots that only they use, so that their weights can't stand in the way
    /// of the insertions. Neither end is then there more than `degree + 1`
    /// times.
    fn drop_unused(&mut self, start: f64, end: f64) {
        let p = self.degree;
        // The span that ends at or after `end` is `last - 1`, and the
        // points up to it act on the range. `p < last <= points.len()`,
        // since `t[p] <= start < end <= t[points.len()]`.
        let last = self.knots.partition_point(|&k| k < end);
        self.keep_first(last);
        // The span that starts at or before `start` is `span`, and the
        // points from `span - p` on act on the range. `p <= span < last`.
        let span = self.knots.partition_point(|&k| k <= start) - 1;
        self.drop_first(span - p);
    }

    /// Ends the curve at `u`, which is there `degree` times, or already
    /// ends the knots, `degree + 1` times.
    fn cut_after(&mut self, u: f64) {
        // The curve is at control point `below - 1` at `u`. The knot after
        // the last `u` becomes another `u`. One that is equal is left as it
        // is, since a zero has a sign.
        let below = self.knots.partition_point(|&k| k < u);
        self.keep_first(below);
        let last = &mut self.knots[below + self.degree];
        if *last != u {
            *last = u;
        }
    }

    /// Starts the curve at `u`, which is there `degree` times, or already
    /// starts the knots, `degree + 1` times.
    fn cut_before(&mut self, u: f64) {
        // The curve is at control point `span - degree` at `u`. The knot
        // before the first `u` becomes another `u`, unless it is equal.
        let span = self.knots.partition_point(|&k| k <= u) - 1;
        self.drop_first(span - self.degree);
        if self.knots[0] != u {
            self.knots[0] = u;
        }
    }

    /// Keeps the first `count` control points and their knots.
    fn keep_first(&mut self, count: usize) {
        self.points.truncate(count);
        self.weights.truncate(count);
        self.knots.truncate(count + self.degree + 1);
    }

    /// Drops the first `count` control points and their knots.
    fn drop_first(&mut self, count: usize) {
        self.points.drain(..count);
        self.weights.drain(..count);
        self.knots.drain(..count);
    }
}

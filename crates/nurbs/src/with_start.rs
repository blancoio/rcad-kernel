//! Moving the start of a closed curve.

use crate::crease::angle_of_units;
use crate::join::{Joint, assemble, core2, core3, move_knots, moved};
use crate::reverse::Pieces;
use crate::shared::Core;
use crate::{NurbsCurve, NurbsCurve2, NurbsError};
use geometry::{ParameterRange, Point2, Point3};
use numeric::Tolerance;

/// A point type whose closed curves can start elsewhere.
trait Closed<const N: usize>: Joint<N> {
    /// Fails if the curve, with these control points over `domain`, has no
    /// tangent at its ends or a crease where they meet.
    fn check_crease(
        points: &[Self],
        domain: ParameterRange,
        tolerance: Self::Tol,
    ) -> Result<(), NurbsError>;
}

impl Closed<3> for Point3 {
    fn check_crease(
        points: &[Self],
        domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<(), NurbsError> {
        // A curve has at least two control points. A clamped curve starts and
        // ends along the first and last segment of its control polygon.
        let n = points.len();
        let (s0, s1, e0, e1) = (points[0], points[1], points[n - 2], points[n - 1]);
        if s0 == s1 {
            return Err(NurbsError::UndefinedTangent {
                parameter: domain.start(),
            });
        }
        if e0 == e1 {
            return Err(NurbsError::UndefinedTangent {
                parameter: domain.end(),
            });
        }
        let (start, end) = (s1 - s0, e1 - e0);
        let finite = |v: geometry::Vector3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        if !finite(start) || !finite(end) {
            return Err(NurbsError::Overflow);
        }
        // Unit length first, so that tiny segments keep their direction.
        let start = start.normalized().map_err(|_| NurbsError::Overflow)?;
        let end = end.normalized().map_err(|_| NurbsError::Overflow)?;
        let angle = angle_of_units(end, start);
        if angle < tolerance.angular() {
            Ok(())
        } else {
            Err(NurbsError::Crease { angle })
        }
    }
}

impl Closed<2> for Point2 {
    fn check_crease(_: &[Self], _: ParameterRange, (): ()) -> Result<(), NurbsError> {
        Ok(())
    }
}

/// The curve starting where `start` is.
fn with_start<P: Closed<N>, const N: usize>(
    core: &Core<P, N>,
    start: f64,
    tolerance: P::Tol,
) -> Result<Pieces<P>, NurbsError> {
    let domain = core.knots().domain();
    let (a, b) = (domain.start(), domain.end());
    if !(a <= start && start <= b) {
        return Err(NurbsError::ParameterOutOfDomain {
            parameter: start,
            domain,
        });
    }
    // A curve has control points, so there are a first and a last.
    let points = core.points();
    let (first, last) = (points[0], points[points.len() - 1]);
    if !first.meet(last, tolerance) {
        return Err(NurbsError::NotClosed {
            distance: first.distance(last),
        });
    }
    if start == a || start == b {
        return Ok((
            core.knots().clone(),
            points.to_vec(),
            core.weights().to_vec(),
        ));
    }
    P::check_crease(points, domain, tolerance)?;
    let (before, after) = core.split(start)?;
    // Where the second piece ends, once it starts at `a`.
    let middle = a + (b - start);
    let first_knots = move_knots(after.knots().as_slice(), |u| moved(u, start, a))?;
    // The first piece ends at `start`, which is `b` now. Computed, it can be
    // an ulp to either side.
    let images = move_knots(before.knots().as_slice(), |u| {
        if u == start { b } else { moved(u, a, middle) }
    })?;
    assemble(first_knots, &after, &before, &images)
}

impl NurbsCurve {
    /// The same closed curve, starting and ending at the point now at
    /// parameter `start`, over the same domain `[a, b]`. A parameter `u` of
    /// `self` is `a + (u - start)` in the result when `u >= start`, and
    /// `u + (b - start)` when it is below, both rounded. `a` and `b` are
    /// copied. Unless `start` is at an end of the domain, the first and last
    /// control points are equal, bit for bit.
    ///
    /// The curve is [`split`](Self::split) at `start` and the pieces are
    /// [joined](Self::join) the other way round. So the old start becomes a
    /// knot that is there `degree` times, also where the curve is smooth, and
    /// the weights are scaled as a join scales them. A gap there, under the
    /// tolerance, is closed at the old end. A `start` at either end of the
    /// domain gives an exact copy.
    ///
    /// Fails, in this order:
    /// 1. [`NurbsError::ParameterOutOfDomain`], if `start` is NaN or outside
    ///    the domain;
    /// 2. [`NurbsError::NotClosed`], unless the first and last control points
    ///    are strictly closer than `tolerance.linear()`.
    ///
    /// And, unless `start` is at an end of the domain:
    ///
    /// 3. [`NurbsError::UndefinedTangent`], if the first derivative is zero
    ///    where the curve starts (checked first) or ends;
    /// 4. [`NurbsError::Crease`], if the angle between the tangents there is at
    ///    least `tolerance.angular()`. The crease would end up inside the
    ///    curve. [`NurbsError::Overflow`] if neighbouring control points are
    ///    too far apart to have a direction in `f64`s;
    /// 5. [`NurbsError::WeightsTooFarApart`], from the split;
    /// 6. [`NurbsError::KnotsCollide`], if two neighbouring knots, the ends and
    ///    `start` included, are so close that the move loses their order.
    ///    Those from `start` on are checked first;
    /// 7. [`NurbsError::WeightsTooFarApart`], as for a join.
    pub fn with_start(&self, start: f64, tolerance: Tolerance) -> Result<Self, NurbsError> {
        let (knots, points, weights) = with_start(&core3(self)?, start, tolerance)?;
        Self::new(knots, points, weights)
    }
}

impl NurbsCurve2 {
    /// The p-curve moved as [`NurbsCurve::with_start`] moves a curve, with two
    /// differences. A parameter space has no tolerance: the first and last
    /// points must be equal, and any gap is a [`NurbsError::NotClosed`]. And
    /// the tangents are not compared, since an angle between directions in
    /// parameter space means nothing; the crease check belongs to the
    /// edge's curve in model space, which is moved by the same `start`.
    ///
    /// A p-curve that crosses its surface's seam, such as once round a
    /// cylinder, ends a period away from where it starts. It is not closed.
    pub fn with_start(&self, start: f64) -> Result<Self, NurbsError> {
        let (knots, points, weights) = with_start(&core2(self)?, start, ())?;
        Self::new(knots, points, weights)
    }
}

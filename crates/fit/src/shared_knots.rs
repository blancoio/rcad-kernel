use crate::approximation::{RowSet, refine};
use crate::least_squares::{
    curve_from_rows, curve_from_rows_2d, point_row, point_row_2d, point_rows, point_rows_2d,
    row_condition, vector_rows, vector_rows_2d,
};
use crate::{ApproximationLimits, EndCondition, FitError};
use geometry::{Point2, Point3, Vector2, Vector3};
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2};

/// What [`approximate_shared_control_points`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedApproximation<const K: usize> {
    pub knots: KnotVector,
    /// The control points of each set's spline, in the order of the sets.
    pub control_points: Vec<Vec<[f64; K]>>,
    /// The largest residual over all sets.
    pub max_residual: f64,
    /// The set and the row it belongs to, the first set, then the first row,
    /// if several tie.
    pub worst: (usize, usize),
}

/// One curve's data for [`approximate_curves_shared`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointSet3<'a> {
    pub parameters: &'a [f64],
    pub points: &'a [Point3],
    pub start: EndCondition<'a, Point3, Vector3>,
    pub end: EndCondition<'a, Point3, Vector3>,
}

/// One curve's data for [`approximate_curves_shared_2d`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointSet2<'a> {
    pub parameters: &'a [f64],
    pub points: &'a [Point2],
    pub start: EndCondition<'a, Point2, Vector2>,
    pub end: EndCondition<'a, Point2, Vector2>,
}

/// What [`approximate_curves_shared`] gives. The fields are those of
/// [`SharedApproximation`], with a curve for each set.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedCurves {
    pub curves: Vec<NurbsCurve>,
    pub max_residual: f64,
    pub worst: (usize, usize),
}

/// What [`approximate_curves_shared_2d`] gives. The fields are those of
/// [`SharedApproximation`], with a curve for each set.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedCurves2 {
    pub curves: Vec<NurbsCurve2>,
    pub max_residual: f64,
    pub worst: (usize, usize),
}

/// Splines of `degree` on one knot vector, each within the tolerance of every
/// row of its own set.
///
/// This is [`approximate_control_points`](crate::approximate_control_points)
/// with the worst row sought over all sets, and gives the same bits for one
/// set. Each set has its own parameters, number of rows and ends, but all
/// must start and end at the same two parameters, exactly. A knot goes to a
/// parameter of any set. The knots allowed are counted once, not per set.
///
/// Every set has to determine a control point for each shared knot, so one
/// with few rows can stop all of them
/// ([`StopReason::SchoenbergWhitney`](crate::StopReason)), even if its own
/// rows are met.
///
/// Fails as the function for one set does, with these differences. After the
/// degree comes [`FitError::NoCurves`] if there are no sets. Each set in turn
/// is then checked up to [`FitError::EmptyDomain`], followed by
/// [`FitError::DomainMismatch`]. `KnotOutOfRange`, the derivative counts of
/// every set and the end conditions of every set come next, before any fit.
/// An error about one set is the first such set's, and does not name it.
pub fn approximate_shared_control_points<const K: usize>(
    degree: usize,
    sets: &[RowSet<'_, K>],
    limits: ApproximationLimits,
) -> Result<SharedApproximation<K>, FitError> {
    let refined = refine(degree, sets, limits)?;
    Ok(SharedApproximation {
        knots: refined.knots,
        control_points: refined.control_points,
        max_residual: refined.max_residual,
        worst: refined.worst,
    })
}

/// Curves of `degree` on equal knots, with weights all 1, each within the
/// tolerance of its own points: [`approximate_shared_control_points`] with a
/// point for a row. Its rules and errors hold here too.
pub fn approximate_curves_shared(
    degree: usize,
    sets: &[PointSet3<'_>],
    limits: ApproximationLimits,
) -> Result<SharedCurves, FitError> {
    // The rows of each set: points, start derivatives, end derivatives.
    let rows: Vec<_> = sets
        .iter()
        .map(|set| {
            (
                point_rows(set.points),
                vector_rows(set.start.derivatives()),
                vector_rows(set.end.derivatives()),
            )
        })
        .collect();
    let row_sets: Vec<_> = sets
        .iter()
        .zip(&rows)
        .map(|(set, (points, starts, ends))| RowSet {
            parameters: set.parameters,
            rows: points,
            start: row_condition(&set.start, point_row, starts),
            end: row_condition(&set.end, point_row, ends),
        })
        .collect();
    let refined = refine(degree, &row_sets, limits)?;
    let curves = refined
        .control_points
        .iter()
        .map(|control| curve_from_rows(refined.knots.clone(), control))
        .collect::<Result<_, _>>()?;
    Ok(SharedCurves {
        curves,
        max_residual: refined.max_residual,
        worst: refined.worst,
    })
}

/// The same as [`approximate_curves_shared`] for curves in a surface's
/// parameter space, all in the surface's `(u, v)`.
pub fn approximate_curves_shared_2d(
    degree: usize,
    sets: &[PointSet2<'_>],
    limits: ApproximationLimits,
) -> Result<SharedCurves2, FitError> {
    let rows: Vec<_> = sets
        .iter()
        .map(|set| {
            (
                point_rows_2d(set.points),
                vector_rows_2d(set.start.derivatives()),
                vector_rows_2d(set.end.derivatives()),
            )
        })
        .collect();
    let row_sets: Vec<_> = sets
        .iter()
        .zip(&rows)
        .map(|(set, (points, starts, ends))| RowSet {
            parameters: set.parameters,
            rows: points,
            start: row_condition(&set.start, point_row_2d, starts),
            end: row_condition(&set.end, point_row_2d, ends),
        })
        .collect();
    let refined = refine(degree, &row_sets, limits)?;
    let curves = refined
        .control_points
        .iter()
        .map(|control| curve_from_rows_2d(refined.knots.clone(), control))
        .collect::<Result<_, _>>()?;
    Ok(SharedCurves2 {
        curves,
        max_residual: refined.max_residual,
        worst: refined.worst,
    })
}

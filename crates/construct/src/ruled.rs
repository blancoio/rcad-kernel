//! Ruled surfaces: the straight lines between the points of two curves.
use crate::{CompatibleCurve, ConstructError, make_compatible};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve, NurbsSurface};

/// A surface linear in `v` between two curves.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RuledSurface {
    /// `u` is the common parameter of the two curves (the first curve's
    /// domain); `v` runs over `[0, 1]` in degree 1: `v = 0` is `first` and
    /// `v = 1` is `second`. Net index `i * 2 + j`: `[2i]` is the first curve's
    /// point `i`, `[2i + 1]` the second's, copied bit for bit.
    pub surface: NurbsSurface,
    /// The first curve, made compatible with the second.
    pub first: CompatibleCurve,
    /// The second curve, made compatible with the first.
    pub second: CompatibleCurve,
}

/// The ruled surface between two curves: always a spline, whatever the curves
/// are (a planar strip or a cone is not turned into a `Plane` or a `Cone`).
/// Every ruling `v -> S(u, v)` is straight; for non-rational input `v` is the
/// fraction along it. Fails as [`make_compatible`] does on the pair, in the same
/// order. Two curves that coincide are not refused.
pub fn ruled_surface(
    first: &NurbsCurve,
    second: &NurbsCurve,
    tolerance: Tolerance,
) -> Result<RuledSurface, ConstructError> {
    let mut pair = make_compatible(&[first.clone(), second.clone()], tolerance)?.into_iter();
    let (Some(first), Some(second)) = (pair.next(), pair.next()) else {
        return Err(ConstructError::NoCurves);
    };
    let v_knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0])?;
    let (a, b) = (&first.curve, &second.curve);
    let count = 2 * a.control_points().len();
    let mut points = Vec::with_capacity(count);
    let mut weights = Vec::with_capacity(count);
    let rows = a.control_points().iter().zip(b.control_points());
    for ((&p, &q), (&w, &x)) in rows.zip(a.weights().iter().zip(b.weights())) {
        points.extend([p, q]);
        weights.extend([w, x]);
    }
    let surface = NurbsSurface::new(a.knots().clone(), v_knots, points, weights)?;
    Ok(RuledSurface {
        surface,
        first,
        second,
    })
}

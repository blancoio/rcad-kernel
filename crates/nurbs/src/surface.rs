use crate::deboor::{self, Weight};
use crate::shared::{EvalError, check_points};
use crate::wide::Wide;
use crate::{KnotVector, MAX_DEGREE, NurbsError};
use geometry::{ParameterRange, Point3};

/// A rational tensor-product B-spline surface in model space.
///
/// It has its own degree and knots in each parameter, and a net of `nu` by
/// `nv` control points, where `nu` is
/// [`u_knots().control_point_count()`](KnotVector::control_point_count) and
/// `nv` likewise. Control point `(i, j)`, with `i < nu` and `j < nv`, is at
/// index `i * nv + j`: `v` runs fastest. The weights are in the same order.
///
/// Control points (in mm) and weights are kept as a pair, never
/// pre-multiplied, so positions read back exactly. Weights are strictly
/// positive. The surface is clamped: its corners are the corner control
/// points, and each of its four sides is the NURBS curve of that side's
/// control points.
#[derive(Debug, Clone, PartialEq)]
pub struct NurbsSurface {
    u_knots: KnotVector,
    v_knots: KnotVector,
    points: Vec<Point3>,
    weights: Vec<f64>,
}

impl NurbsSurface {
    /// Checks, in this order, that there are `nu * nv` control points, as
    /// many weights, that every coordinate is finite, and that every weight
    /// is positive and finite. An error about a control point or a weight
    /// carries the first bad index, `i * nv + j`.
    ///
    /// Only the product of the counts is checked, so a net given with `u` and
    /// `v` exchanged is not detected.
    pub fn new(
        u_knots: KnotVector,
        v_knots: KnotVector,
        points: Vec<Point3>,
        weights: Vec<f64>,
    ) -> Result<Self, NurbsError> {
        // No list is as long as a saturated product.
        let expected = u_knots
            .control_point_count()
            .saturating_mul(v_knots.control_point_count());
        check_points(expected, &points, &weights)?;
        Ok(Self {
            u_knots,
            v_knots,
            points,
            weights,
        })
    }

    pub fn u_degree(&self) -> usize {
        self.u_knots.degree()
    }

    pub fn v_degree(&self) -> usize {
        self.v_knots.degree()
    }

    pub fn u_knots(&self) -> &KnotVector {
        &self.u_knots
    }

    pub fn v_knots(&self) -> &KnotVector {
        &self.v_knots
    }

    /// The net, with control point `(i, j)` at index `i * nv + j`.
    pub fn control_points(&self) -> &[Point3] {
        &self.points
    }

    /// The weights, in the order of [`control_points`](Self::control_points).
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// The first and last knot in `u`.
    pub fn u_domain(&self) -> ParameterRange {
        self.u_knots.domain()
    }

    /// The first and last knot in `v`.
    pub fn v_domain(&self) -> ParameterRange {
        self.v_knots.domain()
    }

    /// The point at `(u, v)`, by de Boor's algorithm in `v` and then in `u`.
    ///
    /// At an interior knot the span to its right is used, and at the last
    /// knot the span to its left, as in [`KnotVector::find_span`]. The surface
    /// is continuous, so the value is the same either way. At a corner the
    /// control point comes back exactly, except that a coordinate of -0.0 can
    /// come back as 0.0.
    ///
    /// Fails with [`NurbsError::ParameterOutOfDomain`] if `u`, which is
    /// checked first, or `v` is NaN or outside its domain. The ends are
    /// inside. The error carries that parameter and its own domain.
    pub fn point_at(&self, u: f64, v: f64) -> Result<Point3, NurbsError> {
        Ok(self.point(u, v)?)
    }

    /// Where the control points that act on a pair of spans start in the net,
    /// in the `i`-th of their `u_degree + 1` rows. Each row has
    /// `v_degree + 1` of them, side by side.
    fn local_row(&self, (u_span, v_span): (usize, usize), i: usize) -> usize {
        let row = u_span - self.u_degree() + i;
        row * self.v_knots.control_point_count() + v_span - self.v_degree()
    }

    /// The weights that act on a pair of spans, row by row.
    fn local_weights(&self, spans: (usize, usize)) -> impl Iterator<Item = &[f64]> {
        (0..=self.u_degree()).map(move |i| {
            let first = self.local_row(spans, i);
            &self.weights[first..=first + self.v_degree()]
        })
    }

    fn point(&self, u: f64, v: f64) -> Result<Point3, EvalError> {
        let spans = (self.u_knots.span(u)?, self.v_knots.span(v)?);
        // One choice does for both passes: a blend of weights never leaves
        // their range.
        let [x, y, z] = if self.local_weights(spans).any(deboor::need_wide) {
            self.point_in::<Wide>(spans, (u, v))
        } else {
            self.point_in::<f64>(spans, (u, v))
        }?;
        Ok(Point3::new(x, y, z))
    }

    /// De Boor's algorithm in `v` on each row, and then in `u` on the points
    /// and weights that gives, with the weights in `W` throughout: the weight
    /// of a row can be too small to keep its digits in an `f64`.
    fn point_in<W: Weight>(
        &self,
        spans: (usize, usize),
        (u, v): (f64, f64),
    ) -> Result<[f64; 3], EvalError> {
        let (p, q) = (self.u_degree(), self.v_degree());
        let mut d = [[0.0; 3]; MAX_DEGREE + 1];
        let mut w = [W::ZERO; MAX_DEGREE + 1];
        for i in 0..=p {
            let first = self.local_row(spans, i);
            let mut row = [[0.0; 3]; MAX_DEGREE + 1];
            let mut row_weights = [W::ZERO; MAX_DEGREE + 1];
            for j in 0..=q {
                let c = self.points[first + j];
                row[j] = [c.x, c.y, c.z];
                row_weights[j] = W::of(self.weights[first + j]);
            }
            deboor::run(&self.v_knots, spans.1, &mut row, &mut row_weights, v);
            d[i] = row[q];
            w[i] = row_weights[q];
        }
        deboor::run(&self.u_knots, spans.0, &mut d, &mut w, u);
        deboor::finite(d[p])
    }
}

//! The private core shared by [`NurbsCurve`](crate::NurbsCurve) and
//! [`NurbsCurve2`](crate::NurbsCurve2): storage, checks, evaluation and
//! derivatives, for control points of any dimension `N`.

use crate::{KnotVector, MAX_DEGREE, NurbsError, deboor};
use geometry::{GeometryError, MAX_DERIVATIVE_ORDER, ParameterRange, Side};

/// A failure while evaluating, which converts without loss into both
/// [`NurbsError`] and [`GeometryError`]: the two kinds evaluation can have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EvalError {
    OutOfDomain {
        parameter: f64,
        domain: ParameterRange,
    },
    Overflow,
}

impl From<EvalError> for NurbsError {
    fn from(e: EvalError) -> Self {
        match e {
            EvalError::OutOfDomain { parameter, domain } => {
                Self::ParameterOutOfDomain { parameter, domain }
            }
            EvalError::Overflow => Self::Overflow,
        }
    }
}

impl From<EvalError> for GeometryError {
    fn from(e: EvalError) -> Self {
        match e {
            EvalError::OutOfDomain { parameter, domain } => {
                Self::ParameterOutOfDomain { parameter, domain }
            }
            EvalError::Overflow => Self::Overflow,
        }
    }
}

/// A point type with `N` coordinates.
pub(crate) trait Coords<const N: usize>: Copy {
    fn to_array(self) -> [f64; N];
    fn from_array(a: [f64; N]) -> Self;
}

/// One entry per derivative order, `0..=MAX_DERIVATIVE_ORDER`; index 0 is
/// unused.
pub(crate) type Derivatives<const N: usize> = [[f64; N]; MAX_DERIVATIVE_ORDER + 1];

/// The smallest weight sum, beside the largest local weight, that derivatives
/// are computed from: 2^-969. A scaled weight, or a product with one, that
/// falls into the subnormal range is off by up to 2^-1075, which is below one
/// ulp of a sum this large but can be most of a smaller one.
const WEIGHT_SUM_MIN: f64 = f64::from_bits((1023 - 969) << 52);

/// A rational B-spline with control points of type `P`, which has `N`
/// coordinates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Core<P, const N: usize> {
    knots: KnotVector,
    points: Vec<P>,
    weights: Vec<f64>,
}

impl<P: Coords<N>, const N: usize> Core<P, N> {
    /// Fails if there is not one finite point and one weight per control
    /// point of `knots`, or a weight is not a positive finite number.
    pub(crate) fn new(
        knots: KnotVector,
        points: Vec<P>,
        weights: Vec<f64>,
    ) -> Result<Self, NurbsError> {
        let expected = knots.control_point_count();
        if points.len() != expected {
            return Err(NurbsError::ControlPointCountMismatch {
                expected,
                found: points.len(),
            });
        }
        if weights.len() != expected {
            return Err(NurbsError::WeightCountMismatch {
                expected,
                found: weights.len(),
            });
        }
        if let Some(index) = points
            .iter()
            .position(|p| !p.to_array().iter().all(|c| c.is_finite()))
        {
            return Err(NurbsError::NonFinitePoint { index });
        }
        // `> 0.0` is false for NaN, zero and negatives; infinity is checked
        // separately.
        if let Some(index) = weights.iter().position(|&w| !(w > 0.0 && w.is_finite())) {
            return Err(NurbsError::InvalidWeight {
                index,
                weight: weights[index],
            });
        }
        Ok(Self {
            knots,
            points,
            weights,
        })
    }

    pub(crate) fn knots(&self) -> &KnotVector {
        &self.knots
    }

    pub(crate) fn points(&self) -> &[P] {
        &self.points
    }

    pub(crate) fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// The `degree + 1` control points and weights that act on `span`.
    fn local(&self, span: usize) -> ([[f64; N]; MAX_DEGREE + 1], [f64; MAX_DEGREE + 1]) {
        let p = self.knots.degree();
        let mut d = [[0.0; N]; MAX_DEGREE + 1];
        let mut w = [0.0; MAX_DEGREE + 1];
        for j in 0..=p {
            let i = span - p + j;
            d[j] = self.points[i].to_array();
            w[j] = self.weights[i];
        }
        (d, w)
    }

    /// The point at `u`, by de Boor's algorithm on the span
    /// [`KnotVector::find_span`] picks.
    pub(crate) fn point_at(&self, u: f64) -> Result<P, EvalError> {
        let span = self.knots.span(u)?;
        let (d, w) = self.local(span);
        deboor::evaluate(&self.knots, span, d, w, u).map(P::from_array)
    }

    /// The distinct interior knots, ascending: where a derivative may jump.
    pub(crate) fn breaks(&self) -> Vec<f64> {
        let p = self.knots.degree();
        let t = self.knots.as_slice();
        let mut out: Vec<f64> = Vec::new();
        for &k in &t[p + 1..t.len() - p - 1] {
            if out.last() != Some(&k) {
                out.push(k);
            }
        }
        out
    }

    /// The point at `u` and its derivatives up to `order`, as the limit from
    /// `side`, or from the side [`Curve::derivatives`] means when `side` is
    /// `None`. Checks the domain, then the side, then the order, as the
    /// trait's default `derivatives_from` does.
    ///
    /// [`Curve::derivatives`]: geometry::Curve::derivatives
    pub(crate) fn checked_derivatives(
        &self,
        u: f64,
        order: usize,
        side: Option<Side>,
    ) -> Result<(P, Derivatives<N>), GeometryError> {
        let domain = self.knots.domain();
        domain.check(u)?;
        let side = match side {
            Some(side) => {
                let leaves = match side {
                    Side::After => u == domain.end(),
                    Side::Before => u == domain.start(),
                };
                if leaves {
                    return Err(GeometryError::SideOutOfDomain { parameter: u, side });
                }
                side
            }
            None if u == domain.end() => Side::Before,
            None => Side::After,
        };
        if order > MAX_DERIVATIVE_ORDER {
            return Err(GeometryError::UnsupportedDerivativeOrder {
                requested: order,
                max: MAX_DERIVATIVE_ORDER,
            });
        }
        // The point is the same from either side, and is always the one
        // `point_at` gives, bit for bit.
        let point = self.point_at(u)?;
        let ders = self.derivatives(u, order, side)?;
        Ok((point, ders))
    }

    /// Derivatives `1..=order` at `u` from `side`, by the quotient-rule
    /// recurrence on the homogeneous curve (The NURBS Book, ch. 4).
    /// `order` is at most [`MAX_DERIVATIVE_ORDER`].
    ///
    /// The curve is `C = A / W`, with `A = sum N_i w_i P_i` and
    /// `W = sum N_i w_i` polynomial on each span. Their derivatives come from
    /// differenced control points (The NURBS Book, ch. 3), evaluated with the
    /// basis functions of the lower degree. Then, from `A = W C` by Leibniz's rule,
    /// `C^(k) = (A^(k) - sum_{i=1..k} binom(k, i) W^(i) C^(k-i)) / W`.
    ///
    /// Two changes leave `C`'s derivatives as they are while keeping the
    /// numbers small: the local weights are divided by their largest, so
    /// none of the sums can overflow or underflow from the weights' scale,
    /// and the local points are taken relative to the first, which only
    /// moves `C`.
    ///
    /// Fails if the weights that count at `u` are so small beside the largest
    /// local one that the scaled sum `W` is under [`WEIGHT_SUM_MIN`], since the
    /// answer could then be wrong without showing it.
    fn derivatives(&self, u: f64, order: usize, side: Side) -> Result<Derivatives<N>, EvalError> {
        let mut out = [[0.0; N]; MAX_DERIVATIVE_ORDER + 1];
        if order == 0 {
            return Ok(out);
        }
        let knots = &self.knots;
        let t = knots.as_slice();
        let p = knots.degree();
        let span = knots.span_from(u, side)?;
        let first = span - p;
        let (d, w) = self.local(span);

        // Homogeneous local control points, scaled and moved as above.
        let largest = w[..=p].iter().fold(0.0, |a: f64, &b| a.max(b));
        let mut a = [[0.0; N]; MAX_DEGREE + 1];
        let mut b = [0.0; MAX_DEGREE + 1];
        for j in 0..=p {
            b[j] = w[j] / largest;
            for c in 0..N {
                a[j][c] = b[j] * (d[j][c] - d[0][c]);
            }
        }

        let rows = knots.basis_rows(span, u);
        let top = order.min(p);
        // `A^(k)` and `W^(k)` for `k <= top`; above the degree both are 0.
        let mut ak = [[0.0; N]; MAX_DERIVATIVE_ORDER + 1];
        let mut wk = [0.0; MAX_DERIVATIVE_ORDER + 1];
        for k in 0..=top {
            if k > 0 {
                // The control points of the `k`-th derivative, from those of
                // the one before: `(p - k + 1) / (t[g + p + 1] - t[g + k])`
                // times the difference of neighbours. `first + i + k <= span` and
                // `first + i + p + 1 >= span + 1`, so the knot interval
                // holds the non-empty span and the divisor is positive.
                let q = (p - k + 1) as f64;
                for i in 0..=p - k {
                    let g = first + i;
                    let scale = q / (t[g + p + 1] - t[g + k]);
                    for c in 0..N {
                        a[i][c] = scale * (a[i + 1][c] - a[i][c]);
                    }
                    b[i] = scale * (b[i + 1] - b[i]);
                }
            }
            // `rows[p - k][i]` is `N[first + k + i, p - k](u)`, the basis
            // function the `i`-th differenced point goes with.
            let basis = &rows[p - k];
            for i in 0..=p - k {
                for c in 0..N {
                    ak[k][c] += basis[i] * a[i][c];
                }
                wk[k] += basis[i] * b[i];
            }
        }

        let w0 = wk[0];
        if w0 < WEIGHT_SUM_MIN {
            return Err(EvalError::Overflow);
        }
        let mut c0 = [0.0; N];
        for c in 0..N {
            c0[c] = ak[0][c] / w0;
        }
        out[0] = c0;
        // Row `k` of Pascal's triangle, exact in f64 up to order 16.
        let mut binom = [0.0; MAX_DERIVATIVE_ORDER + 1];
        binom[0] = 1.0;
        for k in 1..=order {
            for i in (1..=k).rev() {
                binom[i] += binom[i - 1];
            }
            let mut v = if k <= top { ak[k] } else { [0.0; N] };
            for i in 1..=k.min(top) {
                let f = binom[i] * wk[i];
                for c in 0..N {
                    v[c] -= f * out[k - i][c];
                }
            }
            for c in 0..N {
                out[k][c] = v[c] / w0;
            }
        }
        out[0] = [0.0; N];
        if out[1..=order].iter().flatten().all(|c| c.is_finite()) {
            Ok(out)
        } else {
            Err(EvalError::Overflow)
        }
    }
}

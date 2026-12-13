//! Bounds on the derivatives of a spline, from its control points alone.
//!
//! A rational spline is `C = A / W`, with `A` and `W` polynomial splines in
//! the homogeneous coordinates. Differencing the control points gives the
//! control points of their derivatives (the hodograph, The NURBS Book, ch.
//! 3.3), whose largest norm bounds the derivative over the whole domain, at
//! every break and from both sides. The quotient rule (ch. 4.3 and 4.5) then
//! bounds the derivatives of `C`.
//!
//! Method, for a net of control points `P` with weights `w` divided by the
//! largest weight: with `c` the midpoint of the box of the points and
//! `rho = max |P - c|`, set `Q = w (P - c)`. Then `A = Q / 1`, `W = w`, and
//! `A = W (C - c)`, so by Leibniz's rule
//! `A^(k) = sum_i binom(k, i) W^(i) (C - c)^(k-i)`. With `a_k` the largest
//! norm of a control point of `A^(k)`, `omega_i` the largest absolute value
//! of one of `W^(i)`, `w_min` the smallest weight, and `b_k` a bound on
//! `|C^(k)|` (`b_0 = rho`, a bound on `|C - c|`), it follows that
//! `b_k = (a_k + sum_{i=1..k} binom(k, i) omega_i b_(k-i)) / w_min`. A
//! surface does the same in two parameters.

use crate::{KnotVector, NurbsCurve, NurbsCurve2, NurbsError, NurbsSurface};

/// The highest order a bound is given for.
const ORDER: usize = 3;

/// `[n][k]` is `n` over `k`, for `n` up to [`ORDER`].
const BINOMIAL: [[f64; ORDER + 1]; ORDER + 1] = [
    [1.0, 0.0, 0.0, 0.0],
    [1.0, 1.0, 0.0, 0.0],
    [1.0, 2.0, 1.0, 0.0],
    [1.0, 3.0, 3.0, 1.0],
];

/// A homogeneous control point: up to three scaled coordinates, zero for
/// those a curve in the plane lacks, and the weight last.
type Row = [f64; 4];

const WEIGHT: usize = 3;

/// A net of `rows` by `cols` homogeneous control points, `cols` fastest, with
/// the degree and knots that act on each direction at this order of
/// differencing.
struct Net {
    rows: usize,
    cols: usize,
    data: Vec<Row>,
    u_degree: usize,
    u_knots: Vec<f64>,
    v_degree: usize,
    v_knots: Vec<f64>,
}

impl Net {
    /// The net of the derivative in `u`: `None` if the degree in `u` is
    /// already 0, where the derivative is zero. A term whose knots coincide
    /// is dropped, since its basis function is zero.
    fn differenced_u(&self) -> Result<Option<Net>, NurbsError> {
        let p = self.u_degree;
        if p == 0 {
            return Ok(None);
        }
        let mut data = Vec::with_capacity((self.rows - 1) * self.cols);
        for i in 0..self.rows - 1 {
            let span = self.u_knots[i + p + 1] - self.u_knots[i + 1];
            for j in 0..self.cols {
                let (a, b) = (
                    self.data[i * self.cols + j],
                    self.data[(i + 1) * self.cols + j],
                );
                data.push(difference(a, b, p, span)?);
            }
        }
        Ok(Some(Net {
            rows: self.rows - 1,
            cols: self.cols,
            data,
            u_degree: p - 1,
            u_knots: self.u_knots[1..self.u_knots.len() - 1].to_vec(),
            v_degree: self.v_degree,
            v_knots: self.v_knots.clone(),
        }))
    }

    /// As [`differenced_u`](Self::differenced_u), in `v`.
    fn differenced_v(&self) -> Result<Option<Net>, NurbsError> {
        let p = self.v_degree;
        if p == 0 {
            return Ok(None);
        }
        let mut data = Vec::with_capacity(self.rows * (self.cols - 1));
        for i in 0..self.rows {
            for j in 0..self.cols - 1 {
                let span = self.v_knots[j + p + 1] - self.v_knots[j + 1];
                let (a, b) = (
                    self.data[i * self.cols + j],
                    self.data[i * self.cols + j + 1],
                );
                data.push(difference(a, b, p, span)?);
            }
        }
        Ok(Some(Net {
            rows: self.rows,
            cols: self.cols - 1,
            data,
            u_degree: self.u_degree,
            u_knots: self.u_knots.clone(),
            v_degree: p - 1,
            v_knots: self.v_knots[1..self.v_knots.len() - 1].to_vec(),
        }))
    }

    /// The largest norm of the coordinates of a control point, and the
    /// largest absolute weight, over the net.
    fn largest(&self) -> Result<(f64, f64), NurbsError> {
        let mut a = 0.0_f64;
        let mut omega = 0.0_f64;
        for row in &self.data {
            a = a.max(norm(&row[..WEIGHT])?);
            omega = omega.max(row[WEIGHT].abs());
        }
        Ok((a, omega))
    }
}

/// `p (b - a) / span`, or zero where `span` is zero.
fn difference(a: Row, b: Row, p: usize, span: f64) -> Result<Row, NurbsError> {
    if span == 0.0 {
        return Ok([0.0; 4]);
    }
    let p = p as f64;
    let mut out = [0.0; 4];
    for k in 0..4 {
        out[k] = p * (b[k] - a[k]) / span;
        if !out[k].is_finite() {
            return Err(NurbsError::Overflow);
        }
    }
    Ok(out)
}

/// The Euclidean norm of `v`, which is finite whenever the norm is
/// representable. Fails with [`NurbsError::Overflow`] otherwise.
fn norm(v: &[f64]) -> Result<f64, NurbsError> {
    let top = v.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    if !top.is_finite() {
        return Err(NurbsError::Overflow);
    }
    if top == 0.0 {
        return Ok(0.0);
    }
    let sum: f64 = v.iter().map(|x| (x / top) * (x / top)).sum();
    let n = top * sum.sqrt();
    if n.is_finite() {
        Ok(n)
    } else {
        Err(NurbsError::Overflow)
    }
}

/// Where a spline's control points sit and what acts on them: `cols` points
/// to a row, `cols` fastest, with the degree and knots of each direction. A
/// curve is one column, with degree 0 in `v`.
struct Shape<'a> {
    rows: usize,
    cols: usize,
    u_degree: usize,
    u_knots: &'a [f64],
    v_degree: usize,
    v_knots: &'a [f64],
}

/// The bounds `b[i][j]` on the `(i, j)` partial, for `i <= max_u` and
/// `j <= max_v`, of the spline with these control points and weights.
fn bounds<const N: usize>(
    points: &[[f64; N]],
    weights: &[f64],
    shape: Shape<'_>,
    max_u: usize,
    max_v: usize,
) -> Result<[[f64; ORDER + 1]; ORDER + 1], NurbsError> {
    // Weights relative to the largest keep every product in range.
    let largest = weights.iter().fold(0.0_f64, |m, &w| m.max(w));
    let w: Vec<f64> = weights.iter().map(|&w| w / largest).collect();
    let w_min = w.iter().fold(f64::INFINITY, |m, &w| m.min(w));

    // The midpoint of the box of the points, and the largest distance to it.
    let mut lo = [f64::INFINITY; N];
    let mut hi = [f64::NEG_INFINITY; N];
    let mut reach = 0.0_f64;
    for p in points {
        reach = reach.max(norm(p)?);
        for c in 0..N {
            lo[c] = lo[c].min(p[c]);
            hi[c] = hi[c].max(p[c]);
        }
    }
    let mut centre = [0.0; N];
    for c in 0..N {
        centre[c] = lo[c] * 0.5 + hi[c] * 0.5;
    }
    let mut rho = 0.0_f64;
    let mut data = Vec::with_capacity(points.len());
    for (p, &w) in points.iter().zip(&w) {
        let mut row = [0.0; 4];
        let mut offset = [0.0; N];
        for c in 0..N {
            offset[c] = p[c] - centre[c];
            row[c] = w * offset[c];
        }
        rho = rho.max(norm(&offset)?);
        row[WEIGHT] = w;
        data.push(row);
    }

    // `a[i][j]` and `omega[i][j]`: the largest control point of the homogeneous
    // coordinates and of the weight, differenced `i` times in `u` and `j`
    // times in `v`. Zero where a direction has no degree left.
    let mut a = [[0.0; ORDER + 1]; ORDER + 1];
    let mut omega = [[0.0; ORDER + 1]; ORDER + 1];
    let mut u_net = Some(Net {
        rows: shape.rows,
        cols: shape.cols,
        data,
        u_degree: shape.u_degree,
        u_knots: shape.u_knots.to_vec(),
        v_degree: shape.v_degree,
        v_knots: shape.v_knots.to_vec(),
    });
    for i in 0..=max_u {
        let Some(row_start) = u_net else { break };
        u_net = if i < max_u {
            row_start.differenced_u()?
        } else {
            None
        };
        let mut v_net = Some(row_start);
        for j in 0..=max_v {
            let Some(net) = v_net else { break };
            if (i, j) != (0, 0) {
                (a[i][j], omega[i][j]) = net.largest()?;
            }
            v_net = if j < max_v {
                net.differenced_v()?
            } else {
                None
            };
        }
    }

    let mut b = [[0.0; ORDER + 1]; ORDER + 1];
    b[0][0] = rho;
    for total in 1..=max_u + max_v {
        for i in 0..=max_u.min(total) {
            let j = total - i;
            if j > max_v {
                continue;
            }
            let mut sum = a[i][j];
            for ii in 0..=i {
                for jj in 0..=j {
                    if (ii, jj) != (0, 0) {
                        sum +=
                            BINOMIAL[i][ii] * BINOMIAL[j][jj] * omega[ii][jj] * b[i - ii][j - jj];
                    }
                }
            }
            b[i][j] = sum / w_min;
            if !b[i][j].is_finite() {
                return Err(NurbsError::Overflow);
            }
        }
    }
    b[0][0] = reach;
    Ok(b)
}

impl NurbsCurve {
    /// Numbers `[b0, b1, b2, b3]` with `b0` at least `|C(t)|` and `b_k` at
    /// least the length of the `k`-th derivative at every `t` of the domain,
    /// from both sides at a break. They come from the control points and
    /// weights alone, so no point is evaluated.
    ///
    /// The derivative control points are those of the hodograph, differenced
    /// from the homogeneous control points; the quotient is bounded with
    /// Leibniz's rule, with the smallest weight (taken relative to the
    /// largest) as the divisor. The bounds are not tight in general. For a
    /// clamped polynomial curve, `b_k` is the length of the largest
    /// `k`-th derivative control point, which equals `|C^(k)(start)|` when
    /// the first one is the largest.
    ///
    /// They hold to rounding: a caller that needs a strict bound adds its own
    /// allowance.
    ///
    /// Fails with [`NurbsError::Overflow`] if a value on the way is not
    /// finite.
    pub fn derivative_bounds(&self) -> Result<[f64; 4], NurbsError> {
        let points: Vec<[f64; 3]> = self
            .control_points()
            .iter()
            .map(|p| [p.x, p.y, p.z])
            .collect();
        curve_bounds(&points, self.weights(), self.knots())
    }
}

impl NurbsCurve2 {
    /// As [`NurbsCurve::derivative_bounds`], for a curve in the plane: the
    /// lengths are those of the `(u, v)` vector, so each bounds both
    /// components.
    ///
    /// Fails with [`NurbsError::Overflow`] if a value on the way is not
    /// finite.
    pub fn derivative_bounds(&self) -> Result<[f64; 4], NurbsError> {
        let points: Vec<[f64; 2]> = self.control_points().iter().map(|p| [p.u, p.v]).collect();
        curve_bounds(&points, self.weights(), self.knots())
    }
}

fn curve_bounds<const N: usize>(
    points: &[[f64; N]],
    weights: &[f64],
    knots: &KnotVector,
) -> Result<[f64; 4], NurbsError> {
    let shape = Shape {
        rows: points.len(),
        cols: 1,
        u_degree: knots.degree(),
        u_knots: knots.as_slice(),
        v_degree: 0,
        v_knots: &[],
    };
    let b = bounds(points, weights, shape, ORDER, 0)?;
    Ok([b[0][0], b[1][0], b[2][0], b[3][0]])
}

impl NurbsSurface {
    /// Numbers `b[i][j]` with `b[0][0]` at least `|S|` and `b[i][j]` at least
    /// the length of the partial derivative taken `i` times in `u` and `j`
    /// times in `v`, for `i` and `j` up to 3, at every `(u, v)` of the
    /// domain and from every side at a break. As for
    /// [`NurbsCurve::derivative_bounds`], they come from the control net and
    /// weights alone, differenced in each direction, with the same quotient
    /// bound.
    ///
    /// Fails with [`NurbsError::Overflow`] if a value on the way is not
    /// finite.
    pub fn partial_bounds(&self) -> Result<[[f64; 4]; 4], NurbsError> {
        let points: Vec<[f64; 3]> = self
            .control_points()
            .iter()
            .map(|p| [p.x, p.y, p.z])
            .collect();
        let shape = Shape {
            rows: self.u_knots().control_point_count(),
            cols: self.v_knots().control_point_count(),
            u_degree: self.u_degree(),
            u_knots: self.u_knots().as_slice(),
            v_degree: self.v_degree(),
            v_knots: self.v_knots().as_slice(),
        };
        bounds(&points, self.weights(), shape, ORDER, ORDER)
    }
}

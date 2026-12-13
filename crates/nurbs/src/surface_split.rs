//! Cutting a surface in two along a constant parameter.

use crate::{KnotVector, NurbsError, NurbsSurface};
use std::ops::Range;

impl NurbsSurface {
    /// The parts of the surface before and after `u`, each over its own part
    /// of the `u` parameter and the whole `v` parameter, at the original's
    /// parameters. They share a row of control points and weights, bit for bit,
    /// and the `v` knots are unchanged.
    ///
    /// The knot is inserted until it is there `degree` times, as
    /// [`insert_knot_u`](Self::insert_knot_u) does, and the net is cut at the
    /// row it passes through.
    ///
    /// Fails with [`NurbsError::KnotNotInside`] unless `u` is strictly inside
    /// the `u` domain (the ends, outside and NaN fail), and with
    /// [`NurbsError::WeightsTooFarApart`] as `insert_knot_u` does.
    pub fn split_at_u(&self, u: f64) -> Result<(Self, Self), NurbsError> {
        let (p, m) = (self.u_degree(), self.u_knots().multiplicity(u));
        let full = self.insert_knot_u(u, p - m.min(p))?;
        let (first, second) = cut(full.u_knots(), u)?;
        let nv = full.v_knots().control_point_count();
        // The row the surface passes through at `u`.
        let row = first.control_point_count() - 1;
        let part = |k: KnotVector, r: Range<usize>| {
            Self::new(
                k,
                full.v_knots().clone(),
                full.control_points()[r.clone()].to_vec(),
                full.weights()[r].to_vec(),
            )
        };
        Ok((
            part(first, 0..(row + 1) * nv)?,
            part(second, row * nv..full.weights().len())?,
        ))
    }

    /// [`split_at_u`](Self::split_at_u) in `v`: the parts before and after `v`,
    /// sharing a column of the net.
    pub fn split_at_v(&self, v: f64) -> Result<(Self, Self), NurbsError> {
        let (q, m) = (self.v_degree(), self.v_knots().multiplicity(v));
        let full = self.insert_knot_v(v, q - m.min(q))?;
        let (first, second) = cut(full.v_knots(), v)?;
        let nv = full.v_knots().control_point_count();
        let col = first.control_point_count() - 1;
        let part = |k: KnotVector, r: Range<usize>| {
            Self::new(
                full.u_knots().clone(),
                k,
                columns(full.control_points(), nv, &r),
                columns(full.weights(), nv, &r),
            )
        };
        Ok((part(first, 0..col + 1)?, part(second, col..nv)?))
    }
}

/// The knots before and after `u`, which is there `degree` times: each side
/// gets one more copy of it as its end knot.
fn cut(knots: &KnotVector, u: f64) -> Result<(KnotVector, KnotVector), NurbsError> {
    let (p, t) = (knots.degree(), knots.as_slice());
    let (from, to) = (
        t.partition_point(|&k| k < u),
        t.partition_point(|&k| k <= u),
    );
    let mut first = t[..to].to_vec();
    first.push(t[from]);
    let mut second = vec![t[from]];
    second.extend_from_slice(&t[from..]);
    Ok((KnotVector::new(p, first)?, KnotVector::new(p, second)?))
}

/// The entries `range` of each line of `nv` entries.
fn columns<T: Copy>(values: &[T], nv: usize, range: &Range<usize>) -> Vec<T> {
    values
        .chunks(nv)
        .flat_map(|line| line[range.clone()].iter().copied())
        .collect()
}

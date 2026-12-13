//! Knot removal: the inverse of knot insertion, with a bound on the change.
use crate::insert::Parts;
use crate::shared::{Coords, Core};
use crate::wide::{Real, Wide};
use crate::{NurbsCurve, NurbsCurve2, NurbsError};
use geometry::ParameterRange;

/// What a knot removal did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnotRemoval {
    /// How many copies of the knot came out.
    pub removed: usize,
    /// No point of the curve moved further than this, comparing the old and
    /// the new curve at equal parameters. `0.0` if nothing was removed, and
    /// never above the limit that was given. For a p-curve it is a distance
    /// in the surface's parameter space.
    pub bound: f64,
}

impl NurbsCurve {
    /// Removes the knot `u` up to `times` times: as many times as keep the
    /// curve within `max_error` of this one (`<=`) at every parameter.
    /// Returns the new curve, how many copies came out, and a bound on the
    /// change.
    ///
    /// The degree, the domain, the other knots and the first and last control
    /// points and weights stay exactly as they are. Where the control points
    /// that a removal works on all have one weight, the new ones have it too,
    /// and a coordinate they all share is also kept. If nothing comes out, the
    /// curve is returned as it is.
    ///
    /// The bound is that of the whole change, not a sum over the copies. The
    /// removed copies are put back into the new curve, which gives control
    /// points `Q` and weights `v` to compare with this curve's `P` and `w`, one
    /// by one. The bound is the largest length of
    /// `(P[j] - Q[j]) + (1 - v[j] / w[j]) (Q[j] - Q[k])`, for `j` and `k` at
    /// most the degree apart. With equal weights that is the largest distance
    /// between `P[j]` and `Q[j]`. A small allowance for rounding is added, about
    /// `1e-14` of the largest coordinate for each copy, so a limit of 0
    /// removes nothing, even where the removal is exact.
    ///
    /// With `f64::INFINITY` as the limit, every copy comes out that can. One
    /// cannot if a new control point or the bound is too large for an `f64`,
    /// or if a new weight is not a positive finite number or is too small to
    /// put the knot back with.
    ///
    /// It is not an error if `u` is not a knot of the curve, or is there fewer
    /// than `times` times.
    ///
    /// Fails with [`NurbsError::KnotNotInside`] unless `u` is strictly inside
    /// the domain, then with [`NurbsError::InvalidTolerance`] if `max_error` is
    /// negative or NaN.
    pub fn remove_knot(
        &self,
        u: f64,
        times: usize,
        max_error: f64,
    ) -> Result<(Self, KnotRemoval), NurbsError> {
        let (core, info) = self.core.remove_knot(u, times, max_error)?;
        Ok((Self { core }, info))
    }
}

impl NurbsCurve2 {
    /// [`NurbsCurve::remove_knot`] for a curve in a surface's parameter
    /// space: the same rules, with distances in that space.
    pub fn remove_knot(
        &self,
        u: f64,
        times: usize,
        max_error: f64,
    ) -> Result<(Self, KnotRemoval), NurbsError> {
        let (core, info) = self.core.remove_knot(u, times, max_error)?;
        Ok((Self { core }, info))
    }
}

/// The result for a removal that took nothing out.
const NONE: KnotRemoval = KnotRemoval {
    removed: 0,
    bound: 0.0,
};

/// The equation left out is moved from the middle one only for an `l` this
/// much larger, so that rounding does not decide a tie.
const TIE_MARGIN: f64 = 1.0 + 1e-9;

/// A point in homogeneous form: weighted coordinates and weight.
type Homogeneous<const N: usize> = ([Wide; N], Wide);

impl<P: Coords<N>, const N: usize> Core<P, N> {
    /// [`NurbsCurve::remove_knot`] on the shared core.
    pub(crate) fn remove_knot(
        &self,
        u: f64,
        times: usize,
        max_error: f64,
    ) -> Result<(Self, KnotRemoval), NurbsError> {
        let parts = Parts::of(self);
        match remove(&parts, self.knots().domain(), u, times, max_error)? {
            None => Ok((self.clone(), NONE)),
            Some((parts, info)) => Ok((parts.build()?, info)),
        }
    }
}

/// The core of [`NurbsCurve::remove_knot`]. `None` if nothing comes out.
pub(crate) fn remove<P: Coords<N>, const N: usize>(
    input: &Parts<P>,
    domain: ParameterRange,
    u: f64,
    times: usize,
    max_error: f64,
) -> Result<Option<(Parts<P>, KnotRemoval)>, NurbsError> {
    if !(domain.start() < u && u < domain.end()) {
        return Err(NurbsError::KnotNotInside { knot: u, domain });
    }
    if max_error.is_nan() || max_error < 0.0 {
        return Err(NurbsError::InvalidTolerance {
            distance: max_error,
        });
    }
    let present = input.knots.iter().filter(|&&k| k == u).count();
    let size_in = size(&input.points);
    let mut current = input.clone();
    let mut best = None;
    for copies in 1..=times.min(present) {
        let Some(next) = remove_once(&current, u) else {
            break;
        };
        current = next;
        if let Some(bound) = change_bound(input, &current, u, copies, size_in)
            && bound <= max_error
        {
            let info = KnotRemoval {
                removed: copies,
                bound,
            };
            best = Some((current.clone(), info));
        }
    }
    Ok(best)
}

/// The largest absolute coordinate.
fn size<P: Coords<N>, const N: usize>(points: &[P]) -> f64 {
    points
        .iter()
        .flat_map(|p| p.to_array())
        .fold(0.0, |a, c| a.max(c.abs()))
}

/// One more copy of `u` taken out, or `None` if the equations give a new
/// weight that is not positive and finite, or a point that is not finite.
fn remove_once<P: Coords<N>, const N: usize>(cur: &Parts<P>, u: f64) -> Option<Parts<P>> {
    let (p, t) = (cur.degree, &cur.knots);
    let r = t.partition_point(|&k| k <= u) - 1;
    let s = r + 1 - t.partition_point(|&k| k < u);
    if s == 0 || s > p || r < p + 1 {
        return None;
    }
    let (first, last) = (r - p, r - s);
    let base = first - 1;
    let origin = cur.points[base].to_array();
    let common = cur.weights[base];
    let equal = cur.weights[base..=last + 1].iter().all(|&w| w == common);

    let homogeneous = |i: usize| -> Homogeneous<N> {
        let w = Wide::of(if equal { 1.0 } else { cur.weights[i] });
        let pt = cur.points[i].to_array();
        (
            std::array::from_fn(|c| w.mul(Wide::of(pt[c]).sub(Wide::of(origin[c])))),
            w,
        )
    };
    // `a` and `b` of equation `i`: the shares of `Q[i]` and `Q[i - 1]`.
    let shares = |i: usize| {
        let width = Wide::of(t[i + p + 1] - t[i]);
        (
            Wide::of(u - t[i]).div(width),
            Wide::of(t[i + p + 1] - u).div(width),
        )
    };

    // The `i` equations are dependent: with `l[i + 1] = l[i] a[i] / b[i + 1]`
    // (and alternating signs) the unknown points cancel from the sum of
    // `l[i]` times equation `i`. So leaving out equation `m` misses by a
    // constant over `l[m]`, and an error in equation `i` reaches the miss
    // times `l[i] / l[m]`. The largest `l` misses least and grows no error.
    // This is derived from Boehm's rule, not taken from a text.
    let mut l = vec![Wide::of(1.0); last - first + 1];
    for i in first..last {
        l[i + 1 - first] = l[i - first].mul(shares(i).0).div(shares(i + 1).1);
    }
    let mut m = (first + last) / 2;
    for i in first..=last {
        if l[i - first].div(l[m - first]).to_f64() > TIE_MARGIN {
            m = i;
        }
    }

    let mut q: Vec<Homogeneous<N>> = vec![([Wide::ZERO; N], Wide::ZERO); last + 1 - base];
    q[0] = homogeneous(base);
    q[last - base] = homogeneous(last + 1);
    for i in first..m {
        let (a, b) = shares(i);
        q[i - base] = solve(&homogeneous(i), b, &q[i - 1 - base], a);
    }
    for i in (m + 1..=last).rev() {
        let (a, b) = shares(i);
        q[i - 1 - base] = solve(&homogeneous(i), a, &q[i - base], b);
    }

    let mut points = Vec::with_capacity(last - first);
    let mut weights = Vec::with_capacity(last - first);
    for (x, v) in &q[1..last - base] {
        let weight = if equal { common } else { v.to_f64() };
        if !(weight > 0.0 && weight.is_finite()) {
            return None;
        }
        let w = if equal { Wide::of(1.0) } else { *v };
        let mut a = [0.0; N];
        for c in 0..N {
            // Added before the conversion: the shift alone can exceed an f64.
            a[c] = Wide::of(origin[c]).add(x[c].div(w)).to_f64();
            if !a[c].is_finite() {
                return None;
            }
        }
        points.push(P::from_array(a));
        weights.push(weight);
    }
    let mut out = cur.clone();
    out.points.splice(first..=last, points);
    out.weights.splice(first..=last, weights);
    out.knots.remove(r);
    Some(out)
}

/// `(y - f prev) / d`, for homogeneous points.
fn solve<const N: usize>(
    y: &Homogeneous<N>,
    f: Wide,
    prev: &Homogeneous<N>,
    d: Wide,
) -> Homogeneous<N> {
    (
        std::array::from_fn(|c| y.0[c].sub(f.mul(prev.0[c])).div(d)),
        y.1.sub(f.mul(prev.1)).div(d),
    )
}

/// A bound on the change from `input` to `cur`, which has `copies` fewer
/// copies of `u`, or `None` if there is none.
///
/// The removed copies are put back into `cur`, giving points `Q` and weights
/// `v` on the knots of `input`, whose are `P` and `w`. At a parameter, with
/// `C` the old point, `D` the new one and `N[j]` the basis functions, the sum
/// of `N[j] v[j] (Q[j] - D)` is 0, so `C - D` is the average, with positive
/// weights `N[j] w[j]`, of `(P[j] - Q[j]) + (1 - v[j] / w[j]) (Q[j] - D)`.
/// An average is at most the longest term. `D` lies in the hull of the `Q[k]`
/// that act there, all within the degree of `j`, and a length is convex in
/// `D`, so the longest term has `D = Q[k]` for one of them. The derivation is
/// ours, from the rule of The NURBS Book, ch. 5.
fn change_bound<P: Coords<N>, const N: usize>(
    input: &Parts<P>,
    cur: &Parts<P>,
    u: f64,
    copies: usize,
    size_in: f64,
) -> Option<f64> {
    let mut back = cur.clone();
    back.insert(u, copies).ok()?;
    let n = input.points.len();
    if back.points.len() != n {
        return None;
    }
    let p = input.degree;
    let mut raw = 0.0_f64;
    for j in 0..n {
        let (pj, qj) = (input.points[j].to_array(), back.points[j].to_array());
        let (w, v) = (input.weights[j], back.weights[j]);
        if pj == qj && w == v {
            continue;
        }
        let f = Wide::of(w).sub(Wide::of(v)).div(Wide::of(w));
        let near = j.saturating_sub(p)..=(j + p).min(n - 1);
        for qk in &back.points[near] {
            let qk = qk.to_array();
            let mut len = 0.0_f64;
            for c in 0..N {
                let moved = Wide::of(pj[c]).sub(Wide::of(qj[c]));
                let weight_part = f.mul(Wide::of(qj[c]).sub(Wide::of(qk[c])));
                len = len.hypot(moved.add(weight_part).to_f64());
            }
            if !len.is_finite() {
                return None;
            }
            raw = raw.max(len);
        }
    }
    let size = size_in.max(size(&cur.points));
    let eps = f64::EPSILON;
    let allowance = 64.0 * copies as f64 * (eps * size + eps * raw).max(5e-324);
    let bound = raw + allowance;
    bound.is_finite().then_some(bound)
}

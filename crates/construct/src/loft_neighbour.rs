//! End derivatives of a loft taken from the surface it continues.
//!
//! [`end_derivatives_from_surface`] gives [`loft_with_ends`](crate::loft_with_ends)
//! the vectors that make a loft leave a neighbouring surface `S` with the same
//! tangent plane and, if asked, the same normal curvature along an end section.
//!
//! The section lies on `S`: each segment is `S(p(t))` for a path `p` in the
//! neighbour's `(u, v)`. Going across, the loft follows the neighbour's
//! straight parameter line `s -> S(p(t) + s * across)`, whose first and second
//! derivatives at `s = 0` are
//!
//! - `D1 = a S_u + b S_v`,
//! - `D2 = a^2 S_uu + 2 a b S_uv + b^2 S_vv`.
//!
//! They are the derivatives of one curve on `S`, so a loft that has them at its
//! end meets `S` with the same tangent plane and normal curvature. A
//! model-space direction normal to the boundary is no curve's derivative on
//! `S`, and would not give the curvature.
//!
//! # The field
//!
//! `loft_with_ends` takes one vector `T_i` for each control point of a
//! segment, which define the field `sum N_i w_i T_i / W` over the segment's own
//! knots and weights. The helper solves for the `T_i` that make the field equal
//! `D` at the segment's Greville abscissae: the rows `W(t) D(t)` through
//! `fit::interpolate_control_points`, then `T_i = c_i / w_i`. Where `W D` lies
//! in the span of the `N_i` (a sphere through a circle, a cylinder, a plane)
//! the field is `D` everywhere. Elsewhere it interpolates `D` at the sites: the
//! loft is exact in position there, and close in normal and curvature between
//! them by an amount that docs/enhancements.md gives for one measured case.
use crate::loft_ends::greville;
use crate::{ConstructError, EndDerivatives, LoftEnd};
use geometry::{Curve2, GeometryError, Point3, Side, Surface, Vector2, Vector3};
use numeric::Tolerance;
use nurbs::NurbsCurve;

/// What [`end_derivatives_from_surface`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EndSurfaceOptions {
    /// Also give the second derivative, so the loft meets the neighbour's
    /// normal curvature. Default `false`: the tangent only.
    pub curvature: bool,
}

impl EndSurfaceOptions {
    /// Sets whether the second derivative is given too.
    #[must_use]
    pub fn with_curvature(mut self, curvature: bool) -> Self {
        self.curvature = curvature;
        self
    }
}

/// The end derivatives a loft needs to continue `neighbour` across its `end`
/// section, in the form [`loft_with_ends`](crate::loft_with_ends) takes.
///
/// `paths[k]` is segment `k` of `section` on the neighbour, in its `(u, v)`,
/// with the segment's own parameter: `neighbour(paths[k](t))` is the segment's
/// point at `t`. `across` is the neighbour's `(du, dv)` per unit of the loft's
/// `v`, which increases at both ends, so the neighbour lies where `-across`
/// points at the `First` end and where `across` points at the `Last` end. Both
/// components may be negative; one may be zero.
///
/// For each parameter with component `a` of `across`, the neighbour's partials
/// are the limits from the side the neighbour lies on: at `First`, `Before` for
/// `a > 0` and `After` for `a < 0`; at `Last` the reverse; for `a == 0` the
/// plain side, `After` unless the parameter is at its domain's end. A side that
/// leaves the neighbour's domain is the neighbour's
/// [`SideOutOfDomain`](GeometryError::SideOutOfDomain).
///
/// The vectors are `D1 = a S_u + b S_v` and, with [`EndSurfaceOptions::curvature`],
/// `D2 = a^2 S_uu + 2 a b S_uv + b^2 S_vv`, taken at each segment's Greville
/// abscissae and carried to its control points (see the module comment). The
/// helper does not join segments or check a tangent's length: `loft_with_ends`
/// does both. It does not refuse an `across` along the section.
///
/// The section must lie on the neighbour at the sites: a site whose gap is not
/// under `tolerance.linear()` (`gap < linear` passes) is refused.
///
/// Fails, in this order, with: no segments
/// ([`NoSegments`](ConstructError::NoSegments)); a path count that differs
/// ([`PathCountMismatch`](ConstructError::PathCountMismatch)); an `across` that
/// is zero or not finite ([`InvalidDirection`](GeometryError::InvalidDirection));
/// then, segment by segment and within it site by site: the path's errors, the
/// neighbour's errors, a gap not under the tolerance
/// ([`SectionOffSurface`](ConstructError::SectionOffSurface)), a partial that
/// is not finite ([`Overflow`](GeometryError::Overflow)); after a segment's last
/// site, the solve (`Fit`) and a vector that is not finite (`Overflow`).
pub fn end_derivatives_from_surface(
    end: LoftEnd,
    section: &[NurbsCurve],
    neighbour: &dyn Surface,
    paths: &[&dyn Curve2],
    across: Vector2,
    options: EndSurfaceOptions,
    tolerance: Tolerance,
) -> Result<EndDerivatives, ConstructError> {
    let curvature = options.curvature;
    if section.is_empty() {
        return Err(ConstructError::NoSegments);
    }
    if paths.len() != section.len() {
        return Err(ConstructError::PathCountMismatch {
            expected: section.len(),
            found: paths.len(),
        });
    }
    if !(across.u.is_finite() && across.v.is_finite()) || (across.u == 0.0 && across.v == 0.0) {
        return Err(GeometryError::InvalidDirection.into());
    }
    let job = Job {
        end,
        neighbour,
        across,
        order: if curvature { 2 } else { 1 },
        tolerance,
    };
    let mut first = Vec::with_capacity(section.len());
    let mut second = Vec::with_capacity(section.len());
    for (segment, (curve, path)) in section.iter().zip(paths).enumerate() {
        let (t1, t2) = segment_vectors(&job, segment, curve, *path)?;
        first.push(t1);
        second.push(t2);
    }
    let mut derivatives = EndDerivatives::new(first);
    if curvature {
        derivatives = derivatives.with_second(second);
    }
    Ok(derivatives)
}

/// What is the same for every segment.
struct Job<'a> {
    end: LoftEnd,
    neighbour: &'a dyn Surface,
    across: Vector2,
    /// The highest order of derivative asked for: 1 or 2.
    order: usize,
    tolerance: Tolerance,
}

/// The side of the parameter value `x` that the neighbour lies on, for the
/// component `a` of `across`; `domain_end` is the end of the parameter's domain.
fn side(end: LoftEnd, a: f64, x: f64, domain_end: f64) -> Side {
    if a == 0.0 {
        return if x == domain_end {
            Side::Before
        } else {
            Side::After
        };
    }
    let towards_start = (end == LoftEnd::First) == (a > 0.0);
    if towards_start {
        Side::Before
    } else {
        Side::After
    }
}

fn finite(v: Vector3) -> Result<Vector3, ConstructError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(v)
    } else {
        Err(GeometryError::Overflow.into())
    }
}

fn distance(p: Point3, q: Point3) -> f64 {
    let d = p - q;
    d.x.hypot(d.y).hypot(d.z)
}

/// `T1` and, with order 2, `T2` for one segment: one vector for each of its
/// control points. With order 1 the second list is empty.
fn segment_vectors(
    job: &Job<'_>,
    segment: usize,
    curve: &NurbsCurve,
    path: &dyn Curve2,
) -> Result<(Vec<Vector3>, Vec<Vector3>), ConstructError> {
    let knots = curve.knots();
    let sites = greville(knots);
    let (a, b) = (job.across.u, job.across.v);
    let u_end = job.neighbour.u_domain().end();
    let v_end = job.neighbour.v_domain().end();
    let mut rows1 = Vec::with_capacity(sites.len());
    let mut rows2 = Vec::with_capacity(sites.len());
    for &t in &sites {
        let q = path.evaluate(t)?;
        let u_side = side(job.end, a, q.u, u_end);
        let v_side = side(job.end, b, q.v, v_end);
        let d = job
            .neighbour
            .derivatives_from(q.u, q.v, job.order, u_side, v_side)?;
        let gap = distance(d.point(), curve.point_at(t)?);
        if gap >= job.tolerance.linear() {
            return Err(ConstructError::SectionOffSurface {
                segment,
                parameter: t,
                gap,
            });
        }
        let partial = |i, j| {
            d.get(i, j)
                .ok_or(GeometryError::UnsupportedDerivativeOrder {
                    requested: job.order,
                    max: job.order - 1,
                })
        };
        let basis = knots.basis_functions(t)?;
        let w: f64 = basis
            .values
            .iter()
            .zip(&curve.weights()[basis.first()..])
            .map(|(n, w)| n * w)
            .sum();
        let d1 = finite(partial(1, 0)? * a + partial(0, 1)? * b)?;
        rows1.push([w * d1.x, w * d1.y, w * d1.z]);
        if job.order == 2 {
            let d2 = finite(
                partial(2, 0)? * (a * a)
                    + partial(1, 1)? * (2.0 * a * b)
                    + partial(0, 2)? * (b * b),
            )?;
            rows2.push([w * d2.x, w * d2.y, w * d2.z]);
        }
    }
    let t1 = solve(curve, &sites, &rows1)?;
    let t2 = if job.order == 2 {
        solve(curve, &sites, &rows2)?
    } else {
        Vec::new()
    };
    Ok((t1, t2))
}

/// The control rows `c_i` with `sum N_i(t_k) c_i = rows[k]`, divided by the
/// weights: the vectors `T_i`.
fn solve(
    curve: &NurbsCurve,
    sites: &[f64],
    rows: &[[f64; 3]],
) -> Result<Vec<Vector3>, ConstructError> {
    let c = fit::interpolate_control_points::<3>(curve.knots(), sites, rows, &[], &[])?;
    c.iter()
        .zip(curve.weights())
        .map(|(c, w)| finite(Vector3::new(c[0] / w, c[1] / w, c[2] / w)))
        .collect()
}

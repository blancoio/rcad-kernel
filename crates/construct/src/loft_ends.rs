//! End derivatives of a loft: tangent and curvature across the first and last
//! sections.
//!
//! [`loft_with_ends`] fits a loft that has prescribed first and second `v`
//! derivatives at its first and last sections. They are fitted through task
//! 31's end conditions (`fit::interpolate_control_points`), in weighted
//! coordinates, with the weight's own derivatives zero. Then `W_v = W_vv = 0`
//! along the end, so `S_v = A_v / W` and `S_vv = A_vv / W` there: the surface's
//! derivatives are the ones given, to rounding.
//!
//! # What is given
//!
//! One vector for each control point of each segment of the end section, *as
//! given to the loft*. With the segment's own knots `N_i` and weights `w_i`
//! they define the field `D(t) = sum N_i(t) w_i T_i / sum N_i(t) w_i`: the
//! curve with the section's knots and weights and the vectors as its points.
//! `make_compatible` only scales the weights by a constant, maps the domain
//! affinely, raises the degree and inserts knots, so `W D` stays in the
//! compatible curve's space, and the loft carries the field exactly: at each
//! Greville abscissa of the compatible end curve the loft is given
//! `W'(g) D(m^-1(g))`, which is solved back to the compatible curve's control
//! points (`c_i = w'_i T'_i`).
use crate::loft::fit_loft;
use crate::{CompatibleCurve, ConstructError, DomainMap, Loft, LoftOptions, LoftSection};
use geometry::Vector3;
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve};

/// Which end of a loft: the start of its first piece or the end of its last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoftEnd {
    /// Section 0, where `v = 0` of the first piece.
    First,
    /// The last section, where `v = 1` of the last piece.
    Last,
}

/// Derivatives across `v` prescribed at one end section.
///
/// `first[s][i]`: segment `s`, one vector for each control point `i` of that
/// segment's curve *as given to the loft* (not the compatible curve). With the
/// segment's own knots `N_i` and weights `w_i`, the prescribed derivative at
/// the segment's parameter `t` is the field
/// `D(t) = sum N_i(t) w_i T_i / sum N_i(t) w_i`: the curve with the section's
/// knots and weights and the `T_i` as points. `second`, if given, has the same
/// shape and meaning for `d2S/dv2`.
///
/// Both are derivatives with respect to `v` as it increases, at both ends, so
/// at the last section the tangent points out of the loft. `v` runs over
/// `[0, 1]`: a vector's length is in model units for the whole loft, and about
/// the loft's span is a natural size.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct EndDerivatives {
    /// `dS/dv`, as `[segment][control point of the given curve]`.
    pub first: Vec<Vec<Vector3>>,
    /// `d2S/dv2`, in the same shape. `None`: free.
    pub second: Option<Vec<Vec<Vector3>>>,
}

impl EndDerivatives {
    /// Prescribes `dS/dv` only, one vector for each control point of each
    /// segment. The second derivative is free.
    pub fn new(first: Vec<Vec<Vector3>>) -> Self {
        Self {
            first,
            second: None,
        }
    }

    /// Also prescribes `d2S/dv2`, in the same shape as the first derivative.
    #[must_use]
    pub fn with_second(mut self, second: Vec<Vec<Vector3>>) -> Self {
        self.second = Some(second);
        self
    }

    /// How many derivatives this end prescribes: 1 or 2.
    fn orders(&self) -> usize {
        1 + usize::from(self.second.is_some())
    }

    /// The vectors of `order` (1 or 2), if given.
    fn vectors(&self, order: usize) -> Option<&[Vec<Vector3>]> {
        if order == 1 {
            Some(&self.first)
        } else {
            self.second.as_deref()
        }
    }
}

/// What a loft must do at its outer ends: the first section and the last. `None`:
/// free, as [`loft_sections`](crate::loft_sections) leaves it. The default
/// leaves both free.
///
/// A loft split at sharp sections has the ends of its first and last pieces
/// only: the sharp sections between are creases with no condition.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct LoftEnds {
    /// The derivatives at section 0, where `v = 0` of the first piece.
    pub first: Option<EndDerivatives>,
    /// The derivatives at the last section, where `v = 1` of the last piece.
    pub last: Option<EndDerivatives>,
}

impl LoftEnds {
    /// Prescribes the derivatives at the first section.
    #[must_use]
    pub fn with_first(mut self, first: EndDerivatives) -> Self {
        self.first = Some(first);
        self
    }

    /// Prescribes the derivatives at the last section.
    #[must_use]
    pub fn with_last(mut self, last: EndDerivatives) -> Self {
        self.last = Some(last);
        self
    }

    fn end(&self, end: LoftEnd) -> Option<&EndDerivatives> {
        match end {
            LoftEnd::First => self.first.as_ref(),
            LoftEnd::Last => self.last.as_ref(),
        }
    }
}

const BOTH: [LoftEnd; 2] = [LoftEnd::First, LoftEnd::Last];

/// A surface through `sections`, as [`loft_sections`](crate::loft_sections),
/// with the first and second `v` derivatives prescribed at the first and last
/// sections.
///
/// The derivatives are at the outer ends only: the start of the first piece
/// and the end of the last. A sharp section is a crease with no condition, so
/// the pieces between are fitted as without `ends`, and a middle piece is
/// exactly what [`loft_sections`](crate::loft_sections) gives.
///
/// Each derivative is one condition of the piece it touches. A piece of `m`
/// sections with `s` derivatives at its start and `e` at its end has `m + s +
/// e` conditions: its default degree is `min(3, m + s + e - 1)`; a degree
/// given must satisfy `1 <= degree <= m + s + e - 1` for every piece (the
/// error names the piece's `m`), be at most `nurbs::MAX_DEGREE`, and leave each
/// end at most `degree - 1` derivatives. A loft with no sharp section is one
/// piece with `m` sections and both ends. With no derivatives this is
/// [`loft_sections`](crate::loft_sections) exactly, bit for bit.
///
/// A first-derivative vector shorter than `tolerance.linear()` (length `<`)
/// is refused: a tangent has no normal there. A length exactly at the
/// tolerance passes. Second derivatives may be zero. The check is on the
/// vectors given, not on the field between them.
///
/// The vectors are for the curves of the end section, so that section must not
/// be a [`LoftSection::point`]: a point has no control points to take them
/// ([`EndOnPoint`](ConstructError::EndOnPoint)). A point at the other end is
/// fine.
///
/// Where segments join (and at the seam of closed sections) the vectors of
/// the two segments must be strictly closer than the linear tolerance
/// (`gap < linear` passes); the second one's first row is then made the
/// first one's last row, bit for bit, so neighbouring surfaces still share
/// their boundary.
///
/// Fails, in this order, with: the errors of [`loft_sections`](crate::loft_sections)
/// down to a segment count that differs; then, the first end completely before
/// the last, and within it a section that is a point
/// ([`EndOnPoint`](ConstructError::EndOnPoint)), the first derivatives
/// before the second: the wrong number of segments
/// ([`EndDerivativeSegments`](ConstructError::EndDerivativeSegments)), then
/// the wrong number of vectors in a segment, lowest first
/// ([`EndDerivativeCount`](ConstructError::EndDerivativeCount)); then a
/// component that is not finite
/// ([`NonFiniteEndDerivative`](ConstructError::NonFiniteEndDerivative)); then
/// a short first derivative ([`ZeroTangent`](ConstructError::ZeroTangent));
/// then, piece by piece, a degree out of range
/// ([`InvalidDegree`](ConstructError::InvalidDegree)) and too many derivatives
/// at an end of that piece
/// ([`TooManyEndDerivatives`](ConstructError::TooManyEndDerivatives));
/// `make_compatible`'s errors, segment by segment; a section joint that is not
/// joined, then open and closed sections mixed; vectors that are not joined
/// ([`EndDerivativeNotJoined`](ConstructError::EndDerivativeNotJoined)),
/// first end before last, first derivatives before second, joints lowest
/// first and the seam last; two sections too close; the parameters or knots
/// not computed (`Fit`); the vectors not carried to the compatible curves
/// (`Fit`, `Nurbs`); then, piece by piece and segment by segment, the
/// interpolation not solved (`Fit`), a weight that is not positive and finite,
/// or a surface refused.
pub fn loft_with_ends(
    sections: &[LoftSection],
    ends: &LoftEnds,
    options: LoftOptions,
    tolerance: Tolerance,
) -> Result<Loft, ConstructError> {
    fit_loft(sections, ends, options, tolerance, None)
}

/// The shape, finiteness and length of the vectors given at each end. Returns
/// the number of derivatives at the first and at the last end.
///
/// `curves` are the curves of the first and last sections, `None` for a point.
pub(crate) fn check_vectors(
    curves: [Option<&[NurbsCurve]>; 2],
    ends: &LoftEnds,
    tolerance: Tolerance,
) -> Result<(usize, usize), ConstructError> {
    let mut counts = [0usize; 2];
    for (slot, end) in BOTH.into_iter().enumerate() {
        let Some(given) = ends.end(end) else {
            continue;
        };
        let Some(section) = curves[slot] else {
            return Err(ConstructError::EndOnPoint { end });
        };
        for order in 1..=given.orders() {
            if let Some(rows) = given.vectors(order) {
                check_shape(end, order, rows, section)?;
            }
        }
        for order in 1..=given.orders() {
            if let Some(rows) = given.vectors(order) {
                check_finite(end, order, rows)?;
            }
        }
        check_lengths(end, &given.first, tolerance)?;
        counts[slot] = given.orders();
    }
    Ok((counts[0], counts[1]))
}

/// One row of vectors for each segment, and in it one vector for each of the
/// segment's control points.
fn check_shape(
    end: LoftEnd,
    order: usize,
    rows: &[Vec<Vector3>],
    section: &[NurbsCurve],
) -> Result<(), ConstructError> {
    if rows.len() != section.len() {
        return Err(ConstructError::EndDerivativeSegments {
            end,
            order,
            expected: section.len(),
            found: rows.len(),
        });
    }
    for (segment, (row, curve)) in rows.iter().zip(section).enumerate() {
        let expected = curve.control_points().len();
        if row.len() != expected {
            return Err(ConstructError::EndDerivativeCount {
                end,
                order,
                segment,
                expected,
                found: row.len(),
            });
        }
    }
    Ok(())
}

fn check_finite(end: LoftEnd, order: usize, rows: &[Vec<Vector3>]) -> Result<(), ConstructError> {
    for (segment, row) in rows.iter().enumerate() {
        if let Some(index) = row
            .iter()
            .position(|t| !(t.x.is_finite() && t.y.is_finite() && t.z.is_finite()))
        {
            return Err(ConstructError::NonFiniteEndDerivative {
                end,
                order,
                segment,
                index,
            });
        }
    }
    Ok(())
}

/// A first derivative shorter than the linear tolerance (`<`) is refused.
fn check_lengths(
    end: LoftEnd,
    rows: &[Vec<Vector3>],
    tolerance: Tolerance,
) -> Result<(), ConstructError> {
    for (segment, row) in rows.iter().enumerate() {
        for (index, t) in row.iter().enumerate() {
            let length = t.x.hypot(t.y).hypot(t.z);
            if length < tolerance.linear() {
                return Err(ConstructError::ZeroTangent {
                    end,
                    segment,
                    index,
                    length,
                });
            }
        }
    }
    Ok(())
}

/// Each end may prescribe at most `degree - 1` derivatives (`degree >= 1`).
pub(crate) fn check_derivative_counts(
    first: usize,
    last: usize,
    degree: usize,
) -> Result<(), ConstructError> {
    for (end, count) in [(LoftEnd::First, first), (LoftEnd::Last, last)] {
        if count > degree - 1 {
            return Err(ConstructError::TooManyEndDerivatives { end, count, degree });
        }
    }
    Ok(())
}

fn distance(a: Vector3, b: Vector3) -> f64 {
    (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z)
}

/// Whether the curve sections are closed: the end of the last segment is
/// closer than the linear tolerance to the start of the first. After
/// `join_segments` all sections agree, so the first one says. `compatible` is
/// `[segment][curve section]`, without the rows of points, which are closed
/// whatever their neighbour is.
pub(crate) fn is_closed(compatible: &[Vec<CompatibleCurve>], tolerance: Tolerance) -> bool {
    let start = compatible[0][0].curve.control_points()[0];
    let last = &compatible[compatible.len() - 1][0].curve;
    let end = last.control_points()[last.control_points().len() - 1];
    (end.x - start.x)
        .hypot(end.y - start.y)
        .hypot(end.z - start.z)
        < tolerance.linear()
}

/// The vectors at each joint of an end's segments, and at the seam of closed
/// sections, are closer than the linear tolerance (`<`). `made` is
/// `[segment][curve section]`.
pub(crate) fn check_vectors_joined(
    made: &[Vec<CompatibleCurve>],
    ends: &LoftEnds,
    tolerance: Tolerance,
) -> Result<(), ConstructError> {
    let closed = is_closed(made, tolerance);
    for end in BOTH {
        let Some(given) = ends.end(end) else {
            continue;
        };
        for order in 1..=given.orders() {
            let Some(rows) = given.vectors(order) else {
                continue;
            };
            let segments = rows.len();
            // Every row is non-empty: a curve has control points.
            let first_of = |s: usize| rows[s].first().copied();
            let last_of = |s: usize| rows[s].last().copied();
            let mut joints: Vec<(usize, Option<Vector3>, Option<Vector3>)> = (0..segments - 1)
                .map(|joint| (joint, last_of(joint), first_of(joint + 1)))
                .collect();
            if closed {
                joints.push((segments - 1, last_of(segments - 1), first_of(0)));
            }
            for (joint, a, b) in joints {
                if let (Some(a), Some(b)) = (a, b) {
                    let gap = distance(a, b);
                    if gap >= tolerance.linear() {
                        return Err(ConstructError::EndDerivativeNotJoined {
                            end,
                            order,
                            joint,
                            gap,
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// The derivative rows of both ends, in the compatible curves' basis, as
/// `[order - 1][segment][control point]`: `W' T'` for each control point.
#[derive(Clone)]
pub(crate) struct EndRows {
    first: Vec<Vec<Vec<[f64; 3]>>>,
    last: Vec<Vec<Vec<[f64; 3]>>>,
}

impl EndRows {
    /// The rows for the piece that starts the loft (`first`) and the one that
    /// ends it (`last`); a piece between has none.
    pub(crate) fn for_piece(&self, first: bool, last: bool) -> Self {
        Self {
            first: if first {
                self.first.clone()
            } else {
                Vec::new()
            },
            last: if last { self.last.clone() } else { Vec::new() },
        }
    }

    /// The number of derivatives at the start and at the end.
    pub(crate) fn counts(&self) -> (usize, usize) {
        (self.first.len(), self.last.len())
    }

    /// The start and the end derivatives of column `i` of `segment`, in
    /// weighted coordinates, with the weight's derivatives 0.
    pub(crate) fn columns(&self, segment: usize, i: usize) -> (Vec<[f64; 4]>, Vec<[f64; 4]>) {
        let of = |rows: &[Vec<Vec<[f64; 3]>>]| {
            rows.iter()
                .map(|order| {
                    let c = order[segment][i];
                    [c[0], c[1], c[2], 0.0]
                })
                .collect()
        };
        (of(&self.first), of(&self.last))
    }
}

/// The given field carried to the compatible curves, for each end and order.
/// `compatible` is `[segment][section]` of all `n` sections, `made` the same
/// for the curve sections only, and `curves` the given curves of the first and
/// last section (`Some` wherever the ends prescribe derivatives).
pub(crate) fn end_rows(
    compatible: &[Vec<CompatibleCurve>],
    curves: [Option<&[NurbsCurve]>; 2],
    ends: &LoftEnds,
    n: usize,
    closed: bool,
) -> Result<EndRows, ConstructError> {
    let mut out = [Vec::new(), Vec::new()];
    for (slot, end) in BOTH.into_iter().enumerate() {
        let (Some(given), Some(section)) = (ends.end(end), curves[slot]) else {
            continue;
        };
        let k = match end {
            LoftEnd::First => 0,
            LoftEnd::Last => n - 1,
        };
        for order in 1..=given.orders() {
            let Some(vectors) = given.vectors(order) else {
                continue;
            };
            let mut rows = Vec::with_capacity(vectors.len());
            for (segment, row) in vectors.iter().enumerate() {
                rows.push(carry(&section[segment], row, &compatible[segment][k])?);
            }
            join_rows(&mut rows, closed);
            out[slot].push(rows);
        }
    }
    let [first, last] = out;
    Ok(EndRows { first, last })
}

/// Segment `j + 1` starts at the row segment `j` ends at, bit for bit; closed
/// sections end at the row they start at.
fn join_rows(rows: &mut [Vec<[f64; 3]>], closed: bool) {
    for joint in 1..rows.len() {
        if let Some(&row) = rows[joint - 1].last()
            && let Some(first) = rows[joint].first_mut()
        {
            *first = row;
        }
    }
    if closed
        && let Some(&row) = rows.first().and_then(|r| r.first())
        && let Some(last) = rows.last_mut().and_then(|r| r.last_mut())
    {
        *last = row;
    }
}

/// The Greville abscissae of `knots`: the mean of the `degree` knots after
/// each control point's first, put back inside them if rounding left it, with
/// the first and last exactly the domain's ends.
pub(crate) fn greville(knots: &KnotVector) -> Vec<f64> {
    let p = knots.degree();
    let all = knots.as_slice();
    let count = knots.control_point_count();
    let mut sites: Vec<f64> = (0..count)
        .map(|i| {
            let window = &all[i + 1..=i + p];
            let mean = window.iter().sum::<f64>() / p as f64;
            mean.max(window[0]).min(window[p - 1])
        })
        .collect();
    let domain = knots.domain();
    sites[0] = domain.start();
    sites[count - 1] = domain.end();
    sites
}

/// The rows `W'(g) D(m^-1(g))` of one segment's field at the Greville
/// abscissae `g` of its compatible curve, solved back to control points of
/// the compatible curve's basis.
fn carry(
    given: &NurbsCurve,
    vectors: &[Vector3],
    compatible: &CompatibleCurve,
) -> Result<Vec<[f64; 3]>, ConstructError> {
    let field = NurbsCurve::new(
        given.knots().clone(),
        vectors
            .iter()
            .map(|t| geometry::Point3::new(t.x, t.y, t.z))
            .collect(),
        given.weights().to_vec(),
    )?;
    let curve = &compatible.curve;
    let inverse = DomainMap {
        from: compatible.map.to,
        to: compatible.map.from,
    };
    let domain = given.domain();
    let sites = greville(curve.knots());
    let mut rows = Vec::with_capacity(sites.len());
    for &g in &sites {
        let t = inverse.apply(g).max(domain.start()).min(domain.end());
        let d = field.point_at(t)?;
        let basis = curve.knots().basis_functions(g)?;
        let first = basis.first();
        let w: f64 = basis
            .values
            .iter()
            .zip(&curve.weights()[first..])
            .map(|(b, w)| b * w)
            .sum();
        rows.push([w * d.x, w * d.y, w * d.z]);
    }
    Ok(fit::interpolate_control_points::<3>(
        curve.knots(),
        &sites,
        &rows,
        &[],
        &[],
    )?)
}

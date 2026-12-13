//! Lofted surfaces: a spline surface through a row of sections.
//!
//! Every column of control points is interpolated through the sections in
//! weighted coordinates `(w x, w y, w z, w)`, with one set of parameters and
//! one knot vector across `v` for the whole loft (*The NURBS Book*, section
//! 9.2). The sections are made compatible first, once per segment.
use crate::{CompatibleCurve, ConstructError, make_compatible};
use fit::{Parameterization, interpolate_control_points, interpolation_knots};
use geometry::Point3;
use numeric::Tolerance;
use nurbs::{MAX_DEGREE, NurbsCurve, NurbsSurface};

/// How a loft is fitted across its sections.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LoftOptions {
    /// The degree across the sections. `None`: `min(3, sections - 1)`. A
    /// degree given must satisfy `1 <= degree <= sections - 1` and be at most
    /// `nurbs::MAX_DEGREE`.
    pub degree: Option<usize>,
    /// How the sections are given their `v`. Default: centripetal.
    pub parameterization: Parameterization,
}

/// A surface through sections, one spline surface per segment.
#[derive(Debug, Clone, PartialEq)]
pub struct Loft {
    /// One surface per segment, in segment order. `u` is the compatible
    /// curves' parameter (section 0's domain for that segment); `v` runs over
    /// `[0, 1]` across the sections. Net index `i * n_v + j`; the first and last
    /// `j` are the first and last sections' points and weights, copied.
    pub surfaces: Vec<NurbsSurface>,
    /// The `v` of each section, shared by every surface: first exactly 0.0,
    /// last exactly 1.0, strictly increasing.
    pub parameters: Vec<f64>,
    /// `[section][segment]`: the curves the loft passes through, as
    /// [`make_compatible`] returned them.
    pub sections: Vec<Vec<CompatibleCurve>>,
}

/// A surface through `sections`, given as `[section][segment]`: every section
/// has the same number of segments, and segment `s` of each section is one
/// column of the loft.
///
/// The curves of each segment are made compatible with [`make_compatible`].
/// The surface meets every section; between them it is the interpolant, with
/// each section's `v` found from the distances between neighbouring sections
/// (the largest distance between corresponding control points over all
/// segments). Sections whose weights differ are interpolated as weighted
/// points, so a circle is met as a circle.
///
/// Fails, in this order, with: fewer than two sections; no segments; a section
/// with a different segment count from the first; a degree out of range;
/// [`make_compatible`]'s errors, segment by segment; two neighbouring sections
/// closer than the linear tolerance; the parameters or knots not computed
/// (`Fit`); then, segment by segment, the interpolation not solved (`Fit`), a
/// weight that is not positive and finite, or a surface refused.
pub fn loft(
    sections: &[Vec<NurbsCurve>],
    options: LoftOptions,
    tolerance: Tolerance,
) -> Result<Loft, ConstructError> {
    let n = sections.len();
    if n < 2 {
        return Err(ConstructError::TooFewSections { count: n });
    }
    let segments = sections[0].len();
    if segments == 0 {
        return Err(ConstructError::NoSegments);
    }
    if let Some(section) = sections.iter().position(|s| s.len() != segments) {
        return Err(ConstructError::SegmentCountMismatch {
            section,
            expected: segments,
            found: sections[section].len(),
        });
    }
    let degree = options.degree.unwrap_or_else(|| 3.min(n - 1));
    if degree == 0 || degree > n - 1 || degree > MAX_DEGREE {
        return Err(ConstructError::InvalidDegree {
            degree,
            sections: n,
        });
    }

    // `compatible[s][k]`: segment `s` of section `k`.
    let mut compatible = Vec::with_capacity(segments);
    for s in 0..segments {
        let column: Vec<NurbsCurve> = sections.iter().map(|section| section[s].clone()).collect();
        compatible.push(make_compatible(&column, tolerance)?);
    }

    let distances = section_distances(&compatible);
    if let Some((first, &distance)) = distances
        .iter()
        .enumerate()
        .find(|&(_, &d)| d < tolerance.linear())
    {
        return Err(ConstructError::SectionsTooClose { first, distance });
    }
    let parameters = options
        .parameterization
        .parameters_from_distances(&distances)?;
    let v_knots = interpolation_knots(degree, &parameters, 0, 0)?;

    let mut surfaces = Vec::with_capacity(segments);
    for (segment, curves) in compatible.iter().enumerate() {
        let count = curves[0].curve.control_points().len();
        let mut points = Vec::with_capacity(count * n);
        let mut weights = Vec::with_capacity(count * n);
        for i in 0..count {
            let rows: Vec<[f64; 4]> = curves
                .iter()
                .map(|c| {
                    let (p, w) = (c.curve.control_points()[i], c.curve.weights()[i]);
                    [w * p.x, w * p.y, w * p.z, w]
                })
                .collect();
            let column = interpolate_control_points::<4>(&v_knots, &parameters, &rows, &[], &[])?;
            for (j, row) in column.iter().enumerate() {
                // The ends are the sections' own points and weights, not
                // `(w x) / w`, which need not give `x` back.
                let end = if j == 0 {
                    Some(&curves[0].curve)
                } else if j == n - 1 {
                    Some(&curves[n - 1].curve)
                } else {
                    None
                };
                match end {
                    Some(curve) => {
                        points.push(curve.control_points()[i]);
                        weights.push(curve.weights()[i]);
                    }
                    None => {
                        let w = row[3];
                        points.push(Point3::new(row[0] / w, row[1] / w, row[2] / w));
                        weights.push(w);
                    }
                }
            }
        }
        check_weights(segment, &weights)?;
        let u_knots = curves[0].curve.knots().clone();
        surfaces.push(NurbsSurface::new(
            u_knots,
            v_knots.clone(),
            points,
            weights,
        )?);
    }

    let mut by_section: Vec<Vec<CompatibleCurve>> =
        (0..n).map(|_| Vec::with_capacity(segments)).collect();
    for column in compatible {
        for (section, curve) in by_section.iter_mut().zip(column) {
            section.push(curve);
        }
    }
    Ok(Loft {
        surfaces,
        parameters,
        sections: by_section,
    })
}

/// The distance from each section to the next: the largest distance between
/// corresponding control points over every segment.
fn section_distances(compatible: &[Vec<CompatibleCurve>]) -> Vec<f64> {
    let n = compatible[0].len();
    (0..n - 1)
        .map(|k| {
            let mut largest = 0.0_f64;
            for curves in compatible {
                let a = curves[k].curve.control_points();
                let b = curves[k + 1].curve.control_points();
                for (p, q) in a.iter().zip(b) {
                    let d = (q.x - p.x).hypot(q.y - p.y).hypot(q.z - p.z);
                    if d > largest {
                        largest = d;
                    }
                }
            }
            largest
        })
        .collect()
}

/// The first weight, in net order `i * n_v + j`, that is not greater than zero
/// or not finite (`0.0`, `-0.0`, NaN and infinities all fail).
fn check_weights(segment: usize, weights: &[f64]) -> Result<(), ConstructError> {
    match weights
        .iter()
        .enumerate()
        .find(|&(_, &w)| !(w > 0.0 && w.is_finite()))
    {
        Some((index, &weight)) => Err(ConstructError::NonPositiveWeight {
            segment,
            index,
            weight,
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::check_weights;
    use crate::ConstructError;

    /// The refusal, as (segment, index, weight bits).
    fn refused(segment: usize, weights: &[f64]) -> Option<(usize, usize, u64)> {
        match check_weights(segment, weights) {
            Ok(()) => None,
            Err(ConstructError::NonPositiveWeight {
                segment,
                index,
                weight,
            }) => Some((segment, index, weight.to_bits())),
            Err(other) => panic!("not a weight error: {other:?}"),
        }
    }

    #[test]
    fn no_weights_and_positive_weights_pass() {
        assert_eq!(check_weights(0, &[]), Ok(()));
        assert_eq!(check_weights(0, &[1.0]), Ok(()));
        assert_eq!(check_weights(3, &[1.0, 0.5, 2.0, 1e300]), Ok(()));
    }

    #[test]
    fn positive_zero_is_refused() {
        // The test is `weight > 0.0`: 0.0 is not greater.
        assert_eq!(refused(0, &[0.0]), Some((0, 0, 0.0f64.to_bits())));
    }

    #[test]
    fn negative_zero_is_refused() {
        assert_eq!(refused(0, &[-0.0]), Some((0, 0, (-0.0f64).to_bits())));
    }

    #[test]
    fn nan_is_refused() {
        // `NaN > 0.0` is false, so the negated test catches it; the weight is
        // returned as it was (a NaN, compared by bits).
        let r = refused(0, &[f64::NAN]).unwrap();
        assert_eq!((r.0, r.1), (0, 0));
        assert!(f64::from_bits(r.2).is_nan());
    }

    #[test]
    fn positive_infinity_is_refused() {
        // Greater than 0.0, but not finite.
        assert_eq!(
            refused(0, &[f64::INFINITY]),
            Some((0, 0, f64::INFINITY.to_bits()))
        );
    }

    #[test]
    fn negative_infinity_is_refused() {
        assert_eq!(
            refused(0, &[f64::NEG_INFINITY]),
            Some((0, 0, f64::NEG_INFINITY.to_bits()))
        );
    }

    #[test]
    fn negative_weights_are_refused_including_the_smallest() {
        assert_eq!(refused(0, &[-1.0]), Some((0, 0, (-1.0f64).to_bits())));
        assert_eq!(refused(0, &[-5e-324]), Some((0, 0, (-5e-324f64).to_bits())));
    }

    #[test]
    fn the_smallest_normal_weight_is_accepted() {
        // `f64::MIN_POSITIVE` is greater than 0.0 and finite.
        assert_eq!(check_weights(0, &[f64::MIN_POSITIVE]), Ok(()));
    }

    #[test]
    fn the_smallest_subnormal_weight_is_accepted() {
        // 5e-324 > 0.0: the boundary is zero, not the smallest normal number.
        assert_eq!(check_weights(0, &[5e-324]), Ok(()));
        assert_eq!(check_weights(0, &[1.0, 5e-324, 1.0]), Ok(()));
    }

    #[test]
    fn the_largest_finite_weight_is_accepted() {
        assert_eq!(check_weights(0, &[f64::MAX]), Ok(()));
    }

    #[test]
    fn the_first_bad_index_is_reported() {
        assert_eq!(
            refused(0, &[1.0, 2.0, 0.0, f64::NAN, -1.0]),
            Some((0, 2, 0.0f64.to_bits()))
        );
        let r = refused(0, &[f64::NAN, 0.0]).unwrap();
        assert_eq!(r.1, 0);
        assert_eq!(
            refused(0, &[1.0, f64::INFINITY, 0.0]),
            Some((0, 1, f64::INFINITY.to_bits()))
        );
        // The last index, after good ones.
        assert_eq!(
            refused(0, &[1.0, 1.0, 1.0, -0.0]),
            Some((0, 3, (-0.0f64).to_bits()))
        );
    }

    #[test]
    fn the_segment_is_passed_through() {
        assert_eq!(refused(7, &[1.0, 0.0]), Some((7, 1, 0.0f64.to_bits())));
        assert_eq!(refused(0, &[0.0]).unwrap().0, 0);
        assert_eq!(refused(usize::MAX, &[0.0]).unwrap().0, usize::MAX);
    }
}

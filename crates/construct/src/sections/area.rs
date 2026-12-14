//! The vector area and the perimeter of a closed section, which say which way round it runs.

use crate::ConstructError;
use crate::profile::gauss_legendre;
use geometry::{Curve, GeometryError, Point3, Vector3};
use numeric::Tolerance;
use nurbs::NurbsCurve;
use std::f64::consts::FRAC_PI_2;

/// The vector area `1/2 sum of the integral of p x p' dt` of a closed section and its
/// perimeter, the sum of the integral of `|p'| dt`.
///
/// See [`moments`] for how they are summed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Measure {
    pub(super) area: Vector3,
    pub(super) perimeter: f64,
}

/// The sums over one curve, each taken from the point `o` as the origin.
#[derive(Debug, Clone, Copy)]
pub(super) struct Moments {
    /// The integral of `1/2 (p - o) x p' dt`.
    pub(super) area: Vector3,
    /// The integral of `|p'| dt`: the length.
    pub(super) length: f64,
    /// The integral of `(p - o) |p'| dt`.
    pub(super) first: Vector3,
}

/// The sums of `curve`. A degree-1 curve is made of straight legs between its control points,
/// whatever the weights and knots, and each is summed in closed form: the area of a leg from
/// `a` to `b` is `1/2 a x b`, its length is `|b - a|`, and its centroid is the midpoint. A
/// curve of higher degree is integrated by the Gauss-Legendre rule of the profile code, over
/// each knot span, with at least 16 points and at least as many as the degree: a polynomial
/// span exactly up to rounding, a rational one to the accuracy of a smooth integrand.
pub(super) fn moments(curve: &NurbsCurve, o: Point3) -> Result<Moments, ConstructError> {
    let zero = Vector3::new(0.0, 0.0, 0.0);
    let mut sums = Moments {
        area: zero,
        length: 0.0,
        first: zero,
    };
    if curve.degree() == 1 {
        for pair in curve.control_points().windows(2) {
            let (a, b) = (pair[0] - o, pair[1] - o);
            let length = (b - a).length();
            sums.area = sums.area + a.cross(b) * 0.5;
            sums.length += length;
            sums.first = sums.first + (a + b) * (0.5 * length);
        }
        return Ok(sums);
    }
    let rule = gauss_legendre(curve.degree().max(16));
    let domain = curve.domain();
    let mut knots: Vec<f64> = curve
        .knots()
        .as_slice()
        .iter()
        .copied()
        .filter(|&k| k >= domain.start() && k <= domain.end())
        .collect();
    knots.dedup();
    for span in knots.windows(2) {
        let (mid, half) = (0.5 * (span[0] + span[1]), 0.5 * (span[1] - span[0]));
        for &(x, weight) in &rule {
            // A node of a very short span can round to just outside it.
            let u = (mid + half * x).clamp(span[0], span[1]);
            let derivatives = curve.derivatives(u, 1)?;
            let velocity = derivatives
                .get(1)
                .ok_or(ConstructError::Geometry(GeometryError::Overflow))?;
            let p = derivatives.point() - o;
            let weight = half * weight;
            let speed = weight * velocity.length();
            sums.area = sums.area + p.cross(velocity) * (0.5 * weight);
            sums.length += speed;
            sums.first = sums.first + p * speed;
        }
    }
    Ok(sums)
}

/// The vector area and the perimeter of a section, from the first control point as origin: the
/// area of a closed curve does not depend on it, and a point of the section keeps the numbers
/// small.
pub(super) fn measure(section: &[NurbsCurve]) -> Result<Measure, ConstructError> {
    let o = section[0].control_points()[0];
    let (mut area, mut perimeter) = (Vector3::new(0.0, 0.0, 0.0), 0.0);
    for curve in section {
        let sums = moments(curve, o)?;
        area = area + sums.area;
        perimeter += sums.length;
    }
    Ok(Measure { area, perimeter })
}

impl Measure {
    /// `NoOrientation` unless the length of the area is at least the perimeter times the linear
    /// tolerance: smaller is refused, equal is accepted. A section that has no length, or not a
    /// number for an area, has no orientation either.
    pub(super) fn check(&self, section: usize, tolerance: Tolerance) -> Result<(), ConstructError> {
        let area = self.area.length();
        let perimeter = self.perimeter;
        let accepted = perimeter > 0.0
            && perimeter.is_finite()
            && area.is_finite()
            && area >= perimeter * tolerance.linear();
        if accepted {
            Ok(())
        } else {
            Err(ConstructError::NoOrientation {
                section,
                area,
                perimeter,
            })
        }
    }

    /// Whether this section's vector area points away from `reference`'s: the angle between
    /// them is over a right angle. `OrientationsAtRightAngles` if it is less than the angular
    /// tolerance from one (equal is accepted).
    pub(super) fn is_opposite(
        &self,
        section: usize,
        reference: &Measure,
        tolerance: Tolerance,
    ) -> Result<bool, ConstructError> {
        let (a, b) = (reference.area, self.area);
        let angle = a.cross(b).length().atan2(a.dot(b));
        let deviation = (angle - FRAC_PI_2).abs();
        if deviation < tolerance.angular() {
            return Err(ConstructError::OrientationsAtRightAngles { section, deviation });
        }
        Ok(angle > FRAC_PI_2)
    }
}

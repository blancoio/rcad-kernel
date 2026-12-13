//! Creases: the breaks of a curve where its two sides meet at a sharp angle.

use crate::{NurbsCurve, NurbsError};
use geometry::{Curve, GeometryError, Side, Vector3};
use numeric::Tolerance;
use std::f64::consts::PI;
use std::fmt;

/// A break of a curve that is a crease.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crease {
    /// The parameter of the break.
    pub parameter: f64,
    /// The angle between the two one-sided tangents there, in `[0, pi]`.
    pub angle: f64,
}

/// Why creases could not be found or cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CreaseError {
    /// The crease angle is not above 0 and at most pi.
    InvalidAngle {
        /// The angle that was given.
        angle: f64,
    },
    /// A tangent could not be found.
    Geometry(GeometryError),
    /// A cut failed.
    Nurbs(NurbsError),
}

impl fmt::Display for CreaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAngle { angle } => {
                write!(f, "the crease angle {angle} is not above 0 and at most pi")
            }
            Self::Geometry(e) => e.fmt(f),
            Self::Nurbs(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for CreaseError {}

impl From<GeometryError> for CreaseError {
    fn from(e: GeometryError) -> Self {
        Self::Geometry(e)
    }
}

impl From<NurbsError> for CreaseError {
    fn from(e: NurbsError) -> Self {
        Self::Nurbs(e)
    }
}

/// The angle between two unit vectors, from `atan2` of the cross and dot
/// products. It stays accurate near 0 and near pi, where `acos` of the dot
/// product loses everything.
pub(crate) fn angle_of_units(a: Vector3, b: Vector3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// The angle in `[0, pi]` between two directions of any magnitude. Direction
/// counts, not line: opposite vectors are pi apart.
///
/// The result is the same bit for bit with the arguments swapped, and with
/// either scaled by a positive power of two. The error is that of the two unit
/// vectors, about `2e-16` radian; where their components are exact, a small
/// angle is accurate in relative terms.
///
/// Fails with [`GeometryError::InvalidDirection`] for a zero or non-finite
/// vector, the first argument first.
pub fn angle_between(a: Vector3, b: Vector3) -> Result<f64, GeometryError> {
    Ok(angle_of_units(a.normalized()?, b.normalized()?))
}

/// The angle between the tangents of `curve` on the two sides of `u`. It is 0
/// where the curve is smooth, and works at any `u` that has both sides.
///
/// `tol` only matters to [`Curve::tangent_from`], for a derivative that
/// vanishes. Fails as that does, `Before` first, so the domain's start gives
/// `SideOutOfDomain` and so does its end.
pub fn break_angle(curve: &dyn Curve, u: f64, tol: Tolerance) -> Result<f64, GeometryError> {
    let before = curve.tangent_from(u, Side::Before, tol)?;
    let after = curve.tangent_from(u, Side::After, tol)?;
    Ok(angle_of_units(before, after))
}

pub(crate) fn check_angle(angle: f64) -> Result<(), CreaseError> {
    if 0.0 < angle && angle <= PI {
        Ok(())
    } else {
        Err(CreaseError::InvalidAngle { angle })
    }
}

/// The breaks of `curve` where the tangents of the two sides meet at
/// `crease_angle` or more, in ascending order. An angle strictly under
/// `crease_angle` is smooth and an angle equal to it is a crease, so a full
/// reversal (pi) is a crease at every valid angle. This is not
/// [`Tolerance::is_parallel`](numeric::Tolerance::is_parallel), which calls a
/// reversal parallel.
///
/// Only the breaks the curve lists are tested. A cusp inside one polynomial
/// piece is not found; a knot put at the cusp makes it a break. The closing
/// join of a closed curve is not a break and is not tested.
///
/// The crease angle is the caller's, usually `tol.angular()`. Rounding in
/// stored control points can make a smooth join look creased at that default:
/// a circle of radius 0.1 mm centred 100 m from the origin has join angles of
/// about `1e-10`. Data like that needs a larger crease angle.
///
/// Fails, in this order:
/// 1. [`CreaseError::InvalidAngle`], unless `0 < crease_angle <= pi`. Above pi
///    nothing could be a crease, so it is refused rather than turning creases
///    off;
/// 2. [`CreaseError::Geometry`], from the lowest break whose angle cannot be
///    found.
pub fn find_creases(
    curve: &dyn Curve,
    crease_angle: f64,
    tol: Tolerance,
) -> Result<Vec<Crease>, CreaseError> {
    check_angle(crease_angle)?;
    let mut out = Vec::new();
    for parameter in curve.breaks() {
        let angle = break_angle(curve, parameter, tol)?;
        if angle >= crease_angle {
            out.push(Crease { parameter, angle });
        }
    }
    Ok(out)
}

impl NurbsCurve {
    /// Cuts the curve at each of its [`find_creases`], returning the pieces in
    /// order: one more than there are creases, each over its own part of the
    /// original parameter, as [`split`](Self::split) keeps it. Neighbours share
    /// their end point bit for bit. With no crease the result is the curve
    /// itself.
    ///
    /// Fails as [`find_creases`] does, and with
    /// [`NurbsError::WeightsTooFarApart`] from a split, wrapped in
    /// [`CreaseError::Nurbs`].
    pub fn split_at_creases(
        &self,
        crease_angle: f64,
        tol: Tolerance,
    ) -> Result<Vec<Self>, CreaseError> {
        let mut pieces = Vec::new();
        let mut rest = self.clone();
        for crease in find_creases(self, crease_angle, tol)? {
            let (head, tail) = rest.split(crease.parameter)?;
            pieces.push(head);
            rest = tail;
        }
        pieces.push(rest);
        Ok(pieces)
    }
}

//! Creases: the breaks of a curve where its two sides meet at a sharp angle.

use crate::{NurbsCurve, NurbsError, NurbsSurface};
use geometry::{Curve, GeometryError, NormalScale, Side, Surface, Vector3, normal_is_undefined};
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

/// How many samples [`find_surface_creases`] takes in each span of a break
/// line, apart from the one at its start: positions `k / 8` of the way along,
/// for `k = 0..=8`. A crease that falls between samples is not seen.
pub const CREASE_SAMPLES_PER_SPAN: usize = 8;

/// The parameter a break line of a surface is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceDirection {
    /// The line `u = parameter`, running along `v`.
    U,
    /// The line `v = parameter`, running along `u`.
    V,
}

/// A break line of a surface that is a crease.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceCrease {
    /// Which parameter is constant along the line.
    pub direction: SurfaceDirection,
    /// The value of that parameter.
    pub parameter: f64,
    /// The largest sampled angle between the unit normals on the two sides.
    pub angle: f64,
    /// The other parameter at the first sample that has that angle.
    pub at: f64,
}

/// The creases of a surface, and how many samples could not be taken.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceCreases {
    /// The creases: `u` lines ascending, then `v` lines ascending.
    pub creases: Vec<SurfaceCrease>,
    /// Samples left out because a normal was undefined on either side, over
    /// all lines, creases or not.
    pub skipped: usize,
}

/// The break lines of `surface`, in `u` and in `v`, along which the normals on
/// the two sides meet at `crease_angle` or more, by the same rule as
/// [`find_creases`]: strictly under is smooth, at or over is a crease.
///
/// A line is sampled at [`CREASE_SAMPLES_PER_SPAN`] steps along each span
/// between consecutive breaks of the other parameter, ends of the domain
/// included, and its angle is the largest sample. The normal on a side is
/// `S_u x S_v` from that side's one-sided first derivatives, unit length. It
/// is undefined by [`normal_is_undefined`], judged with `scale` and
/// `tol.linear()`, as in the rest of the kernel; that sample is skipped and
/// counted, since a spline sphere or cone has poles on its break lines. A line
/// with no usable sample is not a crease. At a span's end the other parameter
/// is taken from inside the span, so a break between spans is sampled from both
/// sides.
///
/// The angle is between normals and not between `S_u` directions, so a break
/// that only shears the parameters of a smooth surface is not a crease. A
/// crease that falls between samples is not seen, and a crease that covers
/// only part of its line is reported for the line.
///
/// Fails, in this order: [`CreaseError::InvalidAngle`], as for
/// [`find_creases`]; then [`CreaseError::Geometry`] from the first sample
/// whose derivatives fail, an overflow included.
pub fn find_surface_creases(
    surface: &dyn Surface,
    crease_angle: f64,
    scale: &NormalScale,
    tol: Tolerance,
) -> Result<SurfaceCreases, CreaseError> {
    check_angle(crease_angle)?;
    let normal = |u: f64, v: f64, us: Side, vs: Side| -> Result<Option<Vector3>, GeometryError> {
        let d = surface.derivatives_from(u, v, 1, us, vs)?;
        let (Some(su), Some(sv)) = (d.get(1, 0), d.get(0, 1)) else {
            return Ok(None);
        };
        let cross = su.cross(sv);
        if normal_is_undefined(cross.length(), scale, tol.linear()) {
            return Ok(None);
        }
        Ok(cross.normalized().ok())
    };
    let (ud, vd) = (surface.u_domain(), surface.v_domain());
    let (ub, vb) = (surface.u_breaks(), surface.v_breaks());
    let mut found = SurfaceCreases {
        creases: Vec::new(),
        skipped: 0,
    };
    for (direction, lines, along, domain) in [
        (SurfaceDirection::U, &ub, &vb, vd),
        (SurfaceDirection::V, &vb, &ub, ud),
    ] {
        let mut ends = vec![domain.start()];
        ends.extend(along);
        ends.push(domain.end());
        for &parameter in lines {
            let mut worst: Option<(f64, f64)> = None;
            for span in ends.windows(2) {
                for k in 0..=CREASE_SAMPLES_PER_SPAN {
                    let last = k == CREASE_SAMPLES_PER_SPAN;
                    let at = if last {
                        span[1]
                    } else {
                        span[0] + (span[1] - span[0]) * (k as f64 / CREASE_SAMPLES_PER_SPAN as f64)
                    };
                    // An inner sample of a span a few ulps long can round to
                    // its end; it is read from inside the span all the same.
                    let inside = if last || at >= span[1] {
                        Side::Before
                    } else {
                        Side::After
                    };
                    let side = |s: Side| match direction {
                        SurfaceDirection::U => normal(parameter, at, s, inside),
                        SurfaceDirection::V => normal(at, parameter, inside, s),
                    };
                    let (Some(a), Some(b)) = (side(Side::Before)?, side(Side::After)?) else {
                        found.skipped += 1;
                        continue;
                    };
                    let angle = angle_of_units(a, b);
                    if worst.is_none_or(|(w, _)| angle > w) {
                        worst = Some((angle, at));
                    }
                }
            }
            if let Some((angle, at)) = worst
                && angle >= crease_angle
            {
                found.creases.push(SurfaceCrease {
                    direction,
                    parameter,
                    angle,
                    at,
                });
            }
        }
    }
    Ok(found)
}

impl NurbsSurface {
    /// Cuts the surface along its [`find_surface_creases`] into pieces that
    /// are smooth across their edges, as far as the sampling shows. The result
    /// is `out[i][j]`: strip `i` in `u`, and in it piece `j` in `v`, each over
    /// its own part of the original parameters. With no crease the result is
    /// one strip of one piece, equal to the surface.
    ///
    /// The creases are found once, on the whole surface. A crease that covers
    /// only part of its line cuts along the whole line, so that every piece
    /// is a rectangle in the parameters.
    ///
    /// Fails as [`find_surface_creases`] does, and with the errors of
    /// [`split_at_u`](Self::split_at_u) wrapped in [`CreaseError::Nurbs`].
    pub fn split_at_creases(
        &self,
        crease_angle: f64,
        scale: &NormalScale,
        tol: Tolerance,
    ) -> Result<Vec<Vec<Self>>, CreaseError> {
        let found = find_surface_creases(self, crease_angle, scale, tol)?.creases;
        let lines = |d: SurfaceDirection| {
            found
                .iter()
                .filter(move |c| c.direction == d)
                .map(|c| c.parameter)
        };
        let mut strips = Vec::new();
        let mut rest = self.clone();
        for u in lines(SurfaceDirection::U) {
            let (head, tail) = rest.split_at_u(u)?;
            strips.push(head);
            rest = tail;
        }
        strips.push(rest);
        let mut out = Vec::new();
        for strip in strips {
            let mut row = Vec::new();
            let mut rest = strip;
            for v in lines(SurfaceDirection::V) {
                let (head, tail) = rest.split_at_v(v)?;
                row.push(head);
                rest = tail;
            }
            row.push(rest);
            out.push(row);
        }
        Ok(out)
    }
}

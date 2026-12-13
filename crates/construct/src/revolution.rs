use crate::ConstructError;
use geometry::{Cylinder, ParameterRange, Plane, Surface};
use nurbs::{AngleMap, NurbsSurface};

/// The surface a revolution made.
#[derive(Debug, Clone, PartialEq)]
pub enum RevolvedSurface {
    Plane(Plane),
    Cylinder(Cylinder),
    Spline(NurbsSurface),
}

impl RevolvedSurface {
    /// The surface through its trait.
    pub fn as_surface(&self) -> &dyn Surface {
        match self {
            Self::Plane(surface) => surface,
            Self::Cylinder(surface) => surface,
            Self::Spline(surface) => surface,
        }
    }
}

/// Which sides of a revolved surface, along `v`, lie on the axis: the profile's
/// start, and its end. A side on the axis is one point of model space, however
/// far round `u` goes.
///
/// A side is collapsed when its end of the profile is less than the linear
/// tolerance from the axis. The surface is not moved onto the axis: the row at
/// `u = 0` is still the profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollapsedSides {
    pub v_start: bool,
    pub v_end: bool,
}

/// How each surface kind follows the profile's parameter and the angle.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// `u` is the turn spline's parameter, `v` the profile's own.
    Spline { angles: AngleMap },
}

/// Where a point of the revolution lies on its surface: the point of the
/// profile at parameter `t`, turned by `angle` radians about the axis.
///
/// For a spline, `u` is the turn spline's own parameter, not the angle (see
/// `nurbs::AngleMap`), and `v` is the profile's parameter. So the map is a
/// function that can fail, not an affine map as in an extrusion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RevolutionMap {
    turn: ParameterRange,
    kind: Kind,
}

impl RevolutionMap {
    pub(crate) fn spline(turn: ParameterRange, angles: AngleMap) -> Self {
        Self {
            turn,
            kind: Kind::Spline { angles },
        }
    }

    /// The surface's `(u, v)` for the profile's point at parameter `t`, turned
    /// by `angle` radians, from 0 (the profile) to the angle revolved.
    ///
    /// `t` is not checked: it is the profile's parameter, and the surface
    /// refuses a `v` outside its domain when evaluated.
    ///
    /// Fails with `Geometry(ParameterOutOfDomain)`, whose domain is the turn,
    /// if `angle` is NaN or outside it. Both ends are inside.
    pub fn apply(&self, t: f64, angle: f64) -> Result<(f64, f64), ConstructError> {
        self.turn.check(angle)?;
        Ok(match self.kind {
            Kind::Spline { angles } => (angles.parameter_at(angle)?, t),
        })
    }
}

/// A surface made by turning a profile about an axis, and how the profile and
/// the angle map onto its parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Revolution {
    pub surface: RevolvedSurface,
    pub map: RevolutionMap,
    pub collapsed: CollapsedSides,
    /// The most any point of the surface can be from the true revolution, in
    /// millimetres. Zero unless a line within the angular tolerance of parallel
    /// or perpendicular to the axis was taken as exactly so.
    pub deviation: f64,
}

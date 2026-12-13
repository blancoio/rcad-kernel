use geometry::{Cylinder, Plane, Surface};
use nurbs::NurbsSurface;

/// The surface an extrusion made.
#[derive(Debug, Clone, PartialEq)]
pub enum ExtrudedSurface {
    Plane(Plane),
    Cylinder(Cylinder),
    Spline(NurbsSurface),
}

impl ExtrudedSurface {
    /// The surface through its trait.
    pub fn as_surface(&self) -> &dyn Surface {
        match self {
            Self::Plane(surface) => surface,
            Self::Cylinder(surface) => surface,
            Self::Spline(surface) => surface,
        }
    }
}

/// Where a point of the extrusion lies on its surface: the point at profile
/// parameter `t`, pushed `s` millimetres along the direction, is the
/// surface's point at `(t + shear * s, scale * s)`.
///
/// For a spline the surface's `u` is the spline's own parameter. For a circle
/// that is not the angle: see `nurbs::AngleMap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterMap {
    pub shear: f64,
    pub scale: f64,
}

impl ParameterMap {
    /// `(u, v)` for profile parameter `t` and distance `s`.
    pub fn apply(&self, t: f64, s: f64) -> (f64, f64) {
        (t + self.shear * s, self.scale * s)
    }
}

/// A surface made by pushing a profile along a direction, and how the
/// profile and the distance map onto its parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Extrusion {
    pub surface: ExtrudedSurface,
    pub map: ParameterMap,
    /// The most any point of the surface can be from the true extrusion, in
    /// millimetres. Zero unless a direction within the angular tolerance of a
    /// cylinder's axis was taken as the axis.
    pub deviation: f64,
}

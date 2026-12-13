use geometry::GeometryError;
use nurbs::NurbsError;
use std::fmt;

/// Error returned by the operations in the `construct` crate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConstructError {
    /// The length was NaN, infinite, zero or negative.
    InvalidLength { length: f64 },
    /// The direction lies along the profile, or in its plane: the surface
    /// would have no area, or fold flat onto the profile's plane.
    DirectionInProfilePlane,
    /// A shape refused its data: the direction has no direction, or the
    /// length, or a side of the plane, is zero within the linear tolerance.
    Geometry(GeometryError),
    /// A spline could not be made.
    Nurbs(NurbsError),
}

impl From<GeometryError> for ConstructError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

impl From<NurbsError> for ConstructError {
    fn from(error: NurbsError) -> Self {
        Self::Nurbs(error)
    }
}

impl fmt::Display for ConstructError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { length } => {
                write!(f, "length {length} is not a positive finite distance")
            }
            Self::DirectionInProfilePlane => {
                write!(f, "the direction lies in the profile's plane")
            }
            Self::Geometry(error) => error.fmt(f),
            Self::Nurbs(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ConstructError {}

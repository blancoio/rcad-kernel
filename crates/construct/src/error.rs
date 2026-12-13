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
    /// The angle of a revolution was NaN, infinite, zero or negative. A turn
    /// the other way is a turn about the reversed axis.
    InvalidAngle { angle: f64 },
    /// Every control point of the profile is within the linear tolerance of
    /// the axis: revolving it sweeps no surface.
    ProfileOnAxis,
    /// The profile is not in a plane that holds the axis: some control point is
    /// at least the linear tolerance out of the plane through the axis and the
    /// point farthest from it.
    ProfileNotInAxisPlane,
    /// Part of the profile is on the far side of the axis: its signed distance
    /// from the axis, in the profile's plane, reaches minus the linear
    /// tolerance. The surface would cross itself.
    ProfileCrossesAxis,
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
            Self::InvalidAngle { angle } => {
                write!(
                    f,
                    "angle {angle} is not a positive finite number of radians"
                )
            }
            Self::ProfileOnAxis => write!(f, "the profile lies on the axis"),
            Self::ProfileNotInAxisPlane => {
                write!(f, "the profile is not in a plane that holds the axis")
            }
            Self::ProfileCrossesAxis => write!(f, "the profile crosses the axis"),
            Self::Geometry(error) => error.fmt(f),
            Self::Nurbs(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ConstructError {}

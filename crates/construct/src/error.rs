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
    /// No curves were given.
    NoCurves,
    /// Curve `index` has first weight `first` and last weight `last`, and they
    /// are not equal bit for bit.
    UnequalEndWeights { index: usize, first: f64, last: f64 },
    /// Curve `open` is open and curve `closed` is closed; each is the lowest
    /// such index.
    MixedClosure { open: usize, closed: usize },
    /// An interior knot of curve `index`, mapped to the common domain, is
    /// `knot`, closer than the merge limit to an end of the domain.
    KnotAtEnd { index: usize, knot: f64 },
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
            Self::NoCurves => write!(f, "no curves were given"),
            Self::UnequalEndWeights { index, first, last } => write!(
                f,
                "curve {index} has end weights {first} and {last}, which differ"
            ),
            Self::MixedClosure { open, closed } => {
                write!(f, "curve {open} is open and curve {closed} is closed")
            }
            Self::KnotAtEnd { index, knot } => write!(
                f,
                "a knot of curve {index} is at {knot}, too close to an end of the domain"
            ),
        }
    }
}

impl std::error::Error for ConstructError {}

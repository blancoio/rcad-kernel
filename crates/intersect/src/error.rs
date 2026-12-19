//! Why an intersection could not be computed.

use geometry::GeometryError;
use std::error::Error;
use std::fmt;

/// Why an intersection function gave no answer.
///
/// Not an answer such as "no intersection": that is a value of the result.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum IntersectError {
    /// The curve is not of a kind this pairing is solved for, or, for the
    /// curve and surface pairs not yet solved, the curve is not solved with
    /// this surface.
    UnsupportedCurve,
    /// The surface is not of a kind the function is solved for.
    UnsupportedSurface,
    /// Evaluating a curve or a surface failed.
    Geometry(GeometryError),
}

impl fmt::Display for IntersectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedCurve => write!(f, "this curve is not supported with this surface"),
            Self::UnsupportedSurface => write!(f, "this surface is not supported"),
            Self::Geometry(error) => write!(f, "geometry failed: {error}"),
        }
    }
}

impl Error for IntersectError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Geometry(error) => Some(error),
            _ => None,
        }
    }
}

impl From<GeometryError> for IntersectError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

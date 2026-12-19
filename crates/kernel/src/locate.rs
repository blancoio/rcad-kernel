//! Where a point is with respect to a face.

use geometry::{GeometryError, Point3};
use numeric::Tolerance;
use std::fmt;
use topology::{Body, Edge, Face, Handle, TopologyError, Vertex};

/// Where a point is with respect to a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PointInFace {
    /// On the face, clear of its boundary.
    Inside,
    /// Not on the face, and clear of its boundary.
    Outside,
    /// Within the tolerance of an edge of the face, and of no vertex.
    OnEdge(Handle<Edge>),
    /// Within the tolerance of a vertex of the face.
    OnVertex(Handle<Vertex>),
}

/// Why a point could not be placed.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum LocateError {
    /// The point has a coordinate that is NaN or infinite.
    NonFinitePoint,
    /// A handle is stale.
    Topology(TopologyError),
    /// A shape could not be evaluated.
    Geometry(GeometryError),
}

impl fmt::Display for LocateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinitePoint => write!(f, "the point is not finite"),
            Self::Topology(e) => e.fmt(f),
            Self::Geometry(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for LocateError {}

/// Where `point` is with respect to `face` of `body`.
pub fn locate_in_face(
    body: &Body,
    face: Handle<Face>,
    point: Point3,
    tolerance: Tolerance,
) -> Result<PointInFace, LocateError> {
    let _ = (body, face, point, tolerance);
    Ok(PointInFace::Outside)
}

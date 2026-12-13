//! Surfaces built from curves.
//!
//! [`extrude_line`] pushes a profile curve along a direction. The kind of
//! surface follows the type of the profile: a line gives a
//! [`Plane`](geometry::Plane). The result says how the profile's parameter and
//! the distance pushed map onto the surface's `(u, v)`, in a [`ParameterMap`].

mod error;
mod extrude;
mod extrusion;

pub use error::ConstructError;
pub use extrude::extrude_line;
pub use extrusion::{ExtrudedSurface, Extrusion, ParameterMap};

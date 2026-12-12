//! Topology layer of the rcad kernel: how vertices, edges and faces connect,
//! independent of which curves and surfaces they lie on.
//!
//! A [`Body`] owns every entity. Entities refer to each other by [`Handle`].

mod arena;
mod body;
mod entities;
mod error;
mod handle;

pub use arena::Arena;
pub use body::Body;
pub use entities::{Edge, Face, HalfEdge, Loop, LoopBoundary, Shell, Vertex};
pub use error::TopologyError;
pub use handle::Handle;

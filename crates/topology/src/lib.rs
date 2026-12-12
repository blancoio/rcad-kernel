//! Topology layer of the rcad kernel: how vertices, edges and faces connect,
//! independent of which curves and surfaces they lie on.
//!
//! A [`Body`] owns every entity. Entities refer to each other by [`Handle`];
//! anything that outlives a rebuild refers to them by [`StableId`].

mod arena;
mod body;
mod entities;
mod error;
mod handle;
mod stable_id;
mod store;

pub use arena::Arena;
pub use body::Body;
pub use entities::{Edge, Face, HalfEdge, Loop, LoopBoundary, Shell, Vertex};
pub use error::TopologyError;
pub use handle::Handle;
pub use stable_id::{IdSource, StableId};
pub use store::Entities;

use std::fmt;

/// Error returned by fallible operations in the `topology` crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopologyError {
    /// A handle's entity has been removed, or was never in this arena.
    StaleHandle,
    /// An arena has no slot left to give out.
    ArenaFull,
    /// An ID's entity has been removed, or was never in this store.
    UnknownId,
    /// An ID source has given out every ID.
    IdsExhausted,
    /// The operation needs a loop that is a lone vertex, and this one has
    /// edges.
    LoopHasEdges,
    /// The operation would remove a vertex that other edges still use.
    VertexHasOtherEdges,
    /// The operation would remove a shell that has more than one loop.
    ShellHasOtherLoops,
}

impl fmt::Display for TopologyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleHandle => write!(f, "handle does not refer to a live entity"),
            Self::ArenaFull => write!(f, "arena has no free slots left"),
            Self::UnknownId => write!(f, "ID does not refer to a live entity"),
            Self::IdsExhausted => write!(f, "no stable IDs left"),
            Self::LoopHasEdges => write!(f, "loop has edges, expected a lone vertex"),
            Self::VertexHasOtherEdges => write!(f, "vertex is used by other edges"),
            Self::ShellHasOtherLoops => write!(f, "shell has other loops"),
        }
    }
}

impl std::error::Error for TopologyError {}

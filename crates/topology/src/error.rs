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
}

impl fmt::Display for TopologyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleHandle => write!(f, "handle does not refer to a live entity"),
            Self::ArenaFull => write!(f, "arena has no free slots left"),
            Self::UnknownId => write!(f, "ID does not refer to a live entity"),
            Self::IdsExhausted => write!(f, "no stable IDs left"),
        }
    }
}

impl std::error::Error for TopologyError {}

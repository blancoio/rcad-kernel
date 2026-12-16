use crate::TopologyError;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The permanent identity of one entity, for anything that must remember it
/// across a rebuild. For traversal, use a [`Handle`](crate::Handle).
///
/// Assigned when the entity is created, and never changed or given to another
/// entity, even after this one is removed. The one exception to "never
/// changed" is [`Body::renew_id`](crate::Body::renew_id), which retires the ID
/// for good and gives the entity a new one, as for a piece left by a split.
/// One type serves every kind of entity, because no two entities share an ID
/// whatever their kinds.
///
/// IDs are ordered by when they were given out, by one source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct StableId(pub(crate) NonZeroU64);

impl StableId {
    /// The number behind the ID, for writing it into a file. The first ID a
    /// source gives out is 1. Two IDs from one source compare as their
    /// numbers do.
    pub fn get(self) -> u64 {
        self.0.get()
    }

    /// The ID with the number `n`, as [`get`](Self::get) gives it, or `None`
    /// for 0. For reading IDs back from a file: an ID made this way is only
    /// unique if the caller makes sure of it, as
    /// [`Body::from_record`](crate::Body::from_record) does.
    pub fn new(n: u64) -> Option<Self> {
        NonZeroU64::new(n).map(Self)
    }
}

/// Where new [`StableId`]s come from.
///
/// Clones share one sequence. Every body of a model must be given a clone of
/// the same source, so that entities can later move between those bodies and
/// keep their IDs. IDs from unrelated sources may be equal.
#[derive(Debug, Clone, Default)]
pub struct IdSource {
    last: Arc<AtomicU64>,
}

impl IdSource {
    /// A source unrelated to any other.
    pub fn new() -> Self {
        Self::default()
    }

    /// A source about to run out.
    #[cfg(test)]
    pub(crate) fn with_remaining(remaining: u64) -> Self {
        Self {
            last: Arc::new(AtomicU64::new(u64::MAX - remaining)),
        }
    }

    /// The last ID given out, if any. Every ID this source has given out is at
    /// most this one, so an ID above it cannot clash with them.
    pub fn last(&self) -> Option<StableId> {
        NonZeroU64::new(self.last.load(Ordering::Relaxed)).map(StableId)
    }

    /// Makes sure no ID up to and including `id` is given out from now on.
    pub(crate) fn skip_past(&self, id: StableId) {
        self.last.fetch_max(id.0.get(), Ordering::Relaxed);
    }

    /// Whether the two sources are clones of one, and so share a sequence.
    pub(crate) fn same_sequence(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.last, &other.last)
    }

    /// Takes the next `count` IDs at once and returns the last one given out
    /// before them. Fails with [`TopologyError::IdsExhausted`], taking none,
    /// if fewer are left.
    pub(crate) fn take(&self, count: u64) -> Result<u64, TopologyError> {
        let mut last = self.last.load(Ordering::Relaxed);
        loop {
            let end = last.checked_add(count).ok_or(TopologyError::IdsExhausted)?;
            match self
                .last
                .compare_exchange_weak(last, end, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => return Ok(last),
                Err(current) => last = current,
            }
        }
    }

    /// A new ID, after every one this source has given out.
    ///
    /// Fails with [`TopologyError::IdsExhausted`] rather than start again.
    pub fn next_id(&self) -> Result<StableId, TopologyError> {
        // Relaxed, because only the uniqueness of the number matters, not its
        // order relative to other memory.
        let mut last = self.last.load(Ordering::Relaxed);
        loop {
            let next = last
                .checked_add(1)
                .and_then(NonZeroU64::new)
                .ok_or(TopologyError::IdsExhausted)?;
            match self.last.compare_exchange_weak(
                last,
                next.get(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(StableId(next)),
                // Another thread took that number first.
                Err(current) => last = current,
            }
        }
    }
}

// Inline because no caller could use up the IDs through the public API.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Entities;

    #[test]
    fn ids_run_out_rather_than_repeat() {
        let source = IdSource::with_remaining(1);
        let mut entities = Entities::new(source.clone());
        let last = entities.insert("last").unwrap();
        assert_eq!(entities.id(last), Ok(StableId(NonZeroU64::MAX)));

        // A failed insertion changes nothing, however often it is tried.
        let next = entities.next_handle();
        for _ in 0..2 {
            assert_eq!(entities.insert("no"), Err(TopologyError::IdsExhausted));
            assert_eq!(source.next_id(), Err(TopologyError::IdsExhausted));
        }
        assert_eq!(entities.len(), 1);
        assert_eq!(entities.next_handle(), next);
        assert_eq!(entities.handle(StableId(NonZeroU64::MAX)), Ok(last));
    }
}

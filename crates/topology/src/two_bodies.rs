//! Putting two bodies into one, and giving an entity a new ID.

use crate::{Body, Entity, IdSource, StableId, TopologyError};

/// Which new ID each entity of a copied body was given.
pub struct IdMap {
    pairs: Vec<(StableId, StableId)>,
}

impl IdMap {
    pub fn get(&self, old: StableId) -> Option<StableId> {
        self.pairs
            .binary_search_by_key(&old, |&(from, _)| from)
            .ok()
            .map(|index| self.pairs[index].1)
    }

    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (StableId, StableId)> + '_ {
        self.pairs.iter().copied()
    }
}

impl Body {
    pub fn copy_from(&mut self, _source: &Body) -> Result<(), TopologyError> {
        Err(TopologyError::StaleHandle)
    }

    pub fn copy_from_with_new_ids(&mut self, _source: &Body) -> Result<IdMap, TopologyError> {
        Err(TopologyError::StaleHandle)
    }

    pub fn duplicate(&self) -> Body {
        Body::new(IdSource::new())
    }

    pub fn renew_id(&mut self, _entity: Entity) -> Result<StableId, TopologyError> {
        Err(TopologyError::StaleHandle)
    }
}

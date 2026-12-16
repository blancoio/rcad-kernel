use crate::{Handle, TopologyError};
use std::num::NonZeroU32;

/// Storage for entities of one type, referenced by [`Handle`].
///
/// Slots are reused. Each reuse has a new generation, so a handle to a
/// removed entity fails instead of reaching the slot's next occupant.
#[derive(Debug)]
pub struct Arena<T> {
    slots: Vec<Option<Occupant<T>>>,
    /// The handle each reusable slot will give its next occupant.
    free: Vec<Handle<T>>,
    len: usize,
}

#[derive(Debug, Clone)]
struct Occupant<T> {
    generation: NonZeroU32,
    value: T,
}

impl<T> Arena<T> {
    pub const fn new() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            len: 0,
        }
    }

    /// The number of live entities.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Fails with [`TopologyError::StaleHandle`] if the entity is gone.
    pub fn get(&self, handle: Handle<T>) -> Result<&T, TopologyError> {
        match self.slots.get(handle.index as usize) {
            Some(Some(occupant)) if occupant.generation == handle.generation => Ok(&occupant.value),
            _ => Err(TopologyError::StaleHandle),
        }
    }

    /// Fails with [`TopologyError::StaleHandle`] if the entity is gone.
    pub fn get_mut(&mut self, handle: Handle<T>) -> Result<&mut T, TopologyError> {
        match self.slots.get_mut(handle.index as usize) {
            Some(Some(occupant)) if occupant.generation == handle.generation => {
                Ok(&mut occupant.value)
            }
            _ => Err(TopologyError::StaleHandle),
        }
    }

    /// The handle the next [`insert`](Self::insert) will return.
    ///
    /// Lets entities that refer to each other be inserted one at a time.
    ///
    /// Fails with [`TopologyError::ArenaFull`] if that insert would.
    pub fn next_handle(&self) -> Result<Handle<T>, TopologyError> {
        match self.free.last() {
            Some(&handle) => Ok(handle),
            None => Ok(Handle::new(new_index(self.slots.len())?, NonZeroU32::MIN)),
        }
    }

    /// The handles the next `count` inserts will return, in order.
    ///
    /// Fails with [`TopologyError::ArenaFull`] if they would not all fit.
    pub(crate) fn upcoming_handles(&self, count: usize) -> Result<Vec<Handle<T>>, TopologyError> {
        let reused = self.free.iter().rev().take(count).copied();
        let added = count.saturating_sub(self.free.len());
        let fresh = (0..added)
            .map(|k| {
                Ok(Handle::new(
                    new_index(self.slots.len() + k)?,
                    NonZeroU32::MIN,
                ))
            })
            .collect::<Result<Vec<_>, TopologyError>>()?;
        Ok(reused.chain(fresh).collect())
    }

    /// The same slots, generations and free list, with each entity cloned.
    pub(crate) fn duplicate(&self) -> Self
    where
        T: Clone,
    {
        Self {
            slots: self.slots.clone(),
            free: self.free.clone(),
            len: self.len,
        }
    }

    /// Fails with [`TopologyError::ArenaFull`] once every index is in use.
    pub fn insert(&mut self, value: T) -> Result<Handle<T>, TopologyError> {
        let handle = self.next_handle()?;
        let occupant = Some(Occupant {
            generation: handle.generation,
            value,
        });
        if self.free.pop().is_some() {
            self.slots[handle.index as usize] = occupant;
        } else {
            self.slots.push(occupant);
        }
        self.len += 1;
        Ok(handle)
    }

    /// Takes the entity out, making every handle to it stale.
    ///
    /// Fails with [`TopologyError::StaleHandle`] if it is already gone.
    pub fn remove(&mut self, handle: Handle<T>) -> Result<T, TopologyError> {
        self.get(handle)?;
        let occupant = self.slots[handle.index as usize]
            .take()
            .ok_or(TopologyError::StaleHandle)?;
        // A slot out of generations is never reused. Wrapping round would
        // make its oldest handles valid again.
        if let Some(next) = handle.generation.checked_add(1) {
            self.free.push(Handle::new(handle.index, next));
        }
        self.len -= 1;
        Ok(occupant.value)
    }

    /// Every live entity, in no meaningful order.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)> {
        (0..=u32::MAX).zip(&self.slots).filter_map(|(index, slot)| {
            let occupant = slot.as_ref()?;
            Some((Handle::new(index, occupant.generation), &occupant.value))
        })
    }
}

// Written out because deriving it would require `T: Default`.
impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// The index of a slot added after `slot_count` others.
fn new_index(slot_count: usize) -> Result<u32, TopologyError> {
    u32::try_from(slot_count).map_err(|_| TopologyError::ArenaFull)
}

// Only for limits that take billions of operations to reach through the
// public API.
#[cfg(test)]
mod tests {
    use super::*;

    /// An arena whose only slot holds "old" at `generation`.
    fn arena_at(generation: NonZeroU32) -> (Arena<&'static str>, Handle<&'static str>) {
        let mut arena = Arena::new();
        arena.insert("old").unwrap();
        arena.slots[0].as_mut().unwrap().generation = generation;
        (arena, Handle::new(0, generation))
    }

    #[test]
    fn slot_is_reused_up_to_the_last_generation() {
        let before_last = NonZeroU32::new(u32::MAX - 1).unwrap();
        let (mut arena, old) = arena_at(before_last);
        arena.remove(old).unwrap();
        let last = arena.insert("last").unwrap();
        assert_eq!(last, Handle::new(0, NonZeroU32::MAX));
        assert_eq!(arena.get(last), Ok(&"last"));
        assert_eq!(arena.get(old), Err(TopologyError::StaleHandle));
    }

    #[test]
    fn slot_is_retired_after_the_last_generation() {
        let (mut arena, last) = arena_at(NonZeroU32::MAX);
        assert_eq!(arena.remove(last), Ok("old"));
        assert!(arena.is_empty());

        let next = arena.insert("new").unwrap();
        assert_eq!(next, Handle::new(1, NonZeroU32::MIN));
        let first = Handle::new(0, NonZeroU32::MIN);
        for stale in [first, last] {
            assert_eq!(arena.get(stale), Err(TopologyError::StaleHandle));
            assert_eq!(arena.remove(stale), Err(TopologyError::StaleHandle));
        }
        assert_eq!(arena.len(), 1);
        assert_eq!(arena.iter().collect::<Vec<_>>(), [(next, &"new")]);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn indices_run_out_rather_than_wrap() {
        let max = u32::MAX as usize;
        assert_eq!(new_index(max - 1), Ok(u32::MAX - 1));
        assert_eq!(new_index(max), Ok(u32::MAX));
        assert_eq!(new_index(max + 1), Err(TopologyError::ArenaFull));
    }
}

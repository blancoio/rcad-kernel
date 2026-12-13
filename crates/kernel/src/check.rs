use crate::{EntityRef, Entry, Fate, Kind, Report};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use topology::{Body, StableId};

/// The faces, edges and vertices of one body, by ID.
///
/// An operation consumes its operands, so take their inventories before it
/// starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    vertices: BTreeSet<StableId>,
    edges: BTreeSet<StableId>,
    faces: BTreeSet<StableId>,
}

impl Inventory {
    /// An empty inventory.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every live vertex, edge and face of `body`.
    pub fn of(body: &Body) -> Self {
        let mut inventory = Self::new();
        for (handle, _) in body.vertices().iter() {
            if let Ok(id) = body.vertices().id(handle) {
                inventory.vertices.insert(id);
            }
        }
        for (handle, _) in body.edges().iter() {
            if let Ok(id) = body.edges().id(handle) {
                inventory.edges.insert(id);
            }
        }
        for (handle, _) in body.faces().iter() {
            if let Ok(id) = body.faces().id(handle) {
                inventory.faces.insert(id);
            }
        }
        inventory
    }

    /// Adds an entity. Returns `false` if it was there.
    pub fn insert(&mut self, entity: EntityRef) -> bool {
        self.set_mut(entity.kind).insert(entity.id)
    }

    pub fn contains(&self, entity: EntityRef) -> bool {
        self.set(entity.kind).contains(&entity.id)
    }

    /// How many entities of this kind.
    pub fn count(&self, kind: Kind) -> usize {
        self.set(kind).len()
    }

    /// Every entity: vertices, then edges, then faces, each by ID.
    pub fn iter(&self) -> impl Iterator<Item = EntityRef> + '_ {
        let of = |kind: Kind| self.set(kind).iter().map(move |&id| EntityRef { kind, id });
        of(Kind::Vertex).chain(of(Kind::Edge)).chain(of(Kind::Face))
    }

    fn set(&self, kind: Kind) -> &BTreeSet<StableId> {
        match kind {
            Kind::Vertex => &self.vertices,
            Kind::Edge => &self.edges,
            Kind::Face => &self.faces,
        }
    }

    fn set_mut(&mut self, kind: Kind) -> &mut BTreeSet<StableId> {
        match kind {
            Kind::Vertex => &mut self.vertices,
            Kind::Edge => &mut self.edges,
            Kind::Face => &mut self.faces,
        }
    }
}

/// Why a report is not a full and consistent account. See [`Report::check`].
///
/// The first fault found is returned; the order is given there.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReportError {
    /// An ID is in two operands, or in one operand under two kinds.
    SharedOperandId { entity: EntityRef },
    /// An entity of the result has no entry.
    MissingEntry { entity: EntityRef },
    /// An entry for something that is not in the result, or not of that kind.
    EntryForUnknown { entity: EntityRef },
    /// `Kept` or `Moved`, but no operand entity has this ID and kind.
    NotAnOperand { entity: EntityRef },
    /// `Piece`, `Merged` or `Made` with an ID that an operand has, for an
    /// entity of any kind.
    NewEntityReusesId { entity: EntityRef },
    /// Names something that is not an operand entity.
    UnknownSource {
        entity: EntityRef,
        source: EntityRef,
    },
    /// A `Piece` or `Merged` source of another kind than the entity.
    WrongSourceKind {
        entity: EntityRef,
        source: EntityRef,
    },
    /// A merge needs two or more.
    TooFewMerged { entity: EntityRef, count: usize },
    /// A request index at or above the request's length.
    RequestOutOfRange {
        entity: EntityRef,
        index: usize,
        count: usize,
    },
    /// Marked removed, but no operand entity has this ID and kind.
    RemovedNotOperand { entity: EntityRef },
    /// An operand entity with more than one fate. These are the first two, in
    /// the order of [`Fate`].
    MixedFates {
        entity: EntityRef,
        first: Fate,
        second: Fate,
    },
    /// An operand entity with no fate.
    NoFate { entity: EntityRef },
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SharedOperandId { entity } => {
                write!(
                    f,
                    "{} is in more than one operand, or twice in one",
                    name(entity)
                )
            }
            Self::MissingEntry { entity } => {
                write!(
                    f,
                    "{} is in the result but the report has no entry for it",
                    name(entity)
                )
            }
            Self::EntryForUnknown { entity } => {
                write!(
                    f,
                    "the report has an entry for {}, which is not in the result",
                    name(entity)
                )
            }
            Self::NotAnOperand { entity } => {
                write!(
                    f,
                    "{} is kept or moved, but no operand has it",
                    name(entity)
                )
            }
            Self::NewEntityReusesId { entity } => {
                write!(
                    f,
                    "{} is new but has the ID of an operand entity",
                    name(entity)
                )
            }
            Self::UnknownSource { entity, source } => {
                write!(
                    f,
                    "{} comes from {}, which is not in any operand",
                    name(entity),
                    name(source)
                )
            }
            Self::WrongSourceKind { entity, source } => {
                write!(
                    f,
                    "{} comes from {}, which is of another kind",
                    name(entity),
                    name(source)
                )
            }
            Self::TooFewMerged { entity, count } => {
                write!(
                    f,
                    "{} is merged from {count} entities, but a merge needs two or more",
                    name(entity)
                )
            }
            Self::RequestOutOfRange {
                entity,
                index,
                count,
            } => {
                write!(
                    f,
                    "{} is made from request entry {index}, but the request has {count}",
                    name(entity)
                )
            }
            Self::RemovedNotOperand { entity } => {
                write!(
                    f,
                    "{} is marked removed, but no operand has it",
                    name(entity)
                )
            }
            Self::MixedFates {
                entity,
                first,
                second,
            } => {
                write!(
                    f,
                    "{} has two fates, {first:?} and {second:?}",
                    name(entity)
                )
            }
            Self::NoFate { entity } => {
                write!(
                    f,
                    "{} is in an operand but the report says nothing of it",
                    name(entity)
                )
            }
        }
    }
}

impl std::error::Error for ReportError {}

/// An entity as 'face 31', for messages.
pub(crate) fn name(entity: &EntityRef) -> String {
    let kind = match entity.kind {
        Kind::Vertex => "vertex",
        Kind::Edge => "edge",
        Kind::Face => "face",
    };
    format!("{kind} {}", entity.id.get())
}

impl<R> Report<R> {
    /// Checks that this is the full account of an operation from `operands`
    /// to `result`: every entity of the result has an entry, every ID named
    /// exists, and every operand entity has exactly one fate.
    ///
    /// `request_count` is the length of the operation's request, and every
    /// request index must be below it. An empty result is valid, and so are no
    /// operands. The IDs in `result` are taken to be unique, as they are in a
    /// body: one ID under two kinds is not noticed there.
    ///
    /// Returns the first fault. Entities are visited by kind (vertex, edge,
    /// face) and then ID, so the answer does not vary. In order:
    ///
    /// 1. for each entity of each operand: `SharedOperandId`
    /// 2. for each entity of the result: `MissingEntry`
    /// 3. for each entry: `EntryForUnknown`
    /// 4. for each entry: `NotAnOperand` or `NewEntityReusesId`; for each
    ///    source `UnknownSource`, then `WrongSourceKind`; `TooFewMerged`;
    ///    `RequestOutOfRange`
    /// 5. for each entity marked removed: `RemovedNotOperand`
    /// 6. for each entity of each operand: `MixedFates` or `NoFate`
    pub fn check(
        &self,
        operands: &[Inventory],
        result: &Inventory,
        request_count: usize,
    ) -> Result<(), ReportError> {
        self.check_with(operands, result, Some(request_count))
    }

    /// The body of [`check`](Self::check). `None` skips the request indices.
    pub(crate) fn check_with(
        &self,
        operands: &[Inventory],
        result: &Inventory,
        request_count: Option<usize>,
    ) -> Result<(), ReportError> {
        // Step 1: the kind of every operand ID.
        let mut kinds: BTreeMap<StableId, Kind> = BTreeMap::new();
        for operand in operands {
            for entity in operand.iter() {
                if kinds.insert(entity.id, entity.kind).is_some() {
                    return Err(ReportError::SharedOperandId { entity });
                }
            }
        }
        let is_operand = |entity: &EntityRef| kinds.get(&entity.id) == Some(&entity.kind);

        // Steps 2 and 3.
        for entity in result.iter() {
            if self.entry(entity).is_none() {
                return Err(ReportError::MissingEntry { entity });
            }
        }
        for (entity, _) in self.entries() {
            if !result.contains(entity) {
                return Err(ReportError::EntryForUnknown { entity });
            }
        }

        // Step 4.
        for (entity, entry) in self.entries() {
            if matches!(entry, Entry::Kept | Entry::Moved) {
                if !is_operand(&entity) {
                    return Err(ReportError::NotAnOperand { entity });
                }
                continue;
            }
            if kinds.contains_key(&entity.id) {
                return Err(ReportError::NewEntityReusesId { entity });
            }
            match entry {
                Entry::Kept | Entry::Moved => {}
                Entry::Piece(source) => check_source(entity, *source, &is_operand)?,
                Entry::Merged(sources) => {
                    for source in sources {
                        check_source(entity, *source, &is_operand)?;
                    }
                    if sources.len() < 2 {
                        return Err(ReportError::TooFewMerged {
                            entity,
                            count: sources.len(),
                        });
                    }
                }
                Entry::Made { from, request, .. } => {
                    for source in from {
                        if !is_operand(source) {
                            return Err(ReportError::UnknownSource {
                                entity,
                                source: *source,
                            });
                        }
                    }
                    if let Some(count) = request_count {
                        for &index in request {
                            if index >= count {
                                return Err(ReportError::RequestOutOfRange {
                                    entity,
                                    index,
                                    count,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Step 5.
        for entity in self.removed() {
            if !is_operand(&entity) {
                return Err(ReportError::RemovedNotOperand { entity });
            }
        }

        // Step 6.
        let fates = self.fates();
        for operand in operands {
            for entity in operand.iter() {
                let mut own = fates.get(&entity).into_iter().flatten().copied();
                match (own.next(), own.next()) {
                    (None, _) => return Err(ReportError::NoFate { entity }),
                    (Some(first), Some(second)) => {
                        return Err(ReportError::MixedFates {
                            entity,
                            first,
                            second,
                        });
                    }
                    (Some(_), None) => {}
                }
            }
        }
        Ok(())
    }
}

/// A source of a piece or a merge: an operand entity of the same kind.
fn check_source(
    entity: EntityRef,
    source: EntityRef,
    is_operand: &impl Fn(&EntityRef) -> bool,
) -> Result<(), ReportError> {
    if !is_operand(&source) {
        return Err(ReportError::UnknownSource { entity, source });
    }
    if source.kind != entity.kind {
        return Err(ReportError::WrongSourceKind { entity, source });
    }
    Ok(())
}

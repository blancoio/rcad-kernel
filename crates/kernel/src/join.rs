use crate::check::name;
use crate::{EntityRef, Entry, Inventory, Report, ReportError};
use std::collections::BTreeSet;
use std::fmt;

/// Why two reports could not be joined. See [`Report::join`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum JoinError {
    /// The first report contradicts itself.
    First(ReportError),
    /// The second report is not a full account of what the first step left.
    /// An ID that the first report gives to two kinds is found here too, as
    /// `SharedOperandId`.
    Second(ReportError),
    /// `entity` is merged from `source`, which the first step made. The answer
    /// would need a role that only the operation knows.
    MergedFromMade {
        entity: EntityRef,
        source: EntityRef,
    },
}

impl fmt::Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::First(error) => write!(f, "the first report is not valid: {error}"),
            Self::Second(error) => write!(f, "the second report is not valid: {error}"),
            Self::MergedFromMade { entity, source } => write!(
                f,
                "{} is merged from {}, which the first step made, so its role is not known",
                name(entity),
                name(source)
            ),
        }
    }
}

impl std::error::Error for JoinError {}

impl<R: Clone> Report<R> {
    /// One report for two steps: `first` from the operands to a body between,
    /// and `second` from that body to the result.
    ///
    /// The first report must cover everything the second step starts from. If
    /// a step makes a tool and the next one cuts a body with it, add the body
    /// to the first report as `Kept`. Roles and request indices must mean the
    /// same in both; [`map_roles`](Self::map_roles) converts roles.
    ///
    /// Each source is replaced by the operand entities it came from:
    /// - a piece of a piece is a piece of the first entity, and so are two
    ///   pieces of one entity that were merged again;
    /// - a piece of a merged entity is merged from the same ones;
    /// - an entity that the first step made and the second kept, moved or
    ///   split is still made, with the same role and sources;
    /// - one made from a made entity takes that one's sources and request
    ///   indices as well as its own;
    /// - an operand entity with nothing left in the result is removed.
    ///
    /// Both reports are checked as [`check`](Self::check) does, as far as they
    /// can be without the bodies. The operands are taken to be the entities
    /// the first report gives a fate, so one that it names only as a source
    /// of a `Made` entry fails as `First(UnknownSource)`. Not noticed are an
    /// operand entity that the first report forgot entirely, a request index
    /// out of range, and a new entity of
    /// the second step with the ID of an operand entity that the first step
    /// dropped. So check the answer against the operands and the result.
    ///
    /// Faults of the first report come before those of the second, and
    /// [`JoinError::MergedFromMade`] is last, for the first such entity and
    /// its first such source. An operation that merges something it made
    /// should say `Made` instead, with a role, and mark the sources removed.
    pub fn join(first: &Report<R>, second: &Report<R>) -> Result<Report<R>, JoinError> {
        let first_fates = first.fates();
        let mut a = Inventory::new();
        for &entity in first_fates.keys() {
            a.insert(entity);
        }
        let b = keys(first);
        let c = keys(second);
        first
            .check_with(std::slice::from_ref(&a), &b, None)
            .map_err(JoinError::First)?;
        second
            .check_with(std::slice::from_ref(&b), &c, None)
            .map_err(JoinError::Second)?;

        let mut joined = Report::new();
        for (entity, entry) in second.entries() {
            let entry = match entry {
                Entry::Kept => first_entry(first, entity, entity)?.clone(),
                Entry::Moved => match first_entry(first, entity, entity)? {
                    Entry::Kept => Entry::Moved,
                    other => other.clone(),
                },
                Entry::Piece(source) => match first_entry(first, entity, *source)? {
                    made @ Entry::Made { .. } => made.clone(),
                    _ => of_roots(roots(first, entity, [*source])?),
                },
                Entry::Merged(sources) => {
                    let made = sources
                        .iter()
                        .find(|s| matches!(first.entry(**s), Some(Entry::Made { .. })));
                    if let Some(&source) = made {
                        return Err(JoinError::MergedFromMade { entity, source });
                    }
                    of_roots(roots(first, entity, sources.iter().copied())?)
                }
                Entry::Made {
                    role,
                    from,
                    request,
                } => {
                    let mut request = request.clone();
                    for source in from {
                        if let Some(Entry::Made { request: more, .. }) = first.entry(*source) {
                            request.extend(more.iter().copied());
                        }
                    }
                    Entry::Made {
                        role: role.clone(),
                        from: roots(first, entity, from.iter().copied())?,
                        request,
                    }
                }
            };
            joined.set(entity, entry);
        }

        let kept = joined.fates();
        for &entity in first_fates.keys() {
            if !kept.contains_key(&entity) {
                joined.mark_removed(entity);
            }
        }
        Ok(joined)
    }
}

/// The entities that have an entry in `report`, as an inventory.
fn keys<R>(report: &Report<R>) -> Inventory {
    let mut inventory = Inventory::new();
    for (entity, _) in report.entries() {
        inventory.insert(entity);
    }
    inventory
}

/// The entry of `source` in the first report. A report that passed its check
/// always has it; if not, it is the fault the check would have found.
fn first_entry<R>(
    first: &Report<R>,
    entity: EntityRef,
    source: EntityRef,
) -> Result<&Entry<R>, JoinError> {
    first
        .entry(source)
        .ok_or(JoinError::Second(if source == entity {
            ReportError::NotAnOperand { entity }
        } else {
            ReportError::UnknownSource { entity, source }
        }))
}

/// The operand entities that the middle entities `sources` came from.
fn roots<R>(
    first: &Report<R>,
    entity: EntityRef,
    sources: impl IntoIterator<Item = EntityRef>,
) -> Result<BTreeSet<EntityRef>, JoinError> {
    let mut all = BTreeSet::new();
    for source in sources {
        match first_entry(first, entity, source)? {
            Entry::Kept | Entry::Moved => {
                all.insert(source);
            }
            Entry::Piece(root) => {
                all.insert(*root);
            }
            Entry::Merged(roots) => all.extend(roots.iter().copied()),
            Entry::Made { from, .. } => all.extend(from.iter().copied()),
        }
    }
    Ok(all)
}

/// One root is a piece of it, more are a merge.
fn of_roots<R>(roots: BTreeSet<EntityRef>) -> Entry<R> {
    let mut iter = roots.iter();
    match (iter.next(), iter.next()) {
        (Some(&only), None) => Entry::Piece(only),
        _ => Entry::Merged(roots),
    }
}

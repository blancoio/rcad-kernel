//! Saving a [`Body`] as plain data, and loading it back.
//!
//! Entities refer to each other by [`StableId`], since handles do not outlive
//! the body. Geometry is saved as the records of the `records` crate.
//!
//! With the `serde` feature, a record can be written as JSON. That format is
//! for debugging and tests only: it carries no promise that a later version
//! of this crate can read it.

use crate::entities::HalfEdgeSide;
use crate::{
    Body, Edge, Entities, Face, HalfEdge, Handle, IdSource, Loop, LoopBoundary, Shell, StableId,
    TopologyError, ValidationError, Vertex,
};
use geometry::{GeometryError, Point3};
use numeric::Tolerance;
use records::{Curve2Record, CurveRecord, SurfaceRecord};
use std::collections::HashSet;
use std::fmt;
use std::num::NonZeroU32;

/// A whole body as plain data. Each list is in order of ID.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BodyRecord {
    /// The last ID the body's source had given out. Loading carries on after
    /// it, so that an ID removed before saving is not given out again.
    pub last_id: Option<StableId>,
    pub vertices: Vec<VertexRecord>,
    pub halfedges: Vec<HalfEdgeRecord>,
    pub edges: Vec<EdgeRecord>,
    pub loops: Vec<LoopRecord>,
    pub faces: Vec<FaceRecord>,
    pub shells: Vec<ShellRecord>,
}

/// A saved [`Vertex`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VertexRecord {
    pub id: StableId,
    pub position: Point3,
    pub outgoing: Option<StableId>,
}

/// A saved [`HalfEdge`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HalfEdgeRecord {
    pub id: StableId,
    pub origin: StableId,
    pub twin: StableId,
    pub next: StableId,
    pub prev: StableId,
    pub edge: StableId,
    pub parent_loop: StableId,
    pub pcurve: Curve2Record,
}

/// A saved [`Edge`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EdgeRecord {
    pub id: StableId,
    pub halfedge: StableId,
    pub curve: CurveRecord,
}

/// A saved [`Loop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LoopRecord {
    pub id: StableId,
    pub face: StableId,
    pub boundary: BoundaryRecord,
}

/// A saved [`LoopBoundary`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum BoundaryRecord {
    Vertex(StableId),
    HalfEdges(StableId),
}

/// A saved [`Face`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FaceRecord {
    pub id: StableId,
    pub shell: StableId,
    pub outer: StableId,
    pub inner: Vec<StableId>,
    pub surface: SurfaceRecord,
    /// Left out of JSON when `true`, and `true` when left out, so that files
    /// written before faces had a sense still load, and say the same.
    #[cfg_attr(
        feature = "serde",
        serde(default = "same_sense_default", skip_serializing_if = "is_true")
    )]
    pub same_sense: bool,
}

#[cfg(feature = "serde")]
fn same_sense_default() -> bool {
    true
}

#[cfg(feature = "serde")]
fn is_true(value: &bool) -> bool {
    *value
}

/// A saved [`Shell`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShellRecord {
    pub id: StableId,
    pub faces: Vec<StableId>,
}

/// Why [`Body::from_record`] refused a record.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum LoadError {
    /// Two entities, of the same kind or not, have this ID.
    DuplicateId(StableId),
    /// A link names this ID, and no entity of the kind it needs has it.
    UnknownId(StableId),
    /// A curve or surface record was refused by its constructor.
    Geometry(GeometryError),
    /// The body has no room for the record's entities.
    Topology(TopologyError),
    /// The entities link up into a body that does not pass
    /// [`validate_structure`](Body::validate_structure).
    Invalid(ValidationError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId(id) => write!(f, "two entities have ID {id:?}"),
            Self::UnknownId(id) => write!(f, "no entity of the right kind has ID {id:?}"),
            Self::Geometry(error) => write!(f, "geometry: {error}"),
            Self::Topology(error) => write!(f, "topology: {error}"),
            Self::Invalid(error) => write!(f, "invalid body: {error}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<GeometryError> for LoadError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

impl From<TopologyError> for LoadError {
    fn from(error: TopologyError) -> Self {
        Self::Topology(error)
    }
}

/// The records of every entity in `entities`, in order of ID.
fn records<T, R>(
    entities: &Entities<T>,
    record: impl Fn(StableId, &T) -> Result<R, TopologyError>,
) -> Result<Vec<R>, TopologyError> {
    let mut records = entities
        .iter()
        .map(|(handle, value)| {
            let id = entities.id(handle)?;
            Ok((id, record(id, value)?))
        })
        .collect::<Result<Vec<_>, TopologyError>>()?;
    records.sort_by_key(|&(id, _)| id);
    Ok(records.into_iter().map(|(_, record)| record).collect())
}

/// A handle to stand in for a link until the second pass of loading sets it.
fn unlinked<T>() -> Handle<T> {
    Handle::new(u32::MAX, NonZeroU32::MIN)
}

/// The handle of the entity with `id`, or why there is none.
fn find<T>(entities: &Entities<T>, id: StableId) -> Result<Handle<T>, LoadError> {
    entities.handle(id).map_err(|_| LoadError::UnknownId(id))
}

impl Body {
    /// The body as plain data, from which [`from_record`](Self::from_record)
    /// rebuilds it.
    ///
    /// Fails with [`TopologyError::NoGeometryRecord`] if a curve or surface
    /// is of a kind the `geometry` crate cannot rebuild, with
    /// [`TopologyError::StaleHandle`] if a link is dangling, or with
    /// [`TopologyError::FreeHalfEdge`] if a halfedge is free, which a record
    /// cannot hold yet.
    pub fn record(&self) -> Result<BodyRecord, TopologyError> {
        let no_record = TopologyError::NoGeometryRecord;
        Ok(BodyRecord {
            last_id: self.vertices.source().last(),
            vertices: records(&self.vertices, |id, vertex| {
                Ok(VertexRecord {
                    id,
                    position: vertex.position,
                    outgoing: vertex.outgoing.map(|h| self.halfedges.id(h)).transpose()?,
                })
            })?,
            halfedges: records(&self.halfedges, |id, halfedge| {
                let pcurve = halfedge.pcurve().ok_or(TopologyError::FreeHalfEdge)?;
                Ok(HalfEdgeRecord {
                    id,
                    origin: self.vertices.id(halfedge.origin)?,
                    twin: self.halfedges.id(halfedge.twin)?,
                    next: self.halfedges.id(halfedge.next)?,
                    prev: self.halfedges.id(halfedge.prev)?,
                    edge: self.edges.id(halfedge.edge)?,
                    parent_loop: self.loops.id(halfedge.require_loop()?)?,
                    pcurve: Curve2Record::of(pcurve).ok_or(no_record)?,
                })
            })?,
            edges: records(&self.edges, |id, edge| {
                Ok(EdgeRecord {
                    id,
                    halfedge: self.halfedges.id(edge.halfedge)?,
                    curve: CurveRecord::of(&*edge.curve).ok_or(no_record)?,
                })
            })?,
            loops: records(&self.loops, |id, bound| {
                Ok(LoopRecord {
                    id,
                    face: self.faces.id(bound.face)?,
                    boundary: match bound.boundary {
                        LoopBoundary::Vertex(h) => BoundaryRecord::Vertex(self.vertices.id(h)?),
                        LoopBoundary::HalfEdges(h) => {
                            BoundaryRecord::HalfEdges(self.halfedges.id(h)?)
                        }
                    },
                })
            })?,
            faces: records(&self.faces, |id, face| {
                Ok(FaceRecord {
                    id,
                    shell: self.shells.id(face.shell)?,
                    outer: self.loops.id(face.outer)?,
                    inner: face
                        .inner
                        .iter()
                        .map(|&h| self.loops.id(h))
                        .collect::<Result<_, _>>()?,
                    surface: SurfaceRecord::of(&*face.surface).ok_or(no_record)?,
                    same_sense: face.same_sense,
                })
            })?,
            shells: records(&self.shells, |id, shell| {
                Ok(ShellRecord {
                    id,
                    faces: shell
                        .faces
                        .iter()
                        .map(|&h| self.faces.id(h))
                        .collect::<Result<_, _>>()?,
                })
            })?,
        })
    }

    /// Rebuilds a body saved by [`record`](Self::record), with the same IDs.
    /// Geometry is rebuilt through its constructors with `tolerance`, and the
    /// result must pass [`validate_structure`](Self::validate_structure) with it.
    /// Winding is not checked: a record from before faces had a sense has
    /// every sense `true`, and should still load; call
    /// [`validate`](Self::validate) on a body that is finished.
    ///
    /// `ids` is advanced past every ID in the record, so it never gives one
    /// of them out again. It should be a new source, or one whose IDs cannot
    /// clash with the record's: loading does not know what else it gave out.
    ///
    /// Fails, leaving `ids` as it was, with a [`LoadError`] saying why.
    pub fn from_record(
        record: &BodyRecord,
        ids: IdSource,
        tolerance: Tolerance,
    ) -> Result<Body, LoadError> {
        let all = record
            .vertices
            .iter()
            .map(|r| r.id)
            .chain(record.halfedges.iter().map(|r| r.id))
            .chain(record.edges.iter().map(|r| r.id))
            .chain(record.loops.iter().map(|r| r.id))
            .chain(record.faces.iter().map(|r| r.id))
            .chain(record.shells.iter().map(|r| r.id));
        let mut seen = HashSet::new();
        for id in all {
            if !seen.insert(id) {
                return Err(LoadError::DuplicateId(id));
            }
        }

        // First every entity, with its geometry but no links, so that each
        // ID has a handle to link to.
        let mut body = Body::new(ids.clone());
        for r in &record.vertices {
            let vertex = Vertex {
                position: r.position,
                outgoing: None,
            };
            body.vertices.insert_with_id(vertex, r.id)?;
        }
        for r in &record.halfedges {
            let halfedge = HalfEdge {
                origin: unlinked(),
                twin: unlinked(),
                next: unlinked(),
                prev: unlinked(),
                edge: unlinked(),
                side: HalfEdgeSide::OnFace {
                    parent_loop: unlinked(),
                    pcurve: r.pcurve.build()?,
                },
            };
            body.halfedges.insert_with_id(halfedge, r.id)?;
        }
        for r in &record.edges {
            let edge = Edge {
                halfedge: unlinked(),
                curve: r.curve.build(tolerance)?,
            };
            body.edges.insert_with_id(edge, r.id)?;
        }
        for r in &record.loops {
            let bound = Loop {
                face: unlinked(),
                boundary: LoopBoundary::Vertex(unlinked()),
            };
            body.loops.insert_with_id(bound, r.id)?;
        }
        for r in &record.faces {
            let face = Face {
                shell: unlinked(),
                outer: unlinked(),
                inner: Vec::new(),
                surface: r.surface.build(tolerance)?,
                same_sense: r.same_sense,
            };
            body.faces.insert_with_id(face, r.id)?;
        }
        for r in &record.shells {
            let shell = Shell { faces: Vec::new() };
            body.shells.insert_with_id(shell, r.id)?;
        }

        // Then the links.
        for r in &record.vertices {
            let outgoing = match r.outgoing {
                Some(id) => Some(find(&body.halfedges, id)?),
                None => None,
            };
            let handle = find(&body.vertices, r.id)?;
            body.vertices.get_mut(handle)?.outgoing = outgoing;
        }
        for r in &record.halfedges {
            let origin = find(&body.vertices, r.origin)?;
            let twin = find(&body.halfedges, r.twin)?;
            let next = find(&body.halfedges, r.next)?;
            let prev = find(&body.halfedges, r.prev)?;
            let edge = find(&body.edges, r.edge)?;
            let parent_loop = find(&body.loops, r.parent_loop)?;
            let handle = find(&body.halfedges, r.id)?;
            let halfedge = body.halfedges.get_mut(handle)?;
            halfedge.origin = origin;
            halfedge.twin = twin;
            halfedge.next = next;
            halfedge.prev = prev;
            halfedge.edge = edge;
            halfedge.set_loop(parent_loop)?;
        }
        for r in &record.edges {
            let halfedge = find(&body.halfedges, r.halfedge)?;
            let handle = find(&body.edges, r.id)?;
            body.edges.get_mut(handle)?.halfedge = halfedge;
        }
        for r in &record.loops {
            let face = find(&body.faces, r.face)?;
            let boundary = match r.boundary {
                BoundaryRecord::Vertex(id) => LoopBoundary::Vertex(find(&body.vertices, id)?),
                BoundaryRecord::HalfEdges(id) => {
                    LoopBoundary::HalfEdges(find(&body.halfedges, id)?)
                }
            };
            let handle = find(&body.loops, r.id)?;
            let bound = body.loops.get_mut(handle)?;
            bound.face = face;
            bound.boundary = boundary;
        }
        for r in &record.faces {
            let shell = find(&body.shells, r.shell)?;
            let outer = find(&body.loops, r.outer)?;
            let inner = r
                .inner
                .iter()
                .map(|&id| find(&body.loops, id))
                .collect::<Result<_, _>>()?;
            let handle = find(&body.faces, r.id)?;
            let face = body.faces.get_mut(handle)?;
            face.shell = shell;
            face.outer = outer;
            face.inner = inner;
        }
        for r in &record.shells {
            let faces = r
                .faces
                .iter()
                .map(|&id| find(&body.faces, id))
                .collect::<Result<_, _>>()?;
            let handle = find(&body.shells, r.id)?;
            body.shells.get_mut(handle)?.faces = faces;
        }

        body.validate_structure(tolerance)
            .map_err(LoadError::Invalid)?;
        for id in seen.into_iter().chain(record.last_id) {
            ids.skip_past(id);
        }
        Ok(body)
    }
}

// Inline because the public API cannot make a free halfedge.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Corner;
    use crate::euler::tests::{plane, segment};

    #[test]
    fn a_body_with_a_free_halfedge_has_no_record() {
        let mut body = Body::new(IdSource::new());
        let start = Point3::new(0.0, 0.0, 0.0);
        let end = Point3::new(1.0, 0.0, 0.0);
        let outer = body.make_vertex_face_shell(start, plane()).unwrap();
        let made = body
            .make_edge_vertex(Corner::LoneVertex(outer), end, segment())
            .unwrap();
        assert!(body.record().is_ok());
        body.halfedges.get_mut(made).unwrap().side = HalfEdgeSide::Free;
        assert_eq!(body.record(), Err(TopologyError::FreeHalfEdge));
    }

    #[test]
    fn a_free_halfedge_is_reported_before_other_faults_on_it() {
        let mut body = Body::new(IdSource::new());
        let start = Point3::new(0.0, 0.0, 0.0);
        let end = Point3::new(1.0, 0.0, 0.0);
        let outer = body.make_vertex_face_shell(start, plane()).unwrap();
        let made = body
            .make_edge_vertex(Corner::LoneVertex(outer), end, segment())
            .unwrap();
        let halfedge = body.halfedges.get_mut(made).unwrap();
        halfedge.side = HalfEdgeSide::Free;
        let edge = halfedge.edge;
        body.edges.remove(edge).unwrap();
        assert_eq!(body.record(), Err(TopologyError::FreeHalfEdge));
    }
}

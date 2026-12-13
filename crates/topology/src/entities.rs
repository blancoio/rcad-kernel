//! The entity types. Their fields are visible only inside this crate, so that
//! Euler operators are the only code that can link them together.

use crate::Handle;
use geometry::{Curve, Curve2, Point3, Surface};
use std::sync::Arc;

/// A corner of the boundary.
pub struct Vertex {
    pub(crate) position: Point3,
    pub(crate) outgoing: Option<Handle<HalfEdge>>,
}

impl Vertex {
    pub fn position(&self) -> Point3 {
        self.position
    }

    /// One of the halfedges starting here. `None` only for a vertex with no
    /// edges yet, as in a body's first face.
    pub fn outgoing(&self) -> Option<Handle<HalfEdge>> {
        self.outgoing
    }
}

/// One side of an edge, running along the boundary of one loop.
pub struct HalfEdge {
    pub(crate) origin: Handle<Vertex>,
    pub(crate) twin: Handle<HalfEdge>,
    pub(crate) next: Handle<HalfEdge>,
    pub(crate) prev: Handle<HalfEdge>,
    pub(crate) edge: Handle<Edge>,
    pub(crate) parent_loop: Handle<Loop>,
    pub(crate) pcurve: Arc<dyn Curve2 + Send + Sync>,
}

impl HalfEdge {
    /// The vertex this halfedge starts at. It ends at its twin's origin.
    pub fn origin(&self) -> Handle<Vertex> {
        self.origin
    }

    /// The other side of the same edge, running the opposite way. On a seam
    /// it lies on the same face.
    pub fn twin(&self) -> Handle<HalfEdge> {
        self.twin
    }

    /// The halfedge after this one in its loop.
    pub fn next(&self) -> Handle<HalfEdge> {
        self.next
    }

    /// The halfedge before this one in its loop.
    pub fn prev(&self) -> Handle<HalfEdge> {
        self.prev
    }

    pub fn edge(&self) -> Handle<Edge> {
        self.edge
    }

    pub fn parent_loop(&self) -> Handle<Loop> {
        self.parent_loop
    }

    /// The edge's path in the (u, v) space of this halfedge's face.
    ///
    /// Shares the parameter of the edge's curve, so it runs the way that
    /// curve does and not necessarily the way this halfedge does. See
    /// [`Curve2`].
    pub fn pcurve(&self) -> &(dyn Curve2 + Send + Sync) {
        &*self.pcurve
    }
}

/// A pair of twin halfedges and the 3D curve they share.
pub struct Edge {
    pub(crate) halfedge: Handle<HalfEdge>,
    pub(crate) curve: Arc<dyn Curve + Send + Sync>,
}

impl Edge {
    /// The halfedge running the way the curve's parameter increases. Its twin
    /// runs against it.
    pub fn halfedge(&self) -> Handle<HalfEdge> {
        self.halfedge
    }

    pub fn curve(&self) -> &(dyn Curve + Send + Sync) {
        &*self.curve
    }
}

/// One closed boundary of a face.
pub struct Loop {
    pub(crate) face: Handle<Face>,
    pub(crate) boundary: LoopBoundary,
}

impl Loop {
    pub fn face(&self) -> Handle<Face> {
        self.face
    }

    pub fn boundary(&self) -> LoopBoundary {
        self.boundary
    }
}

/// What a [`Loop`] consists of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopBoundary {
    /// A single vertex with no edges, as in a body's first face. Nothing else
    /// links such a vertex to its face.
    Vertex(Handle<Vertex>),
    /// The cycle of halfedges containing this one.
    HalfEdges(Handle<HalfEdge>),
}

/// A region of a surface, bounded by loops.
pub struct Face {
    pub(crate) shell: Handle<Shell>,
    pub(crate) outer: Handle<Loop>,
    pub(crate) inner: Vec<Handle<Loop>>,
    /// Shared, because splitting a face leaves two on the same surface.
    pub(crate) surface: Arc<dyn Surface + Send + Sync>,
    /// Whether the surface's normal, `S_u × S_v`, points out of the solid.
    pub(crate) same_sense: bool,
}

impl Face {
    pub fn shell(&self) -> Handle<Shell> {
        self.shell
    }

    pub fn outer_loop(&self) -> Handle<Loop> {
        self.outer
    }

    /// The boundaries of the face's holes, in no meaningful order.
    pub fn inner_loops(&self) -> &[Handle<Loop>] {
        &self.inner
    }

    pub fn surface(&self) -> &(dyn Surface + Send + Sync) {
        &*self.surface
    }

    /// Whether the surface's normal, `S_u × S_v`, points out of the solid
    /// (`true`) or into it (`false`). The same as STEP's `same_sense` on
    /// `ADVANCED_FACE`. It decides which way the face's loops must wind in
    /// (u, v): see [`Body::validate`](crate::Body::validate).
    pub fn same_sense(&self) -> bool {
        self.same_sense
    }
}

/// A closed set of faces forming one connected boundary.
pub struct Shell {
    pub(crate) faces: Vec<Handle<Face>>,
}

impl Shell {
    /// The shell's faces, in no meaningful order.
    pub fn faces(&self) -> &[Handle<Face>] {
        &self.faces
    }
}

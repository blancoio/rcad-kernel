//! Euler operators: the only way to change a [`Body`]'s structure.
//!
//! After Mäntylä, *An Introduction to Solid Modeling* (1988). Each operator
//! keeps the Euler-Poincaré formula true, has an inverse, and either succeeds
//! or leaves the body as it was.
//!
//! They guarantee structure, not geometry. That a curve really joins its
//! edge's vertices, or that a p-curve matches it, is for validation to check.

use crate::{Body, Edge, Face, HalfEdge, Handle, Loop, LoopBoundary, Shell, TopologyError, Vertex};
use geometry::{Curve, Curve2, Point3, Surface};
use std::sync::Arc;

/// The geometry of a new edge.
pub struct EdgeGeometry {
    /// Runs from the edge's first vertex to its second.
    pub curve: Arc<dyn Curve + Send + Sync>,
    /// The p-curve of the halfedge running the way `curve` does.
    pub along: Arc<dyn Curve2 + Send + Sync>,
    /// The p-curve of the halfedge running against `curve`. It still has
    /// `curve`'s parameter; see [`Curve2`]. The same as `along` if both
    /// halfedges are on one face, except on a seam.
    pub against: Arc<dyn Curve2 + Send + Sync>,
}

/// A place in a loop where an edge can be attached.
///
/// A vertex is not enough to say where: one with several edges has a corner
/// between each two that are neighbours, and an edge can go into any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// The only vertex of a loop that has no edges.
    LoneVertex(Handle<Loop>),
    /// The start of this halfedge, between it and the one before it.
    Before(Handle<HalfEdge>),
}

impl Body {
    /// MVFS: makes a shell of one face on `surface`, bounded by a single
    /// vertex at `position`. Returns the face's loop.
    ///
    /// Fails if the body has no room for more entities.
    pub fn make_vertex_face_shell(
        &mut self,
        position: Point3,
        surface: Arc<dyn Surface + Send + Sync>,
    ) -> Result<Handle<Loop>, TopologyError> {
        let face = self.faces.next_handle()?;
        let vertex = self.vertices.insert(Vertex {
            position,
            outgoing: None,
        })?;
        let boundary = LoopBoundary::Vertex(vertex);
        let outer = match self.loops.insert(Loop { face, boundary }) {
            Ok(outer) => outer,
            Err(error) => {
                self.vertices.remove(vertex)?;
                return Err(error);
            }
        };
        let shell = match self.shells.insert(Shell { faces: vec![face] }) {
            Ok(shell) => shell,
            Err(error) => {
                self.vertices.remove(vertex)?;
                self.loops.remove(outer)?;
                return Err(error);
            }
        };
        if let Err(error) = self.faces.insert(Face {
            shell,
            outer,
            inner: Vec::new(),
            surface,
        }) {
            self.vertices.remove(vertex)?;
            self.loops.remove(outer)?;
            self.shells.remove(shell)?;
            return Err(error);
        }
        Ok(outer)
    }

    /// KVFS, the inverse of
    /// [`make_vertex_face_shell`](Self::make_vertex_face_shell): removes a
    /// shell whose only boundary is the lone vertex of `outer`.
    ///
    /// Fails with [`TopologyError::LoopHasEdges`] if `outer` has edges, or
    /// [`TopologyError::ShellHasOtherLoops`] if it is not the shell's only
    /// loop.
    pub fn kill_vertex_face_shell(&mut self, outer: Handle<Loop>) -> Result<(), TopologyError> {
        let bound = self.loops.get(outer)?;
        let LoopBoundary::Vertex(vertex) = bound.boundary else {
            return Err(TopologyError::LoopHasEdges);
        };
        let face_handle = bound.face;
        let face = self.faces.get(face_handle)?;
        let shell = face.shell;
        if !face.inner.is_empty() || self.shells.get(shell)?.faces.len() != 1 {
            return Err(TopologyError::ShellHasOtherLoops);
        }
        self.vertices.remove(vertex)?;
        self.loops.remove(outer)?;
        self.faces.remove(face_handle)?;
        self.shells.remove(shell)?;
        Ok(())
    }

    /// MEV: makes a vertex at `position`, and an edge to it from the vertex at
    /// `corner`. Both sides of the edge are in the corner's loop.
    ///
    /// Returns the halfedge running to the new vertex, which is the way the
    /// edge's curve must run. To continue from the new vertex, use the corner
    /// before its twin.
    ///
    /// Fails with [`TopologyError::LoopHasEdges`] if `corner` is the lone
    /// vertex of a loop that has edges, or if the body has no room for more
    /// entities.
    pub fn make_edge_vertex(
        &mut self,
        corner: Corner,
        position: Point3,
        geometry: EdgeGeometry,
    ) -> Result<Handle<HalfEdge>, TopologyError> {
        let (start, parent_loop, neighbours) = match corner {
            Corner::LoneVertex(parent_loop) => match self.loops.get(parent_loop)?.boundary {
                LoopBoundary::Vertex(vertex) => (vertex, parent_loop, None),
                LoopBoundary::HalfEdges(_) => return Err(TopologyError::LoopHasEdges),
            },
            Corner::Before(next) => {
                let halfedge = self.halfedges.get(next)?;
                let neighbours = Some((halfedge.prev, next));
                (halfedge.origin, halfedge.parent_loop, neighbours)
            }
        };

        let end = self.vertices.insert(Vertex {
            position,
            outgoing: None,
        })?;
        let (out, back) = match self.insert_edge(start, end, parent_loop, geometry) {
            Ok(pair) => pair,
            Err(error) => {
                self.vertices.remove(end)?;
                return Err(error);
            }
        };
        self.vertices.get_mut(end)?.outgoing = Some(back);
        match neighbours {
            Some((prev, next)) => {
                self.link(prev, out)?;
                self.link(back, next)?;
            }
            None => {
                self.link(back, out)?;
                self.vertices.get_mut(start)?.outgoing = Some(out);
                self.loops.get_mut(parent_loop)?.boundary = LoopBoundary::HalfEdges(out);
            }
        }
        Ok(out)
    }

    /// KEV, the inverse of [`make_edge_vertex`](Self::make_edge_vertex):
    /// removes the edge of `halfedge` and the vertex `halfedge` points to.
    ///
    /// Fails with [`TopologyError::VertexHasOtherEdges`] if that vertex is
    /// the end of any other edge.
    pub fn kill_edge_vertex(&mut self, halfedge: Handle<HalfEdge>) -> Result<(), TopologyError> {
        let out = self.halfedges.get(halfedge)?;
        let (start, twin, prev) = (out.origin, out.twin, out.prev);
        let (edge, parent_loop) = (out.edge, out.parent_loop);
        // A loop turns straight back only at a vertex with a single edge.
        if out.next != twin {
            return Err(TopologyError::VertexHasOtherEdges);
        }
        let back = self.halfedges.get(twin)?;
        let (end, next) = (back.origin, back.next);

        let start = self.vertices.get_mut(start)?;
        let bound = self.loops.get_mut(parent_loop)?;
        if next == halfedge {
            // It was the loop's only edge.
            start.outgoing = None;
            bound.boundary = LoopBoundary::Vertex(self.halfedges.get(halfedge)?.origin);
        } else {
            if start.outgoing == Some(halfedge) {
                start.outgoing = Some(next);
            }
            let removed = [halfedge, twin].map(LoopBoundary::HalfEdges);
            if removed.contains(&bound.boundary) {
                bound.boundary = LoopBoundary::HalfEdges(next);
            }
            self.link(prev, next)?;
        }
        self.halfedges.remove(halfedge)?;
        self.halfedges.remove(twin)?;
        self.edges.remove(edge)?;
        self.vertices.remove(end)?;
        Ok(())
    }

    /// Adds an edge and its two halfedges, the first from `start` to `end`
    /// and followed by the second. The links into the rest of the loop, and
    /// from the vertices, are left to the caller.
    fn insert_edge(
        &mut self,
        start: Handle<Vertex>,
        end: Handle<Vertex>,
        parent_loop: Handle<Loop>,
        geometry: EdgeGeometry,
    ) -> Result<(Handle<HalfEdge>, Handle<HalfEdge>), TopologyError> {
        let edge = self.edges.next_handle()?;
        let out = self.halfedges.next_handle()?;
        // Until the second exists, `out` stands in for it.
        let halfedge = |origin, pcurve| HalfEdge {
            origin,
            twin: out,
            next: out,
            prev: out,
            edge,
            parent_loop,
            pcurve,
        };
        self.halfedges.insert(halfedge(start, geometry.along))?;
        let back = match self.halfedges.insert(halfedge(end, geometry.against)) {
            Ok(back) => back,
            Err(error) => {
                self.halfedges.remove(out)?;
                return Err(error);
            }
        };
        if let Err(error) = self.edges.insert(Edge {
            halfedge: out,
            curve: geometry.curve,
        }) {
            self.halfedges.remove(out)?;
            self.halfedges.remove(back)?;
            return Err(error);
        }
        self.halfedges.get_mut(out)?.twin = back;
        self.link(out, back)?;
        Ok((out, back))
    }

    /// Makes `second` follow `first`.
    fn link(
        &mut self,
        first: Handle<HalfEdge>,
        second: Handle<HalfEdge>,
    ) -> Result<(), TopologyError> {
        self.halfedges.get_mut(first)?.next = second;
        self.halfedges.get_mut(second)?.prev = first;
        Ok(())
    }
}

// Inline for states the public API cannot reach: running out of IDs partway,
// and shells that only later operators can build.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::IdSource;
    use geometry::{Frame, Line, Line2, ParameterRange, Plane, Point2, Vector2, Vector3};
    use numeric::Tolerance;

    const START: Point3 = Point3::new(0.0, 0.0, 0.0);
    const END: Point3 = Point3::new(1.0, 0.0, 0.0);

    fn plane() -> Arc<Plane> {
        let t = Tolerance::default();
        let (z, x) = (Vector3::new(0.0, 0.0, 1.0), Vector3::new(1.0, 0.0, 0.0));
        let side = ParameterRange::new(-2.0, 2.0).unwrap();
        let frame = Frame::new(START, z, x, t).unwrap();
        Arc::new(Plane::new(frame, side, side, t).unwrap())
    }

    fn segment() -> EdgeGeometry {
        let line = Line::between(START, END, Tolerance::default()).unwrap();
        let origin = Point2::new(0.0, 0.0);
        let pcurve = Line2::new(origin, Vector2::new(1.0, 0.0), line.domain()).unwrap();
        let pcurve = Arc::new(pcurve);
        EdgeGeometry {
            curve: Arc::new(line),
            along: pcurve.clone(),
            against: pcurve,
        }
    }

    fn counts(body: &Body) -> [usize; 6] {
        [
            body.vertices.len(),
            body.halfedges.len(),
            body.edges.len(),
            body.loops.len(),
            body.faces.len(),
            body.shells.len(),
        ]
    }

    // Each operator makes four entities, so it can fail at four points.
    #[test]
    fn running_out_of_ids_partway_changes_nothing() {
        let exhausted = Err(TopologyError::IdsExhausted);
        for remaining in 0..4 {
            let mut body = Body::new(IdSource::with_remaining(remaining));
            let made = body.make_vertex_face_shell(START, plane());
            assert_eq!(made, exhausted.map(|()| unreachable!()));
            assert_eq!(counts(&body), [0; 6], "{remaining} left");

            let mut body = Body::new(IdSource::with_remaining(4 + remaining));
            let outer = body.make_vertex_face_shell(START, plane()).unwrap();
            let boundary = body.loops.get(outer).unwrap().boundary;
            let made = body.make_edge_vertex(Corner::LoneVertex(outer), END, segment());
            assert_eq!(made.map(|_| ()), exhausted);
            assert_eq!(counts(&body), [1, 0, 0, 1, 1, 1], "{remaining} left");
            assert_eq!(body.loops.get(outer).unwrap().boundary, boundary);
        }
        let mut body = Body::new(IdSource::with_remaining(8));
        let outer = body.make_vertex_face_shell(START, plane()).unwrap();
        let made = body.make_edge_vertex(Corner::LoneVertex(outer), END, segment());
        assert!(made.is_ok());
    }

    #[test]
    fn shell_with_another_loop_is_not_killed() {
        let refused = Err(TopologyError::ShellHasOtherLoops);
        let mut body = Body::new(IdSource::new());
        let outer = body.make_vertex_face_shell(START, plane()).unwrap();
        let other = body.make_vertex_face_shell(END, plane()).unwrap();
        let face = body.loops.get(outer).unwrap().face;
        let shell = body.faces.get(face).unwrap().shell;

        body.faces.get_mut(face).unwrap().inner.push(other);
        assert_eq!(body.kill_vertex_face_shell(outer), refused);
        body.faces.get_mut(face).unwrap().inner.clear();

        let second = body.loops.get(other).unwrap().face;
        body.shells.get_mut(shell).unwrap().faces.push(second);
        assert_eq!(body.kill_vertex_face_shell(outer), refused);
        body.shells.get_mut(shell).unwrap().faces.pop();

        assert_eq!(counts(&body), [2, 0, 0, 2, 2, 2]);
        assert_eq!(body.kill_vertex_face_shell(outer), Ok(()));
    }
}

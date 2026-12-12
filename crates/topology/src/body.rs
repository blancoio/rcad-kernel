use crate::{Arena, Edge, Face, HalfEdge, Loop, Shell, Vertex};

/// The topology of one model: an arena for each entity type.
///
/// Other crates can only read it. Changes go through Euler operators, which
/// keep the links between entities consistent:
///
/// ```compile_fail,E0596
/// use topology::{Body, Handle, Vertex};
/// fn remove(body: &mut Body, handle: Handle<Vertex>) {
///     let _ = body.vertices().remove(handle);
/// }
/// ```
#[derive(Default)]
pub struct Body {
    pub(crate) vertices: Arena<Vertex>,
    pub(crate) halfedges: Arena<HalfEdge>,
    pub(crate) edges: Arena<Edge>,
    pub(crate) loops: Arena<Loop>,
    pub(crate) faces: Arena<Face>,
    pub(crate) shells: Arena<Shell>,
}

impl Body {
    /// A body with no entities.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn vertices(&self) -> &Arena<Vertex> {
        &self.vertices
    }

    pub fn halfedges(&self) -> &Arena<HalfEdge> {
        &self.halfedges
    }

    pub fn edges(&self) -> &Arena<Edge> {
        &self.edges
    }

    pub fn loops(&self) -> &Arena<Loop> {
        &self.loops
    }

    pub fn faces(&self) -> &Arena<Face> {
        &self.faces
    }

    pub fn shells(&self) -> &Arena<Shell> {
        &self.shells
    }
}

// Inline because only this crate can link entities. Shows that the types can
// express what the first Euler operators produce.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Handle, LoopBoundary};
    use geometry::{Frame, Line, ParameterRange, Plane, Point3, Vector3};
    use numeric::Tolerance;
    use std::sync::Arc;

    const START: Point3 = Point3::new(0.0, 0.0, 0.0);
    const END: Point3 = Point3::new(1.0, 0.0, 0.0);

    /// One face whose only boundary is a vertex at `START`.
    fn seed() -> (Body, Handle<Vertex>, Handle<Loop>) {
        let z = Vector3::new(0.0, 0.0, 1.0);
        let x = Vector3::new(1.0, 0.0, 0.0);
        let side = ParameterRange::new(-2.0, 2.0).unwrap();
        let frame = Frame::new(START, z, x, Tolerance::default()).unwrap();
        let plane = Plane::new(frame, side, side, Tolerance::default()).unwrap();

        let mut body = Body::new();
        let vertex = body
            .vertices
            .insert(Vertex {
                position: START,
                outgoing: None,
            })
            .unwrap();
        let face = body.faces.next_handle().unwrap();
        let outer = body
            .loops
            .insert(Loop {
                face,
                boundary: LoopBoundary::Vertex(vertex),
            })
            .unwrap();
        let shell = body.shells.insert(Shell { faces: vec![face] }).unwrap();
        body.faces
            .insert(Face {
                shell,
                outer,
                inner: Vec::new(),
                surface: Arc::new(plane),
            })
            .unwrap();
        (body, vertex, outer)
    }

    #[test]
    fn lone_vertex_is_reachable_from_its_shell() {
        let (body, vertex, outer) = seed();
        let (shell_handle, shell) = body.shells().iter().next().unwrap();
        let face = body.faces().get(shell.faces()[0]).unwrap();
        assert_eq!(face.shell(), shell_handle);
        assert_eq!(face.outer_loop(), outer);
        assert!(face.inner_loops().is_empty());
        assert_eq!(face.surface().evaluate(0.0, 0.0), Ok(START));

        let outer = body.loops().get(outer).unwrap();
        assert_eq!(outer.face(), shell.faces()[0]);
        assert_eq!(outer.boundary(), LoopBoundary::Vertex(vertex));
        assert_eq!(body.vertices().get(vertex).unwrap().outgoing(), None);
    }

    // As on a seam, both halfedges lie on one face, so only the halfedge
    // tells the two sides apart.
    #[test]
    fn twins_can_share_a_face() {
        let (mut body, start, outer) = seed();
        let end = body
            .vertices
            .insert(Vertex {
                position: END,
                outgoing: None,
            })
            .unwrap();
        let edge = body.edges.next_handle().unwrap();
        let halfedge = |origin, other| HalfEdge {
            origin,
            twin: other,
            next: other,
            prev: other,
            edge,
            parent_loop: outer,
        };
        // The first is its own twin until the second exists.
        let there = body.halfedges.next_handle().unwrap();
        body.halfedges.insert(halfedge(start, there)).unwrap();
        let back = body.halfedges.insert(halfedge(end, there)).unwrap();
        *body.halfedges.get_mut(there).unwrap() = halfedge(start, back);
        let line = Line::between(START, END, Tolerance::default()).unwrap();
        body.edges
            .insert(Edge {
                halfedge: there,
                curve: Arc::new(line),
            })
            .unwrap();
        body.vertices.get_mut(start).unwrap().outgoing = Some(there);
        body.vertices.get_mut(end).unwrap().outgoing = Some(back);
        body.loops.get_mut(outer).unwrap().boundary = LoopBoundary::HalfEdges(there);

        for (this, other, origin) in [(there, back, start), (back, there, end)] {
            let halfedge = body.halfedges().get(this).unwrap();
            assert_eq!(halfedge.origin(), origin);
            assert_eq!(halfedge.twin(), other);
            assert_eq!(halfedge.next(), other);
            assert_eq!(halfedge.prev(), other);
            assert_eq!(halfedge.edge(), edge);
            assert_eq!(halfedge.parent_loop(), outer);
            assert_eq!(body.vertices().get(origin).unwrap().outgoing(), Some(this));
        }

        // The edge's own halfedge runs the way its curve does.
        let edge = body.edges().get(edge).unwrap();
        let along = body.halfedges().get(edge.halfedge()).unwrap();
        let origin = body.vertices().get(along.origin()).unwrap();
        let curve = edge.curve();
        assert_eq!(
            curve.evaluate(curve.domain().start()),
            Ok(origin.position())
        );
    }
}

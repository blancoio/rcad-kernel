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
    use geometry::{
        Curve, Curve2, Cylinder, Frame, Line, Line2, ParameterRange, Plane, Point2, Point3,
        Surface, Vector2, Vector3,
    };
    use numeric::Tolerance;
    use std::f64::consts::TAU;
    use std::sync::Arc;

    const START: Point3 = Point3::new(0.0, 0.0, 0.0);
    const END: Point3 = Point3::new(1.0, 0.0, 0.0);

    fn frame() -> Frame {
        let z = Vector3::new(0.0, 0.0, 1.0);
        let x = Vector3::new(1.0, 0.0, 0.0);
        Frame::new(START, z, x, Tolerance::default()).unwrap()
    }

    fn plane() -> Arc<Plane> {
        let side = ParameterRange::new(-2.0, 2.0).unwrap();
        Arc::new(Plane::new(frame(), side, side, Tolerance::default()).unwrap())
    }

    /// One face on `surface` whose only boundary is a vertex at `position`.
    fn seed(
        surface: Arc<dyn Surface + Send + Sync>,
        position: Point3,
    ) -> (Body, Handle<Vertex>, Handle<Loop>) {
        let mut body = Body::new();
        let vertex = body
            .vertices
            .insert(Vertex {
                position,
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
                surface,
            })
            .unwrap();
        (body, vertex, outer)
    }

    #[test]
    fn lone_vertex_is_reachable_from_its_shell() {
        let (body, vertex, outer) = seed(plane(), START);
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
        let (mut body, start, outer) = seed(plane(), START);
        let line = Line::between(START, END, Tolerance::default()).unwrap();
        let origin = Point2::new(0.0, 0.0);
        let pcurve = Line2::new(origin, Vector2::new(1.0, 0.0), line.domain()).unwrap();
        let pcurve: Arc<dyn Curve2 + Send + Sync> = Arc::new(pcurve);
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
            pcurve: pcurve.clone(),
        };
        // The first is its own twin until the second exists.
        let there = body.halfedges.next_handle().unwrap();
        body.halfedges.insert(halfedge(start, there)).unwrap();
        let back = body.halfedges.insert(halfedge(end, there)).unwrap();
        *body.halfedges.get_mut(there).unwrap() = halfedge(start, back);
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

    // The two sides of a seam share an edge and a face. Their p-curves are a
    // turn apart, and each reaches the edge's curve at the same parameter.
    #[test]
    fn each_side_of_a_seam_has_its_own_pcurve() {
        let t = Tolerance::default();
        let height = ParameterRange::new(0.0, 3.0).unwrap();
        let cylinder = Cylinder::new(frame(), 1.0, ParameterRange::FULL_TURN, height, t).unwrap();
        let (bottom, top) = (Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 0.0, 3.0));
        let (mut body, start, outer) = seed(Arc::new(cylinder), bottom);
        let end = body
            .vertices
            .insert(Vertex {
                position: top,
                outgoing: None,
            })
            .unwrap();
        let edge = body.edges.next_handle().unwrap();
        let side = |origin, other, u| HalfEdge {
            origin,
            twin: other,
            next: other,
            prev: other,
            edge,
            parent_loop: outer,
            pcurve: Arc::new(
                Line2::new(Point2::new(u, 0.0), Vector2::new(0.0, 1.0), height).unwrap(),
            ),
        };
        let up = body.halfedges.next_handle().unwrap();
        body.halfedges.insert(side(start, up, TAU)).unwrap();
        let down = body.halfedges.insert(side(end, up, 0.0)).unwrap();
        body.halfedges.get_mut(up).unwrap().twin = down;
        let seam = Line::between(bottom, top, t).unwrap();
        body.edges
            .insert(Edge {
                halfedge: up,
                curve: Arc::new(seam),
            })
            .unwrap();

        let curve = body.edges().get(edge).unwrap().curve();
        for (handle, u) in [(up, TAU), (down, 0.0)] {
            let halfedge = body.halfedges().get(handle).unwrap();
            let face = body.loops().get(halfedge.parent_loop()).unwrap().face();
            let surface = body.faces().get(face).unwrap().surface();
            assert_eq!(halfedge.pcurve().domain(), curve.domain());
            for parameter in [0.0, 1.0, 3.0] {
                let p = halfedge.pcurve().evaluate(parameter).unwrap();
                assert_eq!(p.u, u);
                let gap = surface.evaluate(p.u, p.v).unwrap() - curve.evaluate(parameter).unwrap();
                assert!(t.is_zero(gap.length() * 100.0), "{gap:?}");
            }
        }
    }
}

//! Behavioural tests for the Euler operators. Every operation is followed by
//! `check`, which counts the Euler-Poincaré formula and walks every link.

use geometry::{
    Circle, Circle2, Curve, Curve2, Cylinder, Frame, Line, Line2, ParameterRange, Plane, Point2,
    Point3, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::collections::HashSet;
use std::f64::consts::TAU;
use std::sync::Arc;
use topology::{
    Body, Corner, EdgeGeometry, Face, FaceGeometry, HalfEdge, Handle, IdSource, Loop, LoopBoundary,
    TopologyError, Vertex,
};

const A: Point3 = Point3::new(0.0, 0.0, 0.0);
const B: Point3 = Point3::new(1.0, 0.0, 0.0);
const C: Point3 = Point3::new(1.0, 1.0, 0.0);
const D: Point3 = Point3::new(2.0, 0.0, 0.0);

fn frame() -> Frame {
    let (z, x) = (Vector3::new(0.0, 0.0, 1.0), Vector3::new(1.0, 0.0, 0.0));
    Frame::new(A, z, x, Tolerance::default()).unwrap()
}

fn plane() -> Arc<dyn Surface + Send + Sync> {
    let side = ParameterRange::new(-100.0, 100.0).unwrap();
    Arc::new(Plane::new(frame(), side, side, Tolerance::default()).unwrap())
}

/// A straight edge in the plane `z = 0`, with the same p-curve on both sides.
fn segment(from: Point3, to: Point3) -> EdgeGeometry {
    let line = Line::between(from, to, Tolerance::default()).unwrap();
    let direction = (to - from).normalized().unwrap();
    let pcurve = Line2::new(
        Point2::new(from.x, from.y),
        Vector2::new(direction.x, direction.y),
        line.domain(),
    );
    let pcurve = Arc::new(pcurve.unwrap());
    EdgeGeometry {
        curve: Arc::new(line),
        along: pcurve.clone(),
        against: pcurve,
    }
}

/// A body with one face, bounded by a lone vertex at `A`.
fn seed() -> (Body, Handle<Loop>) {
    let mut body = Body::new(IdSource::new());
    let outer = body.make_vertex_face_shell(A, plane()).unwrap();
    check(&body);
    (body, outer)
}

fn add(body: &mut Body, corner: Corner, from: Point3, to: Point3) -> Handle<HalfEdge> {
    let made = body
        .make_edge_vertex(corner, to, segment(from, to))
        .unwrap();
    check(body);
    made
}

fn twin(body: &Body, halfedge: Handle<HalfEdge>) -> Handle<HalfEdge> {
    body.halfedges().get(halfedge).unwrap().twin()
}

fn origin(body: &Body, halfedge: Handle<HalfEdge>) -> Handle<Vertex> {
    body.halfedges().get(halfedge).unwrap().origin()
}

/// The halfedges from `first` round its loop, following `next`.
fn cycle(body: &Body, first: Handle<HalfEdge>) -> Vec<Handle<HalfEdge>> {
    let mut cycle = vec![first];
    loop {
        let next = body.halfedges().get(cycle[cycle.len() - 1]).unwrap().next();
        if next == first {
            return cycle;
        }
        assert!(cycle.len() < body.halfedges().len(), "loop does not close");
        cycle.push(next);
    }
}

/// V - E + F - (L - F) - 2(S - G) = 0, with no handles (G = 0) possible yet,
/// and every link agreeing with the one that should point back.
fn check(body: &Body) {
    let count = |n: usize| i64::try_from(n).unwrap();
    let (v, e) = (count(body.vertices().len()), count(body.edges().len()));
    let (l, f) = (count(body.loops().len()), count(body.faces().len()));
    let s = count(body.shells().len());
    assert_eq!(v - e + f - (l - f) - 2 * s, 0, "V{v} E{e} F{f} L{l} S{s}");
    assert_eq!(body.halfedges().len(), 2 * body.edges().len());

    for (handle, shell) in body.shells().iter() {
        for &face in shell.faces() {
            assert_eq!(body.faces().get(face).unwrap().shell(), handle);
        }
    }
    let mut reached = HashSet::new();
    for (handle, face) in body.faces().iter() {
        let shell = body.shells().get(face.shell()).unwrap();
        assert!(shell.faces().contains(&handle));
        for &bound in face.inner_loops().iter().chain([&face.outer_loop()]) {
            let bound_loop = body.loops().get(bound).unwrap();
            assert_eq!(bound_loop.face(), handle);
            match bound_loop.boundary() {
                LoopBoundary::Vertex(vertex) => {
                    assert_eq!(body.vertices().get(vertex).unwrap().outgoing(), None);
                }
                LoopBoundary::HalfEdges(first) => {
                    for halfedge in cycle(body, first) {
                        let parent = body.halfedges().get(halfedge).unwrap().parent_loop();
                        assert_eq!(parent, bound);
                        assert!(reached.insert(halfedge), "in two loops");
                    }
                }
            }
        }
    }
    assert_eq!(
        reached.len(),
        body.halfedges().len(),
        "unreachable halfedge"
    );

    for (handle, halfedge) in body.halfedges().iter() {
        let get = |h| body.halfedges().get(h).unwrap();
        assert_ne!(halfedge.twin(), handle);
        assert_eq!(get(halfedge.twin()).twin(), handle);
        assert_eq!(get(halfedge.twin()).edge(), halfedge.edge());
        assert_eq!(get(halfedge.next()).prev(), handle);
        assert_eq!(get(halfedge.prev()).next(), handle);
        // This one ends where the next one starts.
        assert_eq!(get(halfedge.next()).origin(), get(halfedge.twin()).origin());
        assert!(
            body.vertices()
                .get(halfedge.origin())
                .unwrap()
                .outgoing()
                .is_some()
        );
    }
    for (handle, edge) in body.edges().iter() {
        let along = body.halfedges().get(edge.halfedge()).unwrap();
        assert_eq!(along.edge(), handle);
        let start = body.vertices().get(along.origin()).unwrap().position();
        let end = body
            .vertices()
            .get(origin(body, along.twin()))
            .unwrap()
            .position();
        let curve = edge.curve();
        let gap = |u, p: Point3| (curve.evaluate(u).unwrap() - p).length();
        assert!(gap(curve.domain().start(), start) < 1e-9, "curve start");
        assert!(gap(curve.domain().end(), end) < 1e-9, "curve end");
    }
    for (handle, vertex) in body.vertices().iter() {
        if let Some(outgoing) = vertex.outgoing() {
            assert_eq!(origin(body, outgoing), handle);
        }
    }
}

/// Everything about a body that an operator and its inverse must restore.
fn snapshot(body: &Body) -> Vec<String> {
    let mut all = Vec::new();
    for (h, v) in body.vertices().iter() {
        let id = body.vertices().id(h);
        all.push(format!(
            "{h:?} {id:?} {:?} {:?}",
            v.position(),
            v.outgoing()
        ));
    }
    for (h, e) in body.halfedges().iter() {
        let links = (e.origin(), e.twin(), e.next(), e.prev(), e.edge());
        let id = body.halfedges().id(h);
        all.push(format!("{h:?} {id:?} {links:?} {:?}", e.parent_loop()));
    }
    for (h, e) in body.edges().iter() {
        all.push(format!("{h:?} {:?} {:?}", body.edges().id(h), e.halfedge()));
    }
    for (h, l) in body.loops().iter() {
        let id = body.loops().id(h);
        all.push(format!("{h:?} {id:?} {:?} {:?}", l.face(), l.boundary()));
    }
    for (h, f) in body.faces().iter() {
        let links = (f.shell(), f.outer_loop(), f.inner_loops());
        all.push(format!("{h:?} {:?} {links:?}", body.faces().id(h)));
    }
    for (h, s) in body.shells().iter() {
        all.push(format!("{h:?} {:?} {:?}", body.shells().id(h), s.faces()));
    }
    all
}

#[test]
fn first_operator_makes_one_face_around_a_lone_vertex() {
    let (body, outer) = seed();
    let LoopBoundary::Vertex(vertex) = body.loops().get(outer).unwrap().boundary() else {
        panic!("loop has edges");
    };
    assert_eq!(body.vertices().get(vertex).unwrap().position(), A);
    let face = body.loops().get(outer).unwrap().face();
    let face = body.faces().get(face).unwrap();
    assert_eq!(face.outer_loop(), outer);
    assert!(face.inner_loops().is_empty());
    assert_eq!(face.surface().evaluate(0.0, 0.0), Ok(A));
    assert_eq!(body.shells().get(face.shell()).unwrap().faces().len(), 1);
}

#[test]
fn a_body_can_hold_several_shells() {
    let (mut body, first) = seed();
    let second = body.make_vertex_face_shell(D, plane()).unwrap();
    check(&body);
    assert_ne!(first, second);
    assert_eq!(body.shells().len(), 2);
    body.kill_vertex_face_shell(first).unwrap();
    check(&body);
    assert!(body.loops().get(second).is_ok());
}

#[test]
fn first_edge_replaces_the_lone_vertex() {
    let (mut body, outer) = seed();
    let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
    let ba = twin(&body, ab);
    assert_eq!(cycle(&body, ab), [ab, ba]);
    let boundary = body.loops().get(outer).unwrap().boundary();
    assert_eq!(boundary, LoopBoundary::HalfEdges(ab));
    let end = body.vertices().get(origin(&body, ba)).unwrap();
    assert_eq!(end.position(), B);
    // The returned halfedge is the one the curve runs along.
    let edge = body.halfedges().get(ab).unwrap().edge();
    assert_eq!(body.edges().get(edge).unwrap().halfedge(), ab);
}

// B has two corners once it has two edges. Which one an edge goes into decides
// the order of the loop, and later which side of it a face is split on.
#[test]
fn edge_goes_into_the_corner_before_the_given_halfedge() {
    for into_first_corner in [true, false] {
        let (mut body, outer) = seed();
        let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
        let ba = twin(&body, ab);
        let bd = add(&mut body, Corner::Before(ba), B, D);
        let db = twin(&body, bd);
        assert_eq!(cycle(&body, ab), [ab, bd, db, ba]);

        let before = if into_first_corner { bd } else { ba };
        let bc = add(&mut body, Corner::Before(before), B, C);
        let cb = twin(&body, bc);
        let expected = if into_first_corner {
            [ab, bc, cb, bd, db, ba]
        } else {
            [ab, bd, db, bc, cb, ba]
        };
        assert_eq!(cycle(&body, ab), expected);
    }
}

// Both sides lie on one face, a turn apart in its parameter space.
#[test]
fn each_side_of_an_edge_keeps_its_own_pcurve() {
    let t = Tolerance::default();
    let height = ParameterRange::new(0.0, 3.0).unwrap();
    let cylinder = Cylinder::new(frame(), 1.0, ParameterRange::FULL_TURN, height, t).unwrap();
    let (bottom, top) = (Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 0.0, 3.0));
    let side = |u| {
        let up = Vector2::new(0.0, 1.0);
        Arc::new(Line2::new(Point2::new(u, 0.0), up, height).unwrap())
    };
    let mut body = Body::new(IdSource::new());
    let outer = body
        .make_vertex_face_shell(bottom, Arc::new(cylinder))
        .unwrap();
    let seam = EdgeGeometry {
        curve: Arc::new(Line::between(bottom, top, t).unwrap()),
        along: side(TAU),
        against: side(0.0),
    };
    let up = body
        .make_edge_vertex(Corner::LoneVertex(outer), top, seam)
        .unwrap();
    check(&body);
    for (halfedge, u) in [(up, TAU), (twin(&body, up), 0.0)] {
        let pcurve = body.halfedges().get(halfedge).unwrap().pcurve();
        assert_eq!(pcurve.evaluate(1.0), Ok(Point2::new(u, 1.0)));
    }
}

#[test]
fn killing_undoes_making_exactly() {
    let (mut body, outer) = seed();
    let lone = snapshot(&body);
    let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
    body.kill_edge_vertex(ab).unwrap();
    check(&body);
    assert_eq!(snapshot(&body), lone);

    let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
    let ba = twin(&body, ab);
    let bd = add(&mut body, Corner::Before(ba), B, D);
    let path = snapshot(&body);
    for corner in [ab, ba, bd, twin(&body, bd)] {
        let from = body
            .vertices()
            .get(origin(&body, corner))
            .unwrap()
            .position();
        let made = add(&mut body, Corner::Before(corner), from, C + (C - D));
        body.kill_edge_vertex(made).unwrap();
        check(&body);
        assert_eq!(snapshot(&body), path, "{corner:?}");
    }
}

#[test]
fn the_vertex_killed_is_the_one_the_halfedge_points_to() {
    for kill_b in [true, false] {
        let (mut body, outer) = seed();
        let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
        let ba = twin(&body, ab);
        let (a, b) = (origin(&body, ab), origin(&body, ba));
        let (halfedge, kept, gone) = if kill_b { (ab, a, b) } else { (ba, b, a) };
        body.kill_edge_vertex(halfedge).unwrap();
        check(&body);
        let boundary = body.loops().get(outer).unwrap().boundary();
        assert_eq!(boundary, LoopBoundary::Vertex(kept));
        let stale = body.vertices().get(gone).map(|_| ());
        assert_eq!(stale, Err(TopologyError::StaleHandle));
    }
}

// The loop and the kept vertex both refer to the halfedge being removed.
#[test]
fn links_to_a_killed_halfedge_move_to_a_live_one() {
    let (mut body, outer) = seed();
    let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
    let ba = twin(&body, ab);
    let bd = add(&mut body, Corner::Before(ba), B, D);
    let boundary = body.loops().get(outer).unwrap().boundary();
    assert_eq!(boundary, LoopBoundary::HalfEdges(ab));
    let b = origin(&body, ba);
    assert_eq!(body.vertices().get(b).unwrap().outgoing(), Some(ba));
    // Takes away A, and with it both halfedges above.
    body.kill_edge_vertex(ba).unwrap();
    check(&body);
    assert_eq!(cycle(&body, bd), [bd, twin(&body, bd)]);
    assert_eq!(body.vertices().get(b).unwrap().outgoing(), Some(bd));
}

/// Expects `result` to be `error` and the body to be as it was.
fn assert_refused<T: std::fmt::Debug>(
    body: &Body,
    before: &[String],
    result: Result<T, TopologyError>,
    error: TopologyError,
) {
    assert_eq!(result.map(|_| ()), Err(error));
    assert_eq!(snapshot(body), before);
}

#[test]
fn operators_refuse_what_they_cannot_do_and_change_nothing() {
    let (mut body, outer) = seed();
    let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
    let ba = twin(&body, ab);
    let bd = add(&mut body, Corner::Before(ba), B, D);
    let db = twin(&body, bd);
    let before = snapshot(&body);

    let again = body.make_edge_vertex(Corner::LoneVertex(outer), C, segment(A, C));
    assert_refused(&body, &before, again, TopologyError::LoopHasEdges);
    // Both of these point to B, which has another edge.
    for halfedge in [ab, db] {
        let killed = body.kill_edge_vertex(halfedge);
        assert_refused(&body, &before, killed, TopologyError::VertexHasOtherEdges);
    }
    let killed = body.kill_vertex_face_shell(outer);
    assert_refused(&body, &before, killed, TopologyError::LoopHasEdges);
}

#[test]
fn stale_handles_are_refused() {
    let (mut body, outer) = seed();
    let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
    body.kill_edge_vertex(ab).unwrap();
    let before = snapshot(&body);
    let stale = TopologyError::StaleHandle;
    let killed = body.kill_edge_vertex(ab);
    assert_refused(&body, &before, killed, stale);
    let made = body.make_edge_vertex(Corner::Before(ab), C, segment(A, C));
    assert_refused(&body, &before, made, stale);

    body.kill_vertex_face_shell(outer).unwrap();
    check(&body);
    assert!(snapshot(&body).is_empty());
    let killed = body.kill_vertex_face_shell(outer);
    assert_refused(&body, &[], killed, stale);
    let made = body.make_edge_vertex(Corner::LoneVertex(outer), C, segment(A, C));
    assert_refused(&body, &[], made, stale);
}

// Random trees, grown and pruned, then taken back to nothing. Fixed seeds, so
// that a failure repeats.
#[test]
fn random_sequences_keep_every_invariant() {
    for seed_value in 1..=20_u64 {
        let mut state = seed_value;
        // Linear congruential generator; its high bits are the usable ones.
        let mut random = |below: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            usize::try_from(state >> 33).unwrap() % below
        };
        let (mut body, outer) = seed();
        let mut made = 0.0;
        for _ in 0..60 {
            let halfedges: Vec<_> = body.halfedges().iter().map(|(h, _)| h).collect();
            if halfedges.is_empty() {
                made += 1.0;
                let LoopBoundary::Vertex(v) = body.loops().get(outer).unwrap().boundary() else {
                    panic!("no halfedges, but the loop has some");
                };
                let from = body.vertices().get(v).unwrap().position();
                add(
                    &mut body,
                    Corner::LoneVertex(outer),
                    from,
                    Point3::new(made, 50.0, 0.0),
                );
                continue;
            }
            let halfedge = halfedges[random(halfedges.len())];
            if random(3) > 0 {
                made += 1.0;
                let from = body
                    .vertices()
                    .get(origin(&body, halfedge))
                    .unwrap()
                    .position();
                let to = Point3::new(made, 50.0, 0.0);
                add(&mut body, Corner::Before(halfedge), from, to);
            } else {
                let end = body.halfedges().get(halfedge).unwrap().next();
                let dangling = end == twin(&body, halfedge);
                assert_eq!(body.kill_edge_vertex(halfedge).is_ok(), dangling);
                check(&body);
            }
        }
        let leaf = |body: &Body| {
            let mut all = body.halfedges().iter();
            all.find(|(_, h)| h.next() == h.twin()).map(|(h, _)| h)
        };
        while let Some(halfedge) = leaf(&body) {
            body.kill_edge_vertex(halfedge).unwrap();
            check(&body);
        }
        body.kill_vertex_face_shell(outer).unwrap();
        assert!(snapshot(&body).is_empty());
    }
}

// Operators that split and join loops and faces.

/// `check`, and that the edges round each vertex form a single fan.
fn check_fans(body: &Body) {
    check(body);
    for (handle, vertex) in body.vertices().iter() {
        let Some(first) = vertex.outgoing() else {
            continue;
        };
        let mut fan = HashSet::new();
        let mut at = first;
        while fan.insert(at) {
            at = body.halfedges().get(twin(body, at)).unwrap().next();
        }
        assert_eq!(at, first);
        let outgoing = body
            .halfedges()
            .iter()
            .filter(|(_, h)| h.origin() == handle);
        assert_eq!(fan.len(), outgoing.count(), "edges in separate fans");
    }
}

/// A snapshot that ignores which of its halfedges a loop or vertex names, and
/// includes where each p-curve starts.
fn shape(body: &Body) -> Vec<String> {
    let mut all = Vec::new();
    for (h, v) in body.vertices().iter() {
        let (id, lone) = (body.vertices().id(h), v.outgoing().is_none());
        all.push(format!("{h:?} {id:?} {:?} {lone}", v.position()));
    }
    for (h, e) in body.halfedges().iter() {
        let links = (e.origin(), e.twin(), e.next(), e.prev(), e.edge());
        let start = pcurve_start(body, h);
        let id = body.halfedges().id(h);
        all.push(format!(
            "{h:?} {id:?} {links:?} {:?} {start:?}",
            e.parent_loop()
        ));
    }
    for (h, e) in body.edges().iter() {
        all.push(format!("{h:?} {:?} {:?}", body.edges().id(h), e.halfedge()));
    }
    for (h, l) in body.loops().iter() {
        let lone = match l.boundary() {
            LoopBoundary::Vertex(vertex) => Some(vertex),
            LoopBoundary::HalfEdges(_) => None,
        };
        all.push(format!(
            "{h:?} {:?} {:?} {lone:?}",
            body.loops().id(h),
            l.face()
        ));
    }
    for (h, f) in body.faces().iter() {
        let links = (f.shell(), f.outer_loop(), f.inner_loops());
        all.push(format!("{h:?} {:?} {links:?}", body.faces().id(h)));
    }
    for (h, s) in body.shells().iter() {
        all.push(format!("{h:?} {:?} {:?}", body.shells().id(h), s.faces()));
    }
    all
}

fn pcurve_start(body: &Body, halfedge: Handle<HalfEdge>) -> Point2 {
    let pcurve = body.halfedges().get(halfedge).unwrap().pcurve();
    pcurve.evaluate(pcurve.domain().start()).unwrap()
}

/// A circle of radius 1 in the plane `z = 0`, starting and ending at `point`.
fn circle(point: Point3) -> EdgeGeometry {
    let t = Tolerance::default();
    let (z, x) = (Vector3::new(0.0, 0.0, 1.0), Vector3::new(1.0, 0.0, 0.0));
    let frame = Frame::new(point - x, z, x, t).unwrap();
    let turn = ParameterRange::FULL_TURN;
    let centre = Point2::new(point.x - 1.0, point.y);
    let start = Vector2::new(1.0, 0.0);
    let pcurve = Arc::new(Circle2::new(centre, start, Winding::CounterClockwise, turn).unwrap());
    EdgeGeometry {
        curve: Arc::new(Circle::new(frame, 1.0, turn, t).unwrap()),
        along: pcurve.clone(),
        against: pcurve,
    }
}

fn corner_vertex(body: &Body, corner: Corner) -> Handle<Vertex> {
    match corner {
        Corner::Before(halfedge) => origin(body, halfedge),
        Corner::LoneVertex(bound) => match body.loops().get(bound).unwrap().boundary() {
            LoopBoundary::Vertex(vertex) => vertex,
            LoopBoundary::HalfEdges(_) => panic!("loop has edges"),
        },
    }
}

/// Geometry for an edge between two corners: a circle if they are at one
/// vertex, otherwise straight.
fn between(body: &Body, from: Corner, to: Corner) -> EdgeGeometry {
    let [from, to] = [from, to].map(|corner| corner_vertex(body, corner));
    let position = |v| body.vertices().get(v).unwrap().position();
    if from == to {
        circle(position(from))
    } else {
        segment(position(from), position(to))
    }
}

/// Splits a face in two on the same surface.
fn split(body: &mut Body, from: Corner, to: Corner) -> Handle<HalfEdge> {
    let geometry = between(body, from, to);
    let made = body.make_edge_face(from, to, geometry, None).unwrap();
    check_fans(body);
    made
}

fn loop_of(body: &Body, halfedge: Handle<HalfEdge>) -> Handle<Loop> {
    body.halfedges().get(halfedge).unwrap().parent_loop()
}

fn face_of(body: &Body, halfedge: Handle<HalfEdge>) -> Handle<Face> {
    body.loops().get(loop_of(body, halfedge)).unwrap().face()
}

/// The path A, B, C in one face: its loop, and the halfedges AB and BC.
fn path() -> (Body, Handle<Loop>, Handle<HalfEdge>, Handle<HalfEdge>) {
    let (mut body, outer) = seed();
    let ab = add(&mut body, Corner::LoneVertex(outer), A, B);
    let before = Corner::Before(twin(&body, ab));
    let bc = add(&mut body, before, B, C);
    (body, outer, ab, bc)
}

// The returned halfedge is always on the new face, so the order of the corners
// decides which side of the edge that is.
#[test]
fn splitting_a_face_puts_the_returned_halfedge_on_the_new_one() {
    for from_a in [true, false] {
        let (mut body, outer, ab, bc) = path();
        let (ba, cb) = (twin(&body, ab), twin(&body, bc));
        let old = face_of(&body, ab);
        let (at_a, at_c) = (Corner::Before(ab), Corner::Before(cb));
        let (from, to) = if from_a { (at_a, at_c) } else { (at_c, at_a) };
        let made = split(&mut body, from, to);
        let back = twin(&body, made);

        let (new_side, old_side) = if from_a {
            ([made, cb, ba], [back, ab, bc])
        } else {
            ([made, ab, bc], [back, cb, ba])
        };
        assert_eq!(cycle(&body, made), new_side);
        assert_eq!(cycle(&body, back), old_side);
        assert_eq!(loop_of(&body, back), outer);
        assert_eq!(face_of(&body, back), old);
        let new = body.faces().get(face_of(&body, made)).unwrap();
        assert_eq!(new.outer_loop(), loop_of(&body, made));
        assert!(new.inner_loops().is_empty());
        assert_eq!(new.surface().evaluate(0.0, 0.0), Ok(A));
        assert_eq!(body.shells().len(), 1);
        let edge = body.halfedges().get(made).unwrap().edge();
        assert_eq!(body.edges().get(edge).unwrap().halfedge(), made);
    }
}

// As for the rim of a cylinder.
#[test]
fn closed_edge_on_a_lone_vertex_splits_its_face() {
    let (mut body, outer) = seed();
    let lone = snapshot(&body);
    let corner = Corner::LoneVertex(outer);
    let rim = split(&mut body, corner, corner);
    let back = twin(&body, rim);
    assert_eq!(cycle(&body, rim), [rim]);
    assert_eq!(cycle(&body, back), [back]);
    assert_eq!(loop_of(&body, back), outer);
    assert_ne!(face_of(&body, rim), face_of(&body, back));
    body.kill_edge_face(rim, None).unwrap();
    check_fans(&body);
    assert_eq!(snapshot(&body), lone);
}

#[test]
fn closed_edge_at_a_corner_bounds_the_new_face_alone() {
    let (mut body, outer, ab, bc) = path();
    let (ba, cb) = (twin(&body, ab), twin(&body, bc));
    let made = split(&mut body, Corner::Before(bc), Corner::Before(bc));
    let back = twin(&body, made);
    assert_eq!(cycle(&body, made), [made]);
    assert_eq!(cycle(&body, back), [back, bc, cb, ba, ab]);
    assert_eq!(loop_of(&body, back), outer);
}

#[test]
fn killing_a_face_undoes_making_it() {
    let (mut body, _, ab, bc) = path();
    let before = shape(&body);
    let corners = [ab, bc, twin(&body, ab), twin(&body, bc)].map(Corner::Before);
    for from in corners {
        for to in corners {
            // Two corners of B are at one vertex, and get a circle.
            let made = split(&mut body, from, to);
            body.kill_edge_face(made, None).unwrap();
            check_fans(&body);
            assert_eq!(shape(&body), before, "{from:?} {to:?}");
        }
    }
}

// Killing from the other side keeps the new face and removes the old one.
#[test]
fn the_face_killed_is_the_one_the_halfedge_is_on() {
    let (mut body, outer) = seed();
    let corner = Corner::LoneVertex(outer);
    let rim = split(&mut body, corner, corner);
    let spoke = add(&mut body, Corner::Before(rim), A, B);
    let (back, kept) = (twin(&body, rim), loop_of(&body, rim));
    body.kill_edge_face(back, None).unwrap();
    check_fans(&body);
    assert_eq!(
        body.loops().get(outer).map(|_| ()),
        Err(TopologyError::StaleHandle)
    );
    assert_eq!(loop_of(&body, spoke), kept);
    assert_eq!(cycle(&body, spoke), [spoke, twin(&body, spoke)]);
}

// Halfedges that change face need p-curves on its surface, in loop order from
// the halfedge that was made or killed.
#[test]
fn halfedges_moved_to_another_surface_get_new_pcurves() {
    let marker = |u: f64| -> Arc<dyn Curve2 + Send + Sync> {
        let side = ParameterRange::new(0.0, 1.0).unwrap();
        Arc::new(Line2::new(Point2::new(u, 0.0), Vector2::new(1.0, 0.0), side).unwrap())
    };
    let z = Vector3::new(0.0, 0.0, 1.0);
    let tilted = Frame::new(A, Vector3::new(0.0, 1.0, 0.0), z, Tolerance::default()).unwrap();
    let side = ParameterRange::new(0.0, 9.0).unwrap();
    let surface = Arc::new(Plane::new(tilted, side, side, Tolerance::default()).unwrap());
    let geometry = |count: u8| {
        Some(FaceGeometry {
            surface: surface.clone(),
            pcurves: (0..count).map(|i| marker(10.0 + f64::from(i))).collect(),
        })
    };

    let (mut body, _, ab, bc) = path();
    let (ba, cb) = (twin(&body, ab), twin(&body, bc));
    let before = shape(&body);
    let (from, to) = (Corner::Before(ab), Corner::Before(cb));
    for count in [1, 3] {
        let made = body.make_edge_face(from, to, segment(A, C), geometry(count));
        assert_eq!(made, Err(TopologyError::WrongPcurveCount));
        assert_eq!(shape(&body), before);
    }
    let made = body
        .make_edge_face(from, to, segment(A, C), geometry(2))
        .unwrap();
    check_fans(&body);
    assert_eq!(pcurve_start(&body, cb), Point2::new(10.0, 0.0));
    assert_eq!(pcurve_start(&body, ba), Point2::new(11.0, 0.0));
    assert_eq!(pcurve_start(&body, ab), Point2::new(0.0, 0.0));
    let on = |body: &Body, h| {
        let face = body.faces().get(face_of(body, h)).unwrap();
        face.surface().evaluate(1.0, 0.0).unwrap()
    };
    assert_eq!(on(&body, made), A + z);
    assert_eq!(on(&body, ab), B);

    let split = shape(&body);
    for count in [1_u8, 3] {
        let pcurves = (0..count).map(|_| marker(0.0)).collect();
        let killed = body.kill_edge_face(made, Some(pcurves));
        assert_eq!(killed, Err(TopologyError::WrongPcurveCount));
        assert_eq!(shape(&body), split);
    }
    // What CB and BA had to begin with.
    let originals = vec![segment(B, C).against, segment(A, B).against];
    body.kill_edge_face(made, Some(originals)).unwrap();
    check_fans(&body);
    assert_eq!(shape(&body), before);
}

#[test]
fn face_operators_refuse_what_they_cannot_do_and_change_nothing() {
    let (mut body, outer, ab, bc) = path();
    let (ba, cb) = (twin(&body, ab), twin(&body, bc));
    let before = snapshot(&body);
    for halfedge in [ab, ba, bc, cb] {
        let killed = body.kill_edge_face(halfedge, None);
        assert_refused(&body, &before, killed, TopologyError::EdgeInsideLoop);
    }

    split(&mut body, Corner::Before(ab), Corner::Before(cb));
    let before = snapshot(&body);
    // Both start at B, on either side of the new edge.
    let (one_side, other_side) = (Corner::Before(bc), Corner::Before(ba));
    for (from, to) in [(one_side, other_side), (other_side, one_side)] {
        let made = body.make_edge_face(from, to, circle(B), None);
        assert_refused(&body, &before, made, TopologyError::CornersInDifferentLoops);
    }
    let lone = Corner::LoneVertex(outer);
    for (from, to) in [(lone, one_side), (one_side, lone), (lone, lone)] {
        let made = body.make_edge_face(from, to, circle(B), None);
        assert_refused(&body, &before, made, TopologyError::LoopHasEdges);
    }
}

#[test]
fn face_operators_refuse_stale_handles() {
    let (mut body, _, ab, bc) = path();
    body.kill_edge_vertex(bc).unwrap();
    let before = snapshot(&body);
    let (gone, live) = (Corner::Before(bc), Corner::Before(ab));
    let stale = TopologyError::StaleHandle;
    for (from, to) in [(gone, live), (live, gone)] {
        let made = body.make_edge_face(from, to, segment(A, B), None);
        assert_refused(&body, &before, made, stale);
    }
    let killed = body.kill_edge_face(bc, None);
    assert_refused(&body, &before, killed, stale);
}

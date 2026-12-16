//! Task 35: exporting analytic bodies.
//!
//! The golden files pin the bytes. The other tests read the exported file
//! back with a small reader written here and check what it says against the
//! body and against counts worked out by hand, so a golden file that was
//! regenerated from a buggy writer would still fail them.

use crate::bodies;
use crate::corpus;

use geometry::{
    BoundingBox, Circle2, Curve, CurveDerivatives, Ellipse, Frame, GeometryError, Line, Line2,
    ParameterRange, Plane, Point2, Point3, Surface, SurfaceDerivatives, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::any::Any;
use std::collections::HashSet;
use std::sync::Arc;
use step::{ExportError, ExportOptions, ShapeKind, StepError, export_body};
use topology::{
    Body, BodyKind, Corner, EdgeGeometry, Face, HalfEdge, Handle, IdSource, Loop, LoopBoundary,
    StableId,
};

// A reader for the exporter's own output.

#[derive(Debug, Clone, PartialEq)]
enum V {
    Ref(u32),
    Int(i64),
    Real(f64),
    Str(String),
    Enum(String),
    List(Vec<V>),
    Unset,
    Derived,
    Typed(String, Box<V>),
}

#[derive(Debug)]
struct Inst {
    id: u32,
    keyword: String,
    args: Vec<V>,
}

impl Inst {
    fn r(&self, i: usize) -> u32 {
        match &self.args[i] {
            V::Ref(n) => *n,
            other => panic!("#{} argument {i} is {other:?}, not a reference", self.id),
        }
    }

    fn s(&self, i: usize) -> &str {
        match &self.args[i] {
            V::Str(s) => s,
            other => panic!("#{} argument {i} is {other:?}, not a string", self.id),
        }
    }

    fn flag(&self, i: usize) -> bool {
        match &self.args[i] {
            V::Enum(e) if e == "T" => true,
            V::Enum(e) if e == "F" => false,
            other => panic!("#{} argument {i} is {other:?}, not a boolean", self.id),
        }
    }

    fn list(&self, i: usize) -> &[V] {
        match &self.args[i] {
            V::List(items) => items,
            other => panic!("#{} argument {i} is {other:?}, not a list", self.id),
        }
    }

    fn refs(&self, i: usize) -> Vec<u32> {
        self.list(i)
            .iter()
            .map(|v| match v {
                V::Ref(n) => *n,
                other => panic!("#{} has {other:?} in a list of references", self.id),
            })
            .collect()
    }

    fn reals(&self, i: usize) -> Vec<f64> {
        self.list(i)
            .iter()
            .map(|v| match v {
                V::Real(x) => *x,
                other => panic!("#{} has {other:?} in a list of reals", self.id),
            })
            .collect()
    }

    fn real(&self, i: usize) -> f64 {
        match &self.args[i] {
            V::Real(x) => *x,
            other => panic!("#{} argument {i} is {other:?}, not a real", self.id),
        }
    }
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> u8 {
        self.text[self.at]
    }

    fn eat(&mut self, c: u8) {
        assert_eq!(self.peek(), c, "at byte {}", self.at);
        self.at += 1;
    }

    fn digits(&mut self) -> &str {
        let start = self.at;
        while self.at < self.text.len() && !b",()'$*;".contains(&self.text[self.at]) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).unwrap()
    }

    fn value(&mut self) -> V {
        match self.peek() {
            b'#' => {
                self.at += 1;
                V::Ref(self.digits().parse().unwrap())
            }
            b'\'' => {
                self.at += 1;
                let mut out = String::new();
                loop {
                    let c = self.peek();
                    self.at += 1;
                    if c == b'\'' {
                        if self.at < self.text.len() && self.peek() == b'\'' {
                            out.push('\'');
                            self.at += 1;
                        } else {
                            return V::Str(out);
                        }
                    } else {
                        out.push(c as char);
                    }
                }
            }
            b'.' => {
                self.at += 1;
                let name = self.digits().to_string();
                let name = name.strip_suffix('.').unwrap().to_string();
                V::Enum(name)
            }
            b'$' => {
                self.at += 1;
                V::Unset
            }
            b'*' => {
                self.at += 1;
                V::Derived
            }
            b'(' => V::List(self.list()),
            b'0'..=b'9' | b'-' => {
                let token = self.digits().to_string();
                if token.contains('.') || token.contains('E') {
                    V::Real(token.parse().unwrap())
                } else {
                    V::Int(token.parse().unwrap())
                }
            }
            _ => {
                let start = self.at;
                while self.peek() != b'(' {
                    self.at += 1;
                }
                let keyword = std::str::from_utf8(&self.text[start..self.at])
                    .unwrap()
                    .to_string();
                self.eat(b'(');
                let inner = self.value();
                self.eat(b')');
                V::Typed(keyword, Box::new(inner))
            }
        }
    }

    fn list(&mut self) -> Vec<V> {
        self.eat(b'(');
        let mut items = Vec::new();
        while self.peek() != b')' {
            items.push(self.value());
            if self.peek() == b',' {
                self.at += 1;
            }
        }
        self.eat(b')');
        items
    }
}

struct File {
    insts: Vec<Inst>,
}

fn read(text: &str) -> File {
    let data = text.split("DATA;\n").nth(1).expect("a DATA section");
    let mut insts = Vec::new();
    for line in data.lines() {
        let Some(rest) = line.strip_prefix('#') else {
            continue;
        };
        let (id, body) = rest.split_once('=').unwrap();
        let id: u32 = id.parse().unwrap();
        if body.starts_with('(') {
            // A complex instance: the context's units; the tests do not need it.
            insts.push(Inst {
                id,
                keyword: String::new(),
                args: Vec::new(),
            });
            continue;
        }
        let open = body.find('(').unwrap();
        let mut reader = Reader {
            text: &body.as_bytes()[open..],
            at: 0,
        };
        let args = reader.list();
        assert_eq!(&body[open + reader.at..], ";", "line {line}");
        insts.push(Inst {
            id,
            keyword: body[..open].to_string(),
            args,
        });
    }
    File { insts }
}

impl File {
    fn all(&self, keyword: &str) -> Vec<&Inst> {
        self.insts.iter().filter(|i| i.keyword == keyword).collect()
    }

    fn count(&self, keyword: &str) -> usize {
        self.all(keyword).len()
    }

    fn get(&self, id: u32) -> &Inst {
        let inst = &self.insts[id as usize - 1];
        assert_eq!(inst.id, id);
        inst
    }

    fn only(&self, keyword: &str) -> &Inst {
        let all = self.all(keyword);
        assert_eq!(all.len(), 1, "{keyword}");
        all[0]
    }

    /// The instance of `keyword` whose name is `name`.
    fn named(&self, keyword: &str, name: &str) -> &Inst {
        let found: Vec<_> = self
            .all(keyword)
            .into_iter()
            .filter(|i| i.s(0) == name)
            .collect();
        assert_eq!(found.len(), 1, "{keyword} {name}");
        found[0]
    }

    fn point(&self, id: u32) -> Point3 {
        let p = self.get(id);
        assert_eq!(p.keyword, "CARTESIAN_POINT");
        let c = p.reals(1);
        Point3::new(c[0], c[1], c[2])
    }

    fn direction(&self, id: u32) -> Vector3 {
        let d = self.get(id);
        assert_eq!(d.keyword, "DIRECTION");
        let c = d.reals(1);
        Vector3::new(c[0], c[1], c[2])
    }

    /// The location, axis and reference direction of an AXIS2_PLACEMENT_3D.
    fn placement(&self, id: u32) -> (Point3, Vector3, Vector3) {
        let a = self.get(id);
        assert_eq!(a.keyword, "AXIS2_PLACEMENT_3D");
        (
            self.point(a.r(1)),
            self.direction(a.r(2)),
            self.direction(a.r(3)),
        )
    }

    /// The vertex point of a VERTEX_POINT.
    fn vertex_position(&self, id: u32) -> Point3 {
        let v = self.get(id);
        assert_eq!(v.keyword, "VERTEX_POINT");
        self.point(v.r(1))
    }
}

// Helpers over the kernel's bodies.

fn name(id: StableId) -> String {
    format!("rcad:{}", id.get())
}

fn options() -> ExportOptions {
    corpus::options("t")
}

fn export(body: &Body) -> String {
    export_body(body, &options()).unwrap()
}

/// The corpus bodies that are closed: the sheet has free halfedges, which a
/// file has no way to write, and so stands in as the two-sided square.
fn corpus_bodies() -> Vec<(&'static str, Body)> {
    let mut two_sided = bodies::two_sided_square().unwrap();
    two_sided.set_kind(BodyKind::Sheet);
    let mut all: Vec<_> = bodies::ALL
        .iter()
        .filter(|(n, _)| *n != "square_sheet")
        .map(|&(n, build)| (n, build().unwrap()))
        .collect();
    all.push(("two_sided_square", two_sided));
    all
}

fn near(a: Point3, b: Point3) -> bool {
    (a - b).length() < 1e-9
}

fn halfedges_of(body: &Body, bound: Handle<Loop>) -> Vec<Handle<HalfEdge>> {
    let LoopBoundary::HalfEdges(first) = body.loops().get(bound).unwrap().boundary() else {
        return Vec::new();
    };
    let mut out = vec![first];
    let mut at = body.halfedges().get(first).unwrap().next();
    while at != first {
        out.push(at);
        at = body.halfedges().get(at).unwrap().next();
    }
    out
}

fn all_loops(body: &Body) -> Vec<Handle<Loop>> {
    body.loops().iter().map(|(h, _)| h).collect()
}

// Entity counts, worked out by hand from how the corpus bodies are built.

fn counts(file: &File, expected: &[(&str, usize)]) {
    for &(keyword, n) in expected {
        assert_eq!(file.count(keyword), n, "{keyword}");
    }
}

#[test]
fn the_one_sided_sheet_has_four_corners_four_edges_and_one_face() {
    let file = read(&export(&bodies::square_sheet().unwrap()));
    counts(
        &file,
        &[
            ("VERTEX_POINT", 4),
            ("EDGE_CURVE", 4),
            ("LINE", 4),
            ("VECTOR", 4),
            ("CIRCLE", 0),
            ("ORIENTED_EDGE", 4),
            ("EDGE_LOOP", 1),
            ("VERTEX_LOOP", 0),
            ("FACE_OUTER_BOUND", 1),
            ("FACE_BOUND", 0),
            ("ADVANCED_FACE", 1),
            ("PLANE", 1),
            ("CYLINDRICAL_SURFACE", 0),
            ("OPEN_SHELL", 1),
            ("CLOSED_SHELL", 0),
            ("SHELL_BASED_SURFACE_MODEL", 1),
            ("MANIFOLD_SOLID_BREP", 0),
        ],
    );
}

#[test]
fn the_sheet_has_four_corners_four_edges_and_two_faces() {
    let mut body = bodies::two_sided_square().unwrap();
    body.set_kind(BodyKind::Sheet);
    let file = read(&export(&body));
    counts(
        &file,
        &[
            ("VERTEX_POINT", 4),
            ("EDGE_CURVE", 4),
            ("LINE", 4),
            ("VECTOR", 4),
            ("CIRCLE", 0),
            ("ORIENTED_EDGE", 8),
            ("EDGE_LOOP", 2),
            ("VERTEX_LOOP", 0),
            ("FACE_OUTER_BOUND", 2),
            ("FACE_BOUND", 0),
            ("ADVANCED_FACE", 2),
            ("PLANE", 2),
            ("CYLINDRICAL_SURFACE", 0),
            ("OPEN_SHELL", 0),
            ("CLOSED_SHELL", 1),
            ("SHELL_BASED_SURFACE_MODEL", 1),
            ("MANIFOLD_SOLID_BREP", 0),
        ],
    );
}

#[test]
fn the_box_has_eight_corners_twelve_edges_and_six_faces() {
    let file = read(&export(&bodies::unit_box().unwrap()));
    counts(
        &file,
        &[
            ("VERTEX_POINT", 8),
            ("EDGE_CURVE", 12),
            ("LINE", 12),
            ("CIRCLE", 0),
            ("ORIENTED_EDGE", 24),
            ("EDGE_LOOP", 6),
            ("VERTEX_LOOP", 0),
            ("FACE_OUTER_BOUND", 6),
            ("FACE_BOUND", 0),
            ("ADVANCED_FACE", 6),
            ("PLANE", 6),
            ("CYLINDRICAL_SURFACE", 0),
            ("OPEN_SHELL", 0),
            ("CLOSED_SHELL", 1),
            ("SHELL_BASED_SURFACE_MODEL", 0),
            ("MANIFOLD_SOLID_BREP", 1),
        ],
    );
    // Each face is a quadrilateral.
    for e in file.all("EDGE_LOOP") {
        assert_eq!(e.list(1).len(), 4);
    }
}

#[test]
fn the_cylinder_has_two_corners_three_edges_and_three_faces() {
    let file = read(&export(&bodies::cylinder().unwrap()));
    counts(
        &file,
        &[
            ("VERTEX_POINT", 2),
            ("EDGE_CURVE", 3),
            ("LINE", 1),
            ("CIRCLE", 2),
            ("ORIENTED_EDGE", 6),
            ("EDGE_LOOP", 3),
            ("FACE_OUTER_BOUND", 3),
            ("FACE_BOUND", 0),
            ("ADVANCED_FACE", 3),
            ("PLANE", 2),
            ("CYLINDRICAL_SURFACE", 1),
            ("CLOSED_SHELL", 1),
            ("MANIFOLD_SOLID_BREP", 1),
        ],
    );
    // The side's loop is the base rim, the seam up, the top rim, the seam
    // down; the caps are one rim each.
    let mut lengths: Vec<_> = file
        .all("EDGE_LOOP")
        .iter()
        .map(|e| e.list(1).len())
        .collect();
    lengths.sort();
    assert_eq!(lengths, [1, 1, 4]);
}

// Face sense.

#[test]
fn every_face_of_the_box_and_cylinder_has_sense_true() {
    for build in [bodies::unit_box, bodies::cylinder] {
        let file = read(&export(&build().unwrap()));
        for face in file.all("ADVANCED_FACE") {
            assert!(face.flag(3));
        }
    }
}

#[test]
fn the_sheet_has_one_face_and_it_faces_up() {
    let file = read(&export(&bodies::square_sheet().unwrap()));
    let senses: Vec<_> = file
        .all("ADVANCED_FACE")
        .iter()
        .map(|f| f.flag(3))
        .collect();
    assert_eq!(senses, [true]);
}

#[test]
fn the_sheet_has_one_face_each_way() {
    let mut body = bodies::two_sided_square().unwrap();
    body.set_kind(BodyKind::Sheet);
    let file = read(&export(&body));
    let senses: Vec<_> = file
        .all("ADVANCED_FACE")
        .iter()
        .map(|f| f.flag(3))
        .collect();
    assert_eq!(senses.iter().filter(|&&s| s).count(), 1);
    assert_eq!(senses.iter().filter(|&&s| !s).count(), 1);
}

#[test]
fn each_face_has_the_sense_of_its_own_face() {
    let mut body = bodies::unit_box().unwrap();
    // Flip two faces, so that "all true" cannot pass by luck.
    let faces: Vec<Handle<Face>> = body.faces().iter().map(|(h, _)| h).collect();
    body.set_face_sense(faces[1], false).unwrap();
    body.set_face_sense(faces[4], false).unwrap();
    let file = read(&export(&body));
    assert_eq!(
        file.all("ADVANCED_FACE")
            .iter()
            .filter(|f| !f.flag(3))
            .count(),
        2
    );
    for (handle, face) in body.faces().iter() {
        let id = body.faces().id(handle).unwrap();
        let written = file.named("ADVANCED_FACE", &name(id));
        assert_eq!(written.flag(3), face.same_sense());
    }
}

// Halfedge orientation.

/// Each ORIENTED_EDGE says whether its halfedge runs the way its edge's curve
/// does, which the kernel records as the edge's own halfedge.
#[test]
fn each_halfedge_is_oriented_as_the_edge_it_is_on() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        for (handle, halfedge) in body.halfedges().iter() {
            let id = body.halfedges().id(handle).unwrap();
            let written = file.named("ORIENTED_EDGE", &name(id));
            let edge = body.edges().get(halfedge.edge()).unwrap();
            assert_eq!(written.flag(4), edge.halfedge() == handle, "{n}");
            // Which edge it is on.
            let edge_id = body.edges().id(halfedge.edge()).unwrap();
            assert_eq!(file.get(written.r(3)).s(0), name(edge_id));
        }
    }
}

/// The same fact by geometry: along an open edge, a halfedge that starts at
/// the curve's start is forwards, and one that starts at its end is backwards.
#[test]
fn orientation_agrees_with_where_each_halfedge_starts() {
    for (n, body) in corpus_bodies() {
        for (handle, halfedge) in body.halfedges().iter() {
            let edge = body.edges().get(halfedge.edge()).unwrap();
            let curve = edge.curve();
            let (start, end) = (
                curve.evaluate(curve.domain().start()).unwrap(),
                curve.evaluate(curve.domain().end()).unwrap(),
            );
            if near(start, end) {
                continue; // a closed edge: both sides start in one place
            }
            let from = body.vertices().get(halfedge.origin()).unwrap().position();
            let forwards = near(from, start);
            assert!(forwards || near(from, end), "{n}");
            assert_eq!(forwards, edge.halfedge() == handle, "{n}");
        }
    }
}

/// An edge is used once each way, so each EDGE_CURVE is the subject of one
/// forward and one backward ORIENTED_EDGE, including a seam, whose two sides
/// are in one loop.
#[test]
fn each_edge_is_used_once_each_way() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        for edge in file.all("EDGE_CURVE") {
            let uses: Vec<_> = file
                .all("ORIENTED_EDGE")
                .into_iter()
                .filter(|o| o.r(3) == edge.id)
                .map(|o| o.flag(4))
                .collect();
            assert_eq!(uses.len(), 2, "{n}");
            assert!(uses.contains(&true) && uses.contains(&false), "{n}");
        }
    }
}

/// Following a loop in the file, each ORIENTED_EDGE ends where the next one
/// starts, whichever way each edge points, and the last returns to the first.
#[test]
fn every_edge_loop_is_a_closed_chain() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        for edge_loop in file.all("EDGE_LOOP") {
            let ends: Vec<(u32, u32)> = edge_loop
                .refs(1)
                .iter()
                .map(|&o| {
                    let o = file.get(o);
                    assert_eq!(o.keyword, "ORIENTED_EDGE");
                    assert_eq!(o.args[1], V::Derived);
                    assert_eq!(o.args[2], V::Derived);
                    let e = file.get(o.r(3));
                    let (start, end) = (e.r(1), e.r(2));
                    if o.flag(4) {
                        (start, end)
                    } else {
                        (end, start)
                    }
                })
                .collect();
            for i in 0..ends.len() {
                assert_eq!(ends[i].1, ends[(i + 1) % ends.len()].0, "{n}");
            }
        }
    }
}

/// An EDGE_CURVE starts and ends at the points its curve does.
#[test]
fn an_edge_curve_runs_from_its_start_vertex_to_its_end_vertex() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        for (handle, edge) in body.edges().iter() {
            let id = body.edges().id(handle).unwrap();
            let written = file.named("EDGE_CURVE", &name(id));
            assert!(written.flag(4), "{n}");
            let curve = edge.curve();
            let along = body.halfedges().get(edge.halfedge()).unwrap();
            let back = body.halfedges().get(along.twin()).unwrap();
            let at = |v| body.vertices().get(v).unwrap().position();
            assert!(
                near(file.vertex_position(written.r(1)), at(along.origin())),
                "{n}"
            );
            assert!(
                near(file.vertex_position(written.r(2)), at(back.origin())),
                "{n}"
            );
            assert!(
                near(
                    file.vertex_position(written.r(1)),
                    curve.evaluate(curve.domain().start()).unwrap()
                ),
                "{n}"
            );
        }
    }
}

/// A loop is written in the order the kernel walks it, from any halfedge.
#[test]
fn a_loop_keeps_the_kernels_order() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        for bound in all_loops(&body) {
            let id = body.loops().id(bound).unwrap();
            let kernel: Vec<String> = halfedges_of(&body, bound)
                .iter()
                .map(|&h| name(body.halfedges().id(h).unwrap()))
                .collect();
            let keyword = if kernel.is_empty() {
                "VERTEX_LOOP"
            } else {
                "EDGE_LOOP"
            };
            let written = file.named(keyword, &name(id));
            if kernel.is_empty() {
                continue;
            }
            let order: Vec<String> = written
                .refs(1)
                .iter()
                .map(|&o| file.get(o).s(0).to_string())
                .collect();
            assert_eq!(order.len(), kernel.len(), "{n}");
            let rotation = (0..kernel.len())
                .any(|k| (0..kernel.len()).all(|i| order[i] == kernel[(i + k) % kernel.len()]));
            assert!(rotation, "{n}: {order:?} is not {kernel:?} rotated");
        }
    }
}

// Names.

#[test]
fn entities_carry_the_stable_ids_of_what_they_were_made_from() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        let mut seen = HashSet::new();
        let mut check = |keyword: &str, id: StableId| {
            let written = file.named(keyword, &name(id));
            assert!(seen.insert(written.s(0).to_string()), "{n}: duplicate name");
        };
        for (h, _) in body.vertices().iter() {
            check("VERTEX_POINT", body.vertices().id(h).unwrap());
        }
        for (h, _) in body.edges().iter() {
            check("EDGE_CURVE", body.edges().id(h).unwrap());
        }
        for (h, _) in body.halfedges().iter() {
            check("ORIENTED_EDGE", body.halfedges().id(h).unwrap());
        }
        for (h, _) in body.loops().iter() {
            check("EDGE_LOOP", body.loops().id(h).unwrap());
        }
        for (h, _) in body.faces().iter() {
            check("ADVANCED_FACE", body.faces().id(h).unwrap());
        }
    }
}

#[test]
fn geometry_and_bounds_are_unnamed() {
    for (_, body) in corpus_bodies() {
        let file = read(&export(&body));
        for keyword in [
            "CARTESIAN_POINT",
            "DIRECTION",
            "VECTOR",
            "LINE",
            "CIRCLE",
            "PLANE",
            "CYLINDRICAL_SURFACE",
            "AXIS2_PLACEMENT_3D",
            "FACE_OUTER_BOUND",
            "FACE_BOUND",
        ] {
            for inst in file.all(keyword) {
                assert_eq!(inst.s(0), "", "{keyword}");
            }
        }
    }
}

// Order.

/// Faces come in the order of their stable IDs, and so does the shell's list.
#[test]
fn faces_are_written_in_stable_id_order() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        let number = |i: &Inst| {
            i.s(0)
                .strip_prefix("rcad:")
                .unwrap()
                .parse::<u64>()
                .unwrap()
        };
        let faces: Vec<_> = file
            .all("ADVANCED_FACE")
            .iter()
            .map(|f| number(f))
            .collect();
        assert!(faces.windows(2).all(|w| w[0] < w[1]), "{n}: {faces:?}");
        let shell = &file
            .insts
            .iter()
            .find(|i| i.keyword.ends_with("_SHELL"))
            .unwrap();
        let listed: Vec<_> = shell.refs(1).iter().map(|&f| number(file.get(f))).collect();
        assert_eq!(listed, faces, "{n}");
    }
}

/// A reference only ever points back, so a reader can resolve in one pass.
#[test]
fn every_reference_points_to_an_earlier_instance() {
    fn check(value: &V, at: u32) {
        match value {
            V::Ref(n) => assert!(*n < at, "#{at} refers forward to #{n}"),
            V::List(items) => items.iter().for_each(|v| check(v, at)),
            V::Typed(_, inner) => check(inner, at),
            _ => {}
        }
    }
    for (_, body) in corpus_bodies() {
        let file = read(&export(&body));
        for inst in &file.insts {
            inst.args.iter().for_each(|v| check(v, inst.id));
        }
    }
}

#[test]
fn the_same_body_gives_the_same_bytes() {
    for (n, build) in bodies::ALL {
        let a = export_body(&build().unwrap(), &corpus::options(n)).unwrap();
        let b = export_body(&build().unwrap(), &corpus::options(n)).unwrap();
        assert_eq!(a, b);
    }
}

/// Where a face sits in the arena does not decide where it is written. Here a
/// killed shell's slot is reused by a later face, so the arena lists faces out
/// of ID order; the file still lists them in ID order. This guards the
/// exporter against walking the arena, as the shell's own list happens to be
/// in ID order already.
#[test]
fn slot_reuse_does_not_change_the_output_order() {
    let uv = Point2::new;
    let square = [uv(0.0, 0.0), uv(4.0, 0.0), uv(4.0, 4.0), uv(0.0, 4.0)];
    let mut body = Body::new(IdSource::new());
    let spare = body
        .make_vertex_face_shell(Point3::new(9.0, 9.0, 0.0), plane_z0_arc())
        .unwrap();
    let lone = body
        .make_vertex_face_shell(point3(square[0]), plane_z0_arc())
        .unwrap();
    body.kill_vertex_face_shell(spare).unwrap();
    let mut last = Corner::LoneVertex(lone);
    let mut first = None;
    for pair in square.windows(2) {
        let made = body
            .make_edge_vertex(last, point3(pair[1]), segment(pair[0], pair[1]))
            .unwrap();
        first.get_or_insert(made);
        last = Corner::Before(twin(&body, made));
    }
    let closing = segment(square[3], square[0]);
    body.make_edge_face(last, Corner::Before(first.unwrap()), closing, None)
        .unwrap();
    body.set_kind(BodyKind::Sheet);

    let ids: Vec<u64> = body
        .faces()
        .iter()
        .map(|(h, _)| body.faces().id(h).unwrap().get())
        .collect();
    assert!(
        ids.windows(2).any(|w| w[0] > w[1]),
        "arena order is {ids:?}"
    );

    let file = read(&export(&body));
    let written: Vec<u64> = file
        .all("ADVANCED_FACE")
        .iter()
        .map(|f| f.s(0).strip_prefix("rcad:").unwrap().parse().unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(written, sorted);
}

/// A loop starts at its halfedge with the lowest ID, so the same loop is
/// always written the same way whichever halfedge the kernel holds for it.
#[test]
fn a_loop_starts_at_its_lowest_halfedge_id() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        for edge_loop in file.all("EDGE_LOOP") {
            let numbers: Vec<u64> = edge_loop
                .refs(1)
                .iter()
                .map(|&o| {
                    file.get(o)
                        .s(0)
                        .strip_prefix("rcad:")
                        .unwrap()
                        .parse()
                        .unwrap()
                })
                .collect();
            assert_eq!(
                numbers[0],
                *numbers.iter().min().unwrap(),
                "{n}: {numbers:?}"
            );
        }
    }
}

// The shell and the product around it.

#[test]
fn a_closed_shell_is_a_manifold_solid_brep_in_an_advanced_brep_representation() {
    for build in [bodies::unit_box, bodies::cylinder] {
        let file = read(&export(&build().unwrap()));
        let shell = file.only("CLOSED_SHELL");
        let solid = file.only("MANIFOLD_SOLID_BREP");
        assert_eq!(solid.s(0), "t");
        assert_eq!(solid.r(1), shell.id);
        let rep = file.only("ADVANCED_BREP_SHAPE_REPRESENTATION");
        assert_eq!(file.count("MANIFOLD_SURFACE_SHAPE_REPRESENTATION"), 0);
        assert!(rep.refs(1).contains(&solid.id));
        assert_eq!(file.get(rep.r(2)).keyword, "");
        assert_eq!(rep.r(2), 14, "the context from task 34");
    }
}

#[test]
fn an_open_shell_is_a_shell_based_surface_model_in_a_surface_representation() {
    let file = read(&export(&bodies::square_sheet().unwrap()));
    let shell = file.only("OPEN_SHELL");
    assert_eq!(shell.refs(1).len(), 1);
    let model = file.only("SHELL_BASED_SURFACE_MODEL");
    assert_eq!(model.refs(1), [shell.id]);
    let rep = file.only("MANIFOLD_SURFACE_SHAPE_REPRESENTATION");
    assert!(rep.refs(1).contains(&model.id));
    assert_eq!(rep.r(2), 14);
    assert_eq!(file.count("ADVANCED_BREP_SHAPE_REPRESENTATION"), 0);
}

#[test]
fn the_representation_is_tied_to_the_product_definition_shape() {
    for (_, body) in corpus_bodies() {
        let file = read(&export(&body));
        let link = file.only("SHAPE_DEFINITION_REPRESENTATION");
        assert_eq!(file.get(link.r(0)).keyword, "PRODUCT_DEFINITION_SHAPE");
        assert_eq!(link.r(0), 9);
        assert!(
            file.get(link.r(1))
                .keyword
                .ends_with("SHAPE_REPRESENTATION")
        );
        // The representation's placement is the origin, with z up.
        let rep = file.get(link.r(1));
        let placement = rep
            .refs(1)
            .into_iter()
            .find(|&i| file.get(i).keyword == "AXIS2_PLACEMENT_3D")
            .unwrap();
        let (at, axis, x) = file.placement(placement);
        assert_eq!(
            (at, axis, x),
            (
                Point3::new(0.0, 0.0, 0.0),
                Vector3::new(0.0, 0.0, 1.0),
                Vector3::new(1.0, 0.0, 0.0)
            )
        );
    }
}

#[test]
fn a_file_starts_with_the_header_the_options_give() {
    let text = export(&bodies::unit_box().unwrap());
    assert!(text.starts_with("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('rcad corpus: t'),'2;1');\nFILE_NAME('t.stp','2026-01-02T03:04:05',"));
    assert!(text.contains(
        "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 7 1 4 }'));"
    ));
    assert!(text.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));
    assert!(text.contains("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-5),"));
}

// Geometry.

#[test]
fn a_plane_is_written_with_its_normal_as_its_axis() {
    for (n, body) in corpus_bodies() {
        let file = read(&export(&body));
        for (handle, face) in body.faces().iter() {
            let id = body.faces().id(handle).unwrap();
            let written = file.named("ADVANCED_FACE", &name(id));
            let surface = file.get(written.r(2));
            if surface.keyword != "PLANE" {
                continue;
            }
            let (_, axis, _) = file.placement(surface.r(1));
            // The surface normal is S_u x S_v, which STEP's axis must match.
            let normal = face.surface().normal(0.0, 0.0).unwrap();
            assert!(
                (axis - normal).length() < 1e-12,
                "{n}: {axis:?} vs {normal:?}"
            );
        }
    }
}

#[test]
fn the_cylinder_is_written_with_its_axis_radius_and_rims() {
    let file = read(&export(&bodies::cylinder().unwrap()));
    let surface = file.only("CYLINDRICAL_SURFACE");
    assert_eq!(surface.real(2), 1.0);
    let (at, axis, x) = file.placement(surface.r(1));
    assert_eq!(at, Point3::new(0.0, 0.0, 0.0));
    assert_eq!(axis, Vector3::new(0.0, 0.0, 1.0));
    assert_eq!(x, Vector3::new(1.0, 0.0, 0.0));
    // Rims at z = 0 and z = 2, about the cylinder's axis.
    let mut heights: Vec<f64> = file
        .all("CIRCLE")
        .iter()
        .map(|c| {
            assert_eq!(c.real(2), 1.0);
            let (centre, axis, _) = file.placement(c.r(1));
            assert_eq!((centre.x, centre.y), (0.0, 0.0));
            assert_eq!(axis.x, 0.0);
            assert_eq!(axis.y, 0.0);
            centre.z
        })
        .collect();
    heights.sort_by(f64::total_cmp);
    assert_eq!(heights, [0.0, 2.0]);
}

#[test]
fn a_line_is_a_point_and_a_unit_vector() {
    let file = read(&export(&bodies::unit_box().unwrap()));
    for line in file.all("LINE") {
        let vector = file.get(line.r(2));
        assert_eq!(vector.keyword, "VECTOR");
        assert_eq!(vector.real(2), 1.0);
        assert!((file.direction(vector.r(1)).length() - 1.0).abs() < 1e-12);
    }
}

/// Reversing one face reverses only that face, whichever surface it is on:
/// a cylinder's wall is written inward by its flag, not by another surface.
#[test]
fn reversing_one_face_changes_only_that_face() {
    let reference = bodies::cylinder().unwrap();
    let faces: Vec<Handle<Face>> = reference.faces().iter().map(|(h, _)| h).collect();
    for flipped in 0..faces.len() {
        let mut body = bodies::cylinder().unwrap();
        let faces: Vec<Handle<Face>> = body.faces().iter().map(|(h, _)| h).collect();
        body.set_face_sense(faces[flipped], false).unwrap();
        let file = read(&export(&body));
        for (i, &face) in faces.iter().enumerate() {
            let written = file.named("ADVANCED_FACE", &name(body.faces().id(face).unwrap()));
            assert_eq!(written.flag(3), i != flipped);
        }
        assert_eq!(file.count("CYLINDRICAL_SURFACE"), 1);
    }
}

// A lone vertex.

fn lone_vertex_body() -> Body {
    let mut body = Body::new(IdSource::new());
    body.make_vertex_face_shell(Point3::new(1.0, 2.0, 3.0), plane_z0_arc())
        .unwrap();
    body
}

#[test]
fn a_loop_of_one_vertex_is_a_vertex_loop() {
    let mut body = lone_vertex_body();
    body.set_kind(BodyKind::Sheet);
    let file = read(&export(&body));
    counts(
        &file,
        &[
            ("VERTEX_POINT", 1),
            ("VERTEX_LOOP", 1),
            ("EDGE_LOOP", 0),
            ("EDGE_CURVE", 0),
            ("ORIENTED_EDGE", 0),
            ("FACE_OUTER_BOUND", 1),
            ("ADVANCED_FACE", 1),
            // A sheet with no free halfedge: the face's one loop has no edge.
            ("OPEN_SHELL", 0),
            ("CLOSED_SHELL", 1),
        ],
    );
    let vertex_loop = file.only("VERTEX_LOOP");
    let vertex = file.get(vertex_loop.r(1));
    assert_eq!(vertex.keyword, "VERTEX_POINT");
    assert_eq!(file.vertex_position(vertex.id), Point3::new(1.0, 2.0, 3.0));
    let (loop_handle, _) = body.loops().iter().next().unwrap();
    assert_eq!(
        vertex_loop.s(0),
        name(body.loops().id(loop_handle).unwrap())
    );
    // The bound points at the loop, the right way round.
    let bound = file.only("FACE_OUTER_BOUND");
    assert_eq!(bound.r(1), vertex_loop.id);
    assert!(bound.flag(2));
}

// A hole.

fn point3(p: Point2) -> Point3 {
    Point3::new(p.u, p.v, 0.0)
}

fn segment(from: Point2, to: Point2) -> EdgeGeometry {
    let (a, b) = (point3(from), point3(to));
    let length = (b - a).length();
    let velocity = Vector2::new((to.u - from.u) / length, (to.v - from.v) / length);
    let pcurve =
        Arc::new(Line2::new(from, velocity, ParameterRange::new(0.0, length).unwrap()).unwrap());
    EdgeGeometry {
        curve: Arc::new(Line::between(a, b, Tolerance::default()).unwrap()),
        along: pcurve.clone(),
        against: pcurve,
    }
}

fn twin(body: &Body, h: Handle<HalfEdge>) -> Handle<HalfEdge> {
    body.halfedges().get(h).unwrap().twin()
}

fn face_of(body: &Body, h: Handle<HalfEdge>) -> Handle<Face> {
    let bound = body.halfedges().get(h).unwrap().parent_loop().unwrap();
    body.loops().get(bound).unwrap().face()
}

/// A square sheet in the plane z = 0 with a triangular hole in its upper face.
/// Returns the body and the face with the hole.
fn holed_sheet() -> (Body, Handle<Face>) {
    let uv = Point2::new;
    let square = [uv(0.0, 0.0), uv(4.0, 0.0), uv(4.0, 4.0), uv(0.0, 4.0)];
    let ring = [uv(1.0, 1.0), uv(2.0, 1.0), uv(1.5, 2.0)];
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(point3(square[0]), plane_z0_arc())
        .unwrap();
    let mut last = Corner::LoneVertex(lone);
    let mut sides = Vec::new();
    for pair in square.windows(2) {
        let made = body
            .make_edge_vertex(last, point3(pair[1]), segment(pair[0], pair[1]))
            .unwrap();
        last = Corner::Before(twin(&body, made));
        sides.push(made);
    }
    let closing = segment(square[3], square[0]);
    let made = body
        .make_edge_face(last, Corner::Before(sides[0]), closing, None)
        .unwrap();
    let (face, far) = (face_of(&body, made), face_of(&body, twin(&body, made)));
    // The ring is joined to the square by a bridge, then cut off as a hole.
    let corner = {
        let LoopBoundary::HalfEdges(h) = body
            .loops()
            .get(body.faces().get(face).unwrap().outer_loop())
            .unwrap()
            .boundary()
        else {
            panic!("a loop with edges");
        };
        h
    };
    let from = {
        let o = body.halfedges().get(corner).unwrap().origin();
        let p = body.vertices().get(o).unwrap().position();
        uv(p.x, p.y)
    };
    let bridge = body
        .make_edge_vertex(
            Corner::Before(corner),
            point3(ring[0]),
            segment(from, ring[0]),
        )
        .unwrap();
    let at = Corner::Before(twin(&body, bridge));
    let first = body
        .make_edge_vertex(at, point3(ring[1]), segment(ring[0], ring[1]))
        .unwrap();
    let at = Corner::Before(twin(&body, first));
    let second = body
        .make_edge_vertex(at, point3(ring[2]), segment(ring[1], ring[2]))
        .unwrap();
    let (a, b) = (Corner::Before(twin(&body, second)), Corner::Before(first));
    body.make_edge_face(a, b, segment(ring[2], ring[0]), None)
        .unwrap();
    body.kill_edge_make_hole(bridge).unwrap();
    body.set_face_sense(far, false).unwrap();
    (body, face)
}

#[test]
fn a_hole_is_a_face_bound_after_the_outer_bound() {
    let (mut body, face) = holed_sheet();
    body.set_kind(BodyKind::Sheet);
    let file = read(&export(&body));
    counts(
        &file,
        &[
            // Four corners, three on the ring; the bridge is gone.
            ("VERTEX_POINT", 7),
            ("EDGE_CURVE", 7),
            ("ORIENTED_EDGE", 14),
            ("EDGE_LOOP", 4),
            ("FACE_OUTER_BOUND", 3),
            ("FACE_BOUND", 1),
            ("ADVANCED_FACE", 3),
            ("OPEN_SHELL", 0),
            ("CLOSED_SHELL", 1),
        ],
    );
    let kernel_face = body.faces().get(face).unwrap();
    let written = file.named("ADVANCED_FACE", &name(body.faces().id(face).unwrap()));
    let bounds = written.refs(1);
    assert_eq!(bounds.len(), 2);
    let (outer, inner) = (file.get(bounds[0]), file.get(bounds[1]));
    assert_eq!(outer.keyword, "FACE_OUTER_BOUND");
    assert_eq!(inner.keyword, "FACE_BOUND");
    assert!(outer.flag(2) && inner.flag(2));
    let outer_loop = body.faces().get(face).unwrap().outer_loop();
    let hole = kernel_face.inner_loops()[0];
    let outer_written = file.get(outer.r(1));
    let hole_written = file.get(inner.r(1));
    assert_eq!(
        outer_written.s(0),
        name(body.loops().id(outer_loop).unwrap())
    );
    assert_eq!(hole_written.s(0), name(body.loops().id(hole).unwrap()));
    assert_eq!(outer_written.list(1).len(), 4);
    assert_eq!(hole_written.list(1).len(), 3);
    // The ring is clockwise in the face's (u, v), so its triangle is not the
    // face's outer loop: its three corners are the ring's.
    let corners: Vec<_> = hole_written
        .refs(1)
        .iter()
        .map(|&o| {
            let e = file.get(file.get(o).r(3));
            let start = if file.get(o).flag(4) { e.r(1) } else { e.r(2) };
            file.vertex_position(start)
        })
        .collect();
    for p in &corners {
        assert!(
            [(1.0, 1.0), (2.0, 1.0), (1.5, 2.0)]
                .iter()
                .any(|&(x, y)| near(*p, Point3::new(x, y, 0.0)))
        );
    }
}

// Shapes the file has no entity for.

/// A line of a type `records` doesn't know.
struct Anonymous(Line);

impl Curve for Anonymous {
    fn moved(
        &self,
        _: &geometry::RigidTransform,
    ) -> Result<std::sync::Arc<dyn geometry::Curve + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not moved in this test")
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn domain(&self) -> ParameterRange {
        self.0.domain()
    }
    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        self.0.evaluate(u)
    }
    fn derivatives(&self, u: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        self.0.derivatives(u, order)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.0.bounding_box()
    }

    fn restricted(
        &self,
        _: geometry::ParameterRange,
        _: numeric::Tolerance,
    ) -> Result<std::sync::Arc<dyn Curve + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not restricted in this test")
    }
}

/// A plane of a type `records` doesn't know.
struct AnonymousPlane(Plane);

impl Surface for AnonymousPlane {
    fn moved(
        &self,
        _: &geometry::RigidTransform,
    ) -> Result<std::sync::Arc<dyn geometry::Surface + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not moved in this test")
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn u_domain(&self) -> ParameterRange {
        self.0.u_domain()
    }
    fn v_domain(&self) -> ParameterRange {
        self.0.v_domain()
    }
    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.0.evaluate(u, v)
    }
    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.0.derivatives(u, v, order)
    }
    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.0.normal(u, v)
    }
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.0.bounding_box()
    }
}

fn plane_z0_arc() -> Arc<dyn Surface + Send + Sync> {
    Arc::new(plane_z0())
}

fn plane_z0() -> Plane {
    let t = Tolerance::default();
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    let range = ParameterRange::new(-10.0, 10.0).unwrap();
    Plane::new(frame, range, range, t).unwrap()
}

#[test]
fn a_curve_with_no_record_is_an_error_naming_its_edge() {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), plane_z0_arc())
        .unwrap();
    let (a, b) = (Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0));
    let pcurve = Arc::new(
        Line2::new(
            Point2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            ParameterRange::new(0.0, 1.0).unwrap(),
        )
        .unwrap(),
    );
    let geometry = EdgeGeometry {
        curve: Arc::new(Anonymous(
            Line::between(a, b, Tolerance::default()).unwrap(),
        )),
        along: pcurve.clone(),
        against: pcurve,
    };
    let made = body
        .make_edge_vertex(Corner::LoneVertex(lone), b, geometry)
        .unwrap();
    let edge = body
        .edges()
        .id(body.halfedges().get(made).unwrap().edge())
        .unwrap();
    let error = export_body(&body, &options()).unwrap_err();
    assert_eq!(
        error,
        ExportError::NoRecord {
            kind: ShapeKind::Curve,
            id: edge
        }
    );
    assert!(error.to_string().contains("curve"));
}

// An ellipse has a record, but the file has no entity for it yet.
#[test]
fn an_ellipse_is_unsupported_and_the_error_names_its_edge() {
    let t = Tolerance::default();
    let turn = ParameterRange::FULL_TURN;
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    // Export does not read the p-curve, so a circle will do.
    let pcurve = Arc::new(
        Circle2::new(
            Point2::new(0.0, 0.0),
            Vector2::new(3.0, 0.0),
            Winding::CounterClockwise,
            turn,
        )
        .unwrap(),
    );
    let geometry = EdgeGeometry {
        curve: Arc::new(Ellipse::new(frame, 3.0, 2.0, turn, t).unwrap()),
        along: pcurve.clone(),
        against: pcurve,
    };
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(Point3::new(3.0, 0.0, 0.0), plane_z0_arc())
        .unwrap();
    let lone = Corner::LoneVertex(lone);
    let made = body.make_edge_face(lone, lone, geometry, None).unwrap();
    let edge = body
        .edges()
        .id(body.halfedges().get(made).unwrap().edge())
        .unwrap();
    let error = export_body(&body, &options()).unwrap_err();
    assert_eq!(
        error,
        ExportError::Unsupported {
            kind: ShapeKind::Curve,
            shape: "Ellipse",
            id: edge
        }
    );
    assert_eq!(
        error.to_string(),
        format!(
            "the curve of edge {} is of type Ellipse, which export cannot write yet",
            edge.get()
        )
    );
}

#[test]
fn an_unsupported_surface_is_named_by_its_face() {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), plane_z0_arc())
        .unwrap();
    let face = body
        .faces()
        .id(body.loops().get(lone).unwrap().face())
        .unwrap();
    let error = ExportError::Unsupported {
        kind: ShapeKind::Surface,
        shape: "Cone",
        id: face,
    };
    assert_eq!(
        error.to_string(),
        format!(
            "the surface of face {} is of type Cone, which export cannot write yet",
            face.get()
        )
    );
}

#[test]
fn a_surface_with_no_record_is_an_error_naming_its_face() {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(
            Point3::new(0.0, 0.0, 0.0),
            Arc::new(AnonymousPlane(plane_z0())),
        )
        .unwrap();
    let face = body
        .faces()
        .id(body.loops().get(lone).unwrap().face())
        .unwrap();
    let error = export_body(&body, &options()).unwrap_err();
    assert_eq!(
        error,
        ExportError::NoRecord {
            kind: ShapeKind::Surface,
            id: face
        }
    );
    assert!(error.to_string().contains("surface"));
}

// Bodies that are not one shell.

#[test]
fn a_body_with_no_faces_has_nothing_to_write() {
    let body = Body::new(IdSource::new());
    assert_eq!(export_body(&body, &options()), Err(ExportError::NoShell));
}

#[test]
fn a_body_with_two_shells_is_refused() {
    let mut body = Body::new(IdSource::new());
    for z in [0.0, 5.0] {
        body.make_vertex_face_shell(Point3::new(0.0, 0.0, z), plane_z0_arc())
            .unwrap();
    }
    assert_eq!(
        export_body(&body, &options()),
        Err(ExportError::SolidWithoutVolume)
    );
}

// Options.

#[test]
fn bad_options_are_step_errors_and_write_nothing() {
    let body = bodies::unit_box().unwrap();
    let mut bad = options();
    bad.length_uncertainty_mm = 0.0;
    assert_eq!(
        export_body(&body, &bad),
        Err(ExportError::Step(StepError::InvalidUncertainty {
            value: 0.0
        }))
    );
    let mut bad = options();
    bad.time_stamp = "yesterday".to_string();
    assert!(matches!(
        export_body(&body, &bad),
        Err(ExportError::Step(StepError::InvalidTimestamp { .. }))
    ));
}

#[test]
fn the_product_name_and_id_are_escaped() {
    let mut o = options();
    o.product.name = "it's".to_string();
    let text = export_body(&bodies::unit_box().unwrap(), &o).unwrap();
    assert!(text.contains("MANIFOLD_SOLID_BREP('it''s',"));
}

// Golden files.

#[test]
fn the_sheet_matches_its_golden_file() {
    let body = bodies::square_sheet().unwrap();
    let text = export_body(&body, &corpus::options("square_sheet")).unwrap();
    assert_eq!(text, include_str!("golden/square_sheet.stp"));
}

#[test]
fn the_box_matches_its_golden_file() {
    let body = bodies::unit_box().unwrap();
    let text = export_body(&body, &corpus::options("box")).unwrap();
    assert_eq!(text, include_str!("golden/box.stp"));
}

#[test]
fn the_cylinder_matches_its_golden_file() {
    let body = bodies::cylinder().unwrap();
    let text = export_body(&body, &corpus::options("cylinder")).unwrap();
    assert_eq!(text, include_str!("golden/cylinder.stp"));
}

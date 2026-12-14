//! Task B5: the boundaries of reading open shells.
//!
//! Three thresholds are tried at, under and over: the uses of an edge in an
//! open shell and in a closed one, the free halfedges that leave a vertex
//! (accepted iff the count is `<= 1`), and the room above the highest restored
//! ID for the free halfedges (restored iff `highest + free <= u64::MAX`). Then
//! the order of the errors.
//!
//! Files are the golden `square_sheet.stp` and `box.stp` edited, or are
//! written by `Doc` below, which puts the golden header before hand-written
//! entities. Every polygon is flat in z = 0 and axis-aligned with whole
//! coordinates, so every number in a file is exact.

use geometry::Point3;
use std::collections::{HashMap, HashSet};
use step::{IdOrigin, ImportError, ImportOptions, ImportedBody, import_body};
use topology::{Body, BodyKind, Fault, IdSource};

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");
const SHEET: &str = include_str!("golden/square_sheet.stp");

const MAX: u64 = u64::MAX; // 18446744073709551615

fn import_with(text: &str, ids: IdSource) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), ids)
}

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    import_with(text, IdSource::new())
}

fn imported(text: &str) -> ImportedBody {
    match import(text) {
        Ok(body) => body,
        Err(e) => panic!("import failed: {e}"),
    }
}

fn import_error(text: &str) -> ImportError {
    match import(text) {
        Ok(_) => panic!("import succeeded"),
        Err(e) => e,
    }
}

/// `text` with `from` replaced by `to`, which must occur exactly once.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn not_paired(instance: u32) -> ImportError {
    ImportError::EdgeNotPaired { instance }
}

fn pinched(instance: u32) -> ImportError {
    ImportError::Invalid {
        fault: Fault::PinchedBoundary,
        keyword: "VERTEX_POINT".to_string(),
        instance,
    }
}

// Writing files.

/// A file under construction: the golden header, then entities numbered from
/// 15. A name is `'@k@'` until `finish`, which makes the `k`th of `n` names
/// `'rcad:<top - n + 1 + k>'`, so the last name made is the highest, `top`; or
/// `''` for every name when there is no `top`.
struct Doc {
    text: String,
    next: u32,
    named: usize,
}

impl Doc {
    fn new() -> Doc {
        let at = SHEET.find("#15=").expect("the header ends before #15");
        Doc {
            text: SHEET[..at].to_string(),
            next: 15,
            named: 0,
        }
    }

    fn add(&mut self, entity: &str) -> u32 {
        let n = self.next;
        self.next += 1;
        self.text.push_str(&format!("#{n}={entity};\n"));
        n
    }

    fn name(&mut self) -> String {
        self.named += 1;
        format!("'@{}@'", self.named - 1)
    }

    fn point(&mut self, [x, y, z]: [f64; 3]) -> u32 {
        self.add(&format!("CARTESIAN_POINT('',({x:.1},{y:.1},{z:.1}))"))
    }

    fn vertex(&mut self, at: [f64; 3]) -> u32 {
        let p = self.point(at);
        let name = self.name();
        self.add(&format!("VERTEX_POINT({name},#{p})"))
    }

    /// An axis-aligned placement at the origin, its z axis up, its x axis
    /// along `x`.
    fn placement(&mut self, x: [f64; 3]) -> u32 {
        let origin = self.point([0.0, 0.0, 0.0]);
        let z = self.add("DIRECTION('',(0.0,0.0,1.0))");
        let [a, b, c] = x;
        let x = self.add(&format!("DIRECTION('',({a:.1},{b:.1},{c:.1}))"));
        self.add(&format!("AXIS2_PLACEMENT_3D('',#{origin},#{z},#{x})"))
    }

    fn plane(&mut self) -> u32 {
        let at = self.placement([1.0, 0.0, 0.0]);
        self.add(&format!("PLANE('',#{at})"))
    }

    fn edge_curve(&mut self, from: u32, to: u32, curve: u32) -> u32 {
        let name = self.name();
        self.add(&format!("EDGE_CURVE({name},#{from},#{to},#{curve},.T.)"))
    }

    fn oriented(&mut self, edge: u32, with_curve: bool) -> u32 {
        let name = self.name();
        let sense = if with_curve { ".T." } else { ".F." };
        self.add(&format!("ORIENTED_EDGE({name},*,*,#{edge},{sense})"))
    }

    /// A face of one outer bound on `surface`, its sense `.T.`.
    fn face(&mut self, uses: &[u32], surface: u32) -> u32 {
        let list: Vec<String> = uses.iter().map(|u| format!("#{u}")).collect();
        let name = self.name();
        let l = self.add(&format!("EDGE_LOOP({name},({}))", list.join(",")));
        let b = self.add(&format!("FACE_OUTER_BOUND('',#{l},.T.)"));
        let name = self.name();
        self.add(&format!("ADVANCED_FACE({name},(#{b}),#{surface},.T.)"))
    }

    /// The shell of `faces` (`OPEN_SHELL` or `CLOSED_SHELL`), the surface
    /// model, and the rest of the file.
    fn finish(mut self, keyword: &str, faces: &[u32], top: Option<u64>) -> String {
        let list: Vec<String> = faces.iter().map(|f| format!("#{f}")).collect();
        let name = self.name();
        let shell = self.add(&format!("{keyword}({name},({}))", list.join(",")));
        let model = self.add(&format!("SHELL_BASED_SURFACE_MODEL('sheet',(#{shell}))"));
        let at = self.placement([1.0, 0.0, 0.0]);
        let rep = self.add(&format!(
            "MANIFOLD_SURFACE_SHAPE_REPRESENTATION('sheet',(#{model},#{at}),#14)"
        ));
        self.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#9,#{rep})"));
        self.text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        let n = self.named as u64;
        let mut text = self.text;
        for k in 0..self.named {
            let to = match top {
                Some(top) => format!("'rcad:{}'", top - n + 1 + k as u64),
                None => "''".to_string(),
            };
            text = text.replace(&format!("'@{k}@'"), &to);
        }
        text
    }
}

/// A file of flat polygons and where its parts are.
struct Polygons {
    text: String,
    /// The VERTEX_POINT instance of each corner used, by corner index.
    vertices: HashMap<usize, u32>,
    /// The EDGE_CURVE instances, in the order the faces first meet them.
    edges: Vec<u32>,
    /// The CARTESIAN_POINT instance of each edge's line, in the same order.
    line_points: Vec<u32>,
}

/// Faces that are each a counter-clockwise polygon through `faces[i]`, whole
/// numbers of corners of `corners` apart on an axis. The first use of a pair
/// of corners makes its edge, running the way that use does, so a later use
/// the other way is the edge's twin. Every use is `.T.` when it runs with its
/// edge. Planes are `z = 0`, the faces' sense `.T.`.
fn polygons(corners: &[[i32; 2]], faces: &[&[usize]], keyword: &str, top: Option<u64>) -> Polygons {
    let mut doc = Doc::new();
    let mut vertices: HashMap<usize, u32> = HashMap::new();
    let mut made: HashMap<(usize, usize), (u32, usize)> = HashMap::new();
    let mut edges = Vec::new();
    let mut line_points = Vec::new();
    let mut built = Vec::new();
    for face in faces {
        let plane = doc.plane();
        let mut uses = Vec::new();
        for i in 0..face.len() {
            let (a, b) = (face[i], face[(i + 1) % face.len()]);
            let key = (a.min(b), a.max(b));
            let (edge, start) = match made.get(&key) {
                Some(&found) => found,
                None => {
                    let ends = [a, b].map(|c| {
                        let at = [f64::from(corners[c][0]), f64::from(corners[c][1]), 0.0];
                        *vertices.entry(c).or_insert_with(|| doc.vertex(at))
                    });
                    let [pa, pb] = [a, b].map(|c| corners[c]);
                    let (dx, dy) = (f64::from(pb[0] - pa[0]), f64::from(pb[1] - pa[1]));
                    assert!(dx == 0.0 || dy == 0.0, "an axis-aligned edge");
                    let length = dx.abs() + dy.abs();
                    let origin = doc.point([f64::from(pa[0]), f64::from(pa[1]), 0.0]);
                    let direction = doc.add(&format!(
                        "DIRECTION('',({:.1},{:.1},0.0))",
                        dx / length,
                        dy / length
                    ));
                    let vector = doc.add(&format!("VECTOR('',#{direction},{length:.1})"));
                    let line = doc.add(&format!("LINE('',#{origin},#{vector})"));
                    let edge = doc.edge_curve(ends[0], ends[1], line);
                    edges.push(edge);
                    line_points.push(origin);
                    made.insert(key, (edge, a));
                    (edge, a)
                }
            };
            uses.push(doc.oriented(edge, start == a));
        }
        built.push(doc.face(&uses, plane));
    }
    let text = doc.finish(keyword, &built, top);
    Polygons {
        text,
        vertices,
        edges,
        line_points,
    }
}

const SQUARE: [[i32; 2]; 4] = [[0, 0], [1, 0], [1, 1], [0, 1]];

/// One counter-clockwise unit square on an `OPEN_SHELL`.
fn square(top: Option<u64>) -> Polygons {
    polygons(&SQUARE, &[&[0, 1, 2, 3]], "OPEN_SHELL", top)
}

/// Two squares that share only the corner (1, 1).
const BOW_TIE: [[i32; 2]; 7] = [[0, 0], [1, 0], [1, 1], [0, 1], [2, 1], [2, 2], [1, 2]];

fn bow_tie(keyword: &str) -> Polygons {
    polygons(&BOW_TIE, &[&[0, 1, 2, 3], &[2, 4, 5, 6]], keyword, None)
}

/// A disc: one plane face on one full circle, of radius 1, from (1, 0, 0). The
/// last name made is the highest, `top`: the six names are `top-5 ..= top`.
///
/// V=1, E=1, F=1, L=1, B=1 (one free halfedge, whose `next` is itself):
/// 1 - 1 + 1 + 1 - (1 - 1) - 2 = 0.
fn disc(top: Option<u64>) -> String {
    let mut doc = Doc::new();
    let v = doc.vertex([1.0, 0.0, 0.0]);
    let at = doc.placement([1.0, 0.0, 0.0]);
    let circle = doc.add(&format!("CIRCLE('',#{at},1.0)"));
    let edge = doc.edge_curve(v, v, circle);
    let used = doc.oriented(edge, true);
    let plane = doc.plane();
    let face = doc.face(&[used], plane);
    doc.finish("OPEN_SHELL", &[face], top)
}

/// The golden box without its last face, in a surface model: a box with an
/// open top, five faces. Its four rim vertices have one free halfedge leaving
/// each; the other four vertices have none.
fn open_box() -> String {
    let text = edit(
        BOX,
        "#163=CLOSED_SHELL('rcad:3',(#54,#94,#116,#133,#150,#162));",
        "#163=OPEN_SHELL('rcad:3',(#54,#94,#116,#133,#150));",
    );
    edit(
        &text,
        "#164=MANIFOLD_SOLID_BREP('box',#163);",
        "#164=SHELL_BASED_SURFACE_MODEL('box',(#163));",
    )
}

/// SHEET with a third face, on the bound of its first, so each edge is used
/// three times. `shell` is the keyword of the shell.
fn sheet_with_a_third_use(shell: &str) -> String {
    edit(
        SHEET,
        "#67=OPEN_SHELL('rcad:3',(#54,#66));",
        &format!(
            "#75=FACE_OUTER_BOUND('',#47,.T.);\n\
             #76=ADVANCED_FACE('',(#75),#53,.F.);\n\
             #67={shell}('rcad:3',(#54,#66,#76));"
        ),
    )
}

fn sheet_of_one_face(shell: &str) -> String {
    edit(
        SHEET,
        "#67=OPEN_SHELL('rcad:3',(#54,#66));",
        &format!("#67={shell}('rcad:3',(#54));"),
    )
}

/// The golden cylinder's side face alone, in a surface model: both circles
/// are used once, the seam twice. V=2, E=3, F=1, L=1, B=2:
/// 2 - 3 + 1 + 2 - 0 - 2 = 0.
fn tube() -> String {
    let text = edit(
        CYLINDER,
        "#66=CLOSED_SHELL('rcad:3',(#47,#56,#65));",
        "#66=OPEN_SHELL('rcad:3',(#47));",
    );
    edit(
        &text,
        "#67=MANIFOLD_SOLID_BREP('cylinder',#66);",
        "#67=SHELL_BASED_SURFACE_MODEL('cylinder',(#66));",
    )
}

/// Two half annuli of radii 1 and 2 about the origin, in z = 0. Corners
/// A(2,0) B(-2,0) C(-1,0) D(1,0). Edges: outer arcs U (A to B over y>0) and
/// L (B to A under), inner arcs u (D to C over) and l (C to D under), radial
/// lines R1 (D to A) and R2 (B to C). The upper face runs U, R2, u reversed,
/// R1; the lower runs L, R1 reversed, l reversed, R2 reversed. The lower arcs
/// have their circle's x axis along -x, so each starts at its circle's angle
/// zero.
///
/// V=4, E=6, F=2, L=2, B=2 (outer circle, inner circle): 4-6+2+2-0-2 = 0.
fn annulus() -> String {
    let mut doc = Doc::new();
    let a = doc.vertex([2.0, 0.0, 0.0]);
    let b = doc.vertex([-2.0, 0.0, 0.0]);
    let c = doc.vertex([-1.0, 0.0, 0.0]);
    let d = doc.vertex([1.0, 0.0, 0.0]);
    let (plus, minus) = ([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
    let mut arc = |doc: &mut Doc, from, to, x, r: f64| {
        let at = doc.placement(x);
        let circle = doc.add(&format!("CIRCLE('',#{at},{r:.1})"));
        doc.edge_curve(from, to, circle)
    };
    let upper = arc(&mut doc, a, b, plus, 2.0);
    let lower = arc(&mut doc, b, a, minus, 2.0);
    let inner_upper = arc(&mut doc, d, c, plus, 1.0);
    let inner_lower = arc(&mut doc, c, d, minus, 1.0);
    let mut radial = |doc: &mut Doc, from, to, at: [f64; 3]| {
        let origin = doc.point(at);
        let direction = doc.add("DIRECTION('',(1.0,0.0,0.0))");
        let vector = doc.add(&format!("VECTOR('',#{direction},1.0)"));
        let line = doc.add(&format!("LINE('',#{origin},#{vector})"));
        doc.edge_curve(from, to, line)
    };
    let r1 = radial(&mut doc, d, a, [1.0, 0.0, 0.0]);
    let r2 = radial(&mut doc, b, c, [-2.0, 0.0, 0.0]);
    let uses = [
        doc.oriented(upper, true),
        doc.oriented(r2, true),
        doc.oriented(inner_upper, false),
        doc.oriented(r1, true),
        doc.oriented(lower, true),
        doc.oriented(r1, false),
        doc.oriented(inner_lower, false),
        doc.oriented(r2, false),
    ];
    let plane = doc.plane();
    let first = doc.face(&uses[..4], plane);
    let plane = doc.plane();
    let second = doc.face(&uses[4..], plane);
    doc.finish("OPEN_SHELL", &[first, second], None)
}

// Reading a body.

/// What an open body must have, by hand, from its construction.
struct Counts {
    vertices: usize,
    edges: usize,
    faces: usize,
    loops: usize,
    free: usize,
    /// Free cycles, counted by walking `next`, not from `validate()`.
    cycles: usize,
}

fn free_halfedges(body: &Body) -> Vec<topology::Handle<topology::HalfEdge>> {
    body.halfedges()
        .iter()
        .filter(|(_, h)| h.parent_loop().is_none())
        .map(|(handle, _)| handle)
        .collect()
}

/// The invariants of every accepted open body; returns the free halfedges.
fn check_open_body(
    import: &ImportedBody,
    want: Counts,
) -> Vec<topology::Handle<topology::HalfEdge>> {
    let body = &import.body;
    assert_eq!(body.kind(), BodyKind::Sheet);
    assert_eq!(body.validate(import.tolerance), Ok(()));
    assert_eq!(body.vertices().len(), want.vertices);
    assert_eq!(body.edges().len(), want.edges);
    assert_eq!(body.faces().len(), want.faces);
    assert_eq!(body.loops().len(), want.loops);
    assert_eq!(body.shells().len(), 1);

    let free = free_halfedges(body);
    assert_eq!(free.len(), want.free);
    let free_set: HashSet<_> = free.iter().copied().collect();
    let mut left_at: HashSet<_> = HashSet::new();
    for &handle in &free {
        let f = body.halfedges().get(handle).unwrap();
        assert!(f.parent_loop().is_none());
        assert!(f.pcurve().is_none());
        let t = body.halfedges().get(f.twin()).unwrap();
        assert!(
            t.parent_loop().is_some(),
            "the twin of a free halfedge has a face"
        );
        assert!(t.pcurve().is_some());
        assert_eq!(t.twin(), handle);
        assert_eq!(f.edge(), t.edge());
        // It starts where its twin ends, and ends where its twin starts.
        assert_eq!(f.origin(), body.halfedges().get(t.next()).unwrap().origin());
        let next = body.halfedges().get(f.next()).unwrap();
        assert!(
            free_set.contains(&f.next()),
            "next of a free halfedge is free"
        );
        assert_eq!(next.origin(), t.origin());
        assert_eq!(next.prev(), handle);
        assert_eq!(body.halfedges().get(f.prev()).unwrap().next(), handle);
        assert!(free_set.contains(&f.prev()));
        // At most one free halfedge leaves a vertex.
        assert!(
            left_at.insert(f.origin()),
            "two free halfedges leave a vertex"
        );
    }
    // Cycles, walking `next`.
    let mut seen: HashSet<_> = HashSet::new();
    let mut cycles = 0;
    for &start in &free {
        if seen.contains(&start) {
            continue;
        }
        cycles += 1;
        let mut at = start;
        loop {
            assert!(seen.insert(at), "a free cycle closes on its start");
            at = body.halfedges().get(at).unwrap().next();
            if at == start {
                break;
            }
        }
    }
    assert_eq!(cycles, want.cycles);
    // Euler-Poincare with B counted here: V - E + F + B - (L - F) - 2(S - G).
    let (v, e, f) = (want.vertices as i64, want.edges as i64, want.faces as i64);
    let (l, b) = (want.loops as i64, cycles as i64);
    assert_eq!(v - e + f + b - (l - f) - 2, 0);
    // A vertex's outgoing halfedge is on a face, never a free one.
    for (_, vertex) in body.vertices().iter() {
        let out = vertex.outgoing().expect("every vertex has a face");
        assert!(!free_set.contains(&out));
    }
    free
}

/// How many free halfedges leave the vertex at each position.
fn free_leaving(body: &Body) -> HashMap<[i64; 3], usize> {
    let mut by_position: HashMap<[i64; 3], usize> = HashMap::new();
    for (_, vertex) in body.vertices().iter() {
        let p: Point3 = vertex.position();
        by_position.insert([p.x as i64, p.y as i64, p.z as i64], 0);
    }
    for handle in free_halfedges(body) {
        let origin = body.halfedges().get(handle).unwrap().origin();
        let p = body.vertices().get(origin).unwrap().position();
        *by_position
            .get_mut(&[p.x as i64, p.y as i64, p.z as i64])
            .unwrap() += 1;
    }
    by_position
}

fn free_ids(import: &ImportedBody) -> Vec<u64> {
    let mut ids: Vec<u64> = import
        .body
        .record()
        .unwrap()
        .halfedges
        .iter()
        .filter(|h| h.parent_loop.is_none())
        .map(|h| h.id.get())
        .collect();
    ids.sort();
    ids
}

fn other_ids(import: &ImportedBody) -> Vec<u64> {
    let record = import.body.record().unwrap();
    let mut all: Vec<u64> = record
        .vertices
        .iter()
        .map(|r| r.id)
        .chain(
            record
                .halfedges
                .iter()
                .filter(|h| h.parent_loop.is_some())
                .map(|h| h.id),
        )
        .chain(record.edges.iter().map(|r| r.id))
        .chain(record.loops.iter().map(|r| r.id))
        .chain(record.faces.iter().map(|r| r.id))
        .chain(record.shells.iter().map(|r| r.id))
        .map(|id| id.get())
        .collect();
    all.sort();
    all
}

const SQUARE_COUNTS: Counts = Counts {
    vertices: 4,
    edges: 4,
    faces: 1,
    loops: 1,
    free: 4,
    cycles: 1,
};

// Boundary 1: the uses of an edge, in an `OPEN_SHELL`.

// One use: the edge gets a free twin. Four edges, four free halfedges.
#[test]
fn an_edge_used_once_in_an_open_shell_gets_a_free_twin() {
    let import = imported(&sheet_of_one_face("OPEN_SHELL"));
    check_open_body(&import, SQUARE_COUNTS);
    // The golden's uses all run against their edge's curve, so each edge's
    // along halfedge is the free one.
    for (handle, edge) in import.body.edges().iter() {
        let along = import.body.halfedges().get(edge.halfedge()).unwrap();
        assert!(along.parent_loop().is_none());
        assert_eq!(along.edge(), handle);
    }
}

// Where the use runs with the curve, the face's halfedge is the one along it.
#[test]
fn the_along_halfedge_is_the_one_with_the_curve() {
    let import = imported(&square(None).text);
    check_open_body(&import, SQUARE_COUNTS);
    for (_, edge) in import.body.edges().iter() {
        let along = import.body.halfedges().get(edge.halfedge()).unwrap();
        assert!(along.parent_loop().is_some());
    }
}

// Two uses, one each way: twins, no free halfedge; accepted as a sheet.
#[test]
fn an_edge_used_once_each_way_in_an_open_shell_has_no_free_twin() {
    let import = imported(SHEET);
    check_open_body(
        &import,
        Counts {
            vertices: 4,
            edges: 4,
            faces: 2,
            loops: 2,
            free: 0,
            cycles: 0,
        },
    );
}

// Two uses the same way: refused, naming the first edge.
#[test]
fn an_edge_used_twice_the_same_way_in_an_open_shell_is_refused() {
    let text = edit(
        SHEET,
        "#60=FACE_OUTER_BOUND('',#59,.T.);",
        "#60=FACE_OUTER_BOUND('',#47,.T.);",
    );
    assert_eq!(import_error(&text), not_paired(23));
}

// Three uses: refused, as before, whichever shell.
#[test]
fn an_edge_used_three_times_is_refused() {
    assert_eq!(
        import_error(&sheet_with_a_third_use("OPEN_SHELL")),
        not_paired(23)
    );
}

// The `CLOSED_SHELL`.

// One use: refused, naming that edge.
#[test]
fn an_edge_used_once_in_a_closed_shell_is_refused() {
    assert_eq!(
        import_error(&sheet_of_one_face("CLOSED_SHELL")),
        not_paired(23)
    );
    // A box in a surface model with a face missing.
    let text = edit(&open_box(), "#163=OPEN_SHELL(", "#163=CLOSED_SHELL(");
    assert!(matches!(
        import_error(&text),
        ImportError::EdgeNotPaired { .. }
    ));
}

// Two uses, opposite: accepted, a sheet with no free halfedge.
#[test]
fn an_edge_used_once_each_way_in_a_closed_shell_is_accepted() {
    let text = edit(
        SHEET,
        "#67=OPEN_SHELL('rcad:3',(#54,#66));",
        "#67=CLOSED_SHELL('rcad:3',(#54,#66));",
    );
    let import = imported(&text);
    assert_eq!(import.body.kind(), BodyKind::Sheet);
    assert!(free_halfedges(&import.body).is_empty());
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
}

#[test]
fn an_edge_used_three_times_in_a_closed_shell_is_refused() {
    assert_eq!(
        import_error(&sheet_with_a_third_use("CLOSED_SHELL")),
        not_paired(23)
    );
}

// A solid never gets a free halfedge from a file.
#[test]
fn a_solid_on_an_open_shell_is_still_malformed_with_edges_used_once() {
    let text = edit(
        BOX,
        "#163=CLOSED_SHELL('rcad:3',(#54,#94,#116,#133,#150,#162));",
        "#163=OPEN_SHELL('rcad:3',(#54,#94,#116,#133,#150));",
    );
    match import_error(&text) {
        ImportError::Malformed { instance, .. } => assert_eq!(instance, 164),
        other => panic!("{other:?}"),
    }
}

// Boundary 2: free halfedges leaving a vertex, accepted iff `<= 1`.

#[test]
fn no_free_halfedge_leaving_a_vertex_is_accepted() {
    let import = imported(&open_box());
    // Box: V=8, E=12, F=5, L=5; the rim is one cycle of 4 free halfedges.
    // 8 - 12 + 5 + 1 - 0 - 2 = 0.
    check_open_body(
        &import,
        Counts {
            vertices: 8,
            edges: 12,
            faces: 5,
            loops: 5,
            free: 4,
            cycles: 1,
        },
    );
    let counts = free_leaving(&import.body);
    assert_eq!(counts.values().filter(|&&n| n == 0).count(), 4);
    assert_eq!(counts.values().filter(|&&n| n == 1).count(), 4);
    assert!(counts.values().all(|&n| n <= 1));
}

#[test]
fn one_free_halfedge_leaving_a_vertex_is_accepted() {
    let import = imported(&square(None).text);
    let counts = free_leaving(&import.body);
    assert_eq!(counts.len(), 4);
    assert!(counts.values().all(|&n| n == 1));
}

// Two squares sharing an edge: six corners on one boundary, none pinched.
#[test]
fn a_strip_of_two_squares_is_accepted() {
    let corners = [[0, 0], [1, 0], [1, 1], [0, 1], [2, 0], [2, 1]];
    let text = polygons(
        &corners,
        &[&[0, 1, 2, 3], &[1, 4, 5, 2]],
        "OPEN_SHELL",
        None,
    )
    .text;
    let import = imported(&text);
    // V=6, E=7, F=2, L=2, B=1: 6 - 7 + 2 + 1 - 0 - 2 = 0.
    check_open_body(
        &import,
        Counts {
            vertices: 6,
            edges: 7,
            faces: 2,
            loops: 2,
            free: 6,
            cycles: 1,
        },
    );
}

// Two free halfedges leave the shared corner: refused, naming that vertex.
#[test]
fn two_free_halfedges_leaving_a_vertex_are_refused() {
    let built = bow_tie("OPEN_SHELL");
    assert_eq!(import_error(&built.text), pinched(built.vertices[&2]));
}

// Two squares that meet along a whole edge, as the bow tie's squares meet at
// a corner, are not pinched.
#[test]
fn squares_that_share_a_whole_edge_do_not_pinch() {
    let corners = [[0, 0], [1, 0], [1, 1], [0, 1], [1, 2], [0, 2]];
    let text = polygons(
        &corners,
        &[&[0, 1, 2, 3], &[3, 2, 4, 5]],
        "OPEN_SHELL",
        None,
    )
    .text;
    assert!(import(&text).is_ok());
}

// Boundary 3: the free halfedges of a body.

#[test]
fn zero_one_and_four_free_halfedges() {
    // Zero: the two-sided golden.
    let zero = imported(SHEET);
    assert!(free_halfedges(&zero.body).is_empty());
    // One: a disc on one full circle; its free halfedge's next is itself.
    let one = imported(&disc(None));
    let free = check_open_body(
        &one,
        Counts {
            vertices: 1,
            edges: 1,
            faces: 1,
            loops: 1,
            free: 1,
            cycles: 1,
        },
    );
    let f = one.body.halfedges().get(free[0]).unwrap();
    assert_eq!(f.next(), free[0]);
    assert_eq!(f.prev(), free[0]);
    // Four: a square.
    check_open_body(&imported(&square(None).text), SQUARE_COUNTS);
}

#[test]
fn a_tube_has_two_free_cycles_of_one() {
    let import = imported(&tube());
    let free = check_open_body(
        &import,
        Counts {
            vertices: 2,
            edges: 3,
            faces: 1,
            loops: 1,
            free: 2,
            cycles: 2,
        },
    );
    for handle in free {
        assert_eq!(import.body.halfedges().get(handle).unwrap().next(), handle);
    }
}

#[test]
fn an_annulus_of_two_faces_has_two_free_cycles_of_two() {
    let import = imported(&annulus());
    let free = check_open_body(
        &import,
        Counts {
            vertices: 4,
            edges: 6,
            faces: 2,
            loops: 2,
            free: 4,
            cycles: 2,
        },
    );
    // Every cycle of free halfedges has two.
    for handle in free {
        let f = import.body.halfedges().get(handle).unwrap();
        assert_ne!(f.next(), handle);
        assert_eq!(
            import.body.halfedges().get(f.next()).unwrap().next(),
            handle
        );
    }
}

// Boundary 4: room for the free halfedges' IDs.

// The disc has k = 1 free halfedge and six named entities, `top-5 ..= top`.
#[test]
fn a_free_halfedge_is_restored_one_above_the_highest_name() {
    let import = imported(&disc(Some(MAX - 1)));
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_eq!(free_ids(&import), [18446744073709551615]);
    assert_eq!(*other_ids(&import).last().unwrap(), 18446744073709551614);
}

#[test]
fn no_room_for_the_free_halfedge_gives_fresh_ids() {
    // Highest name u64::MAX: max + k = u64::MAX + 1, one over.
    let import = imported(&disc(Some(MAX)));
    assert_eq!(import.ids, IdOrigin::Fresh);
    // Every free halfedge's ID is above every other ID of the body.
    let free = free_ids(&import);
    assert_eq!(free.len(), 1);
    assert!(free[0] > *other_ids(&import).last().unwrap());
}

// Four free halfedges, 15 names (4 vertices, 4 edges, 4 halfedges, a loop, a
// face, a shell, and the 4 free ones are not named): max = top, so
// `top + 4 <= u64::MAX` iff `top <= u64::MAX - 4`.
#[test]
fn the_room_needed_is_the_number_of_free_halfedges() {
    let at = imported(&square(Some(MAX - 4)).text);
    assert_eq!(at.ids, IdOrigin::Restored);
    assert_eq!(free_ids(&at), [MAX - 3, MAX - 2, MAX - 1, MAX]);
    let over = imported(&square(Some(MAX - 3)).text);
    assert_eq!(over.ids, IdOrigin::Fresh);
    let under = imported(&square(Some(MAX - 5)).text);
    assert_eq!(under.ids, IdOrigin::Restored);
    assert_eq!(free_ids(&under), [MAX - 4, MAX - 3, MAX - 2, MAX - 1]);
}

// Free halfedges take the IDs in the order their edges are first met, which
// is the order of the edges' names here, and all lie above every other ID.
#[test]
fn free_ids_follow_the_order_edges_are_first_met() {
    let import = imported(&square(Some(100)).text);
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_eq!(free_ids(&import), [101, 102, 103, 104]);
    let record = import.body.record().unwrap();
    let mut by_id: Vec<_> = record
        .halfedges
        .iter()
        .filter(|h| h.parent_loop.is_none())
        .collect();
    by_id.sort_by_key(|h| h.id);
    let edges: Vec<u64> = by_id.iter().map(|h| h.edge.get()).collect();
    assert!(edges.windows(2).all(|w| w[0] < w[1]));
    assert!(other_ids(&import).iter().all(|&id| id <= 100));
}

// The source is left above the free halfedges' IDs.
#[test]
fn the_source_skips_past_free_ids() {
    let source = IdSource::new();
    let import = import_with(&disc(Some(10)), source.clone()).unwrap();
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_eq!(free_ids(&import), [11]);
    assert!(source.next_id().unwrap().get() > 11);
}

// The existing rule, unchanged: restored iff the source's last ID is `<` the
// lowest name. The disc's names are 5 ..= 10.
#[test]
fn a_source_past_the_lowest_name_still_gives_fresh_ids() {
    let advanced = |n: u32| {
        let source = IdSource::new();
        for _ in 0..n {
            source.next_id().unwrap();
        }
        source
    };
    let text = disc(Some(10));
    let under = import_with(&text, advanced(4)).unwrap();
    assert_eq!(under.ids, IdOrigin::Restored);
    let at = import_with(&text, advanced(5)).unwrap();
    assert_eq!(at.ids, IdOrigin::Fresh);
    let over = import_with(&text, advanced(6)).unwrap();
    assert_eq!(over.ids, IdOrigin::Fresh);
}

// With fresh IDs the same file gives the same IDs.
#[test]
fn fresh_ids_are_the_same_on_every_read() {
    let text = square(None).text;
    let all = |import: &ImportedBody| {
        let mut ids = other_ids(import);
        ids.extend(free_ids(import));
        ids
    };
    let first = imported(&text);
    let second = imported(&text);
    assert_eq!(first.ids, IdOrigin::Fresh);
    assert_eq!(all(&first), all(&second));
    // Fifteen file entities, then the four free halfedges after them.
    assert_eq!(free_ids(&first), [16, 17, 18, 19]);
    assert_eq!(other_ids(&first), (1..=15).collect::<Vec<u64>>());
}

// The golden square, one face: names 1, 5, 13, 9 (vertices), 8, 21, 16, 12
// (edges), 7, 20, 15, 11 (uses), 2 (loop), 4 (face), 3 (shell): the highest
// is 21. The free halfedges, in the order their edges (named 8, 21, 16, 12)
// are first met reading the face, are 22, 23, 24, 25.
#[test]
fn the_golden_square_gets_free_ids_above_its_highest_name() {
    let import = imported(&sheet_of_one_face("OPEN_SHELL"));
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_eq!(free_ids(&import), [22, 23, 24, 25]);
    let record = import.body.record().unwrap();
    let edge_of = |id: u64| {
        record
            .halfedges
            .iter()
            .find(|h| h.id.get() == id)
            .unwrap()
            .edge
            .get()
    };
    assert_eq!([22, 23, 24, 25].map(edge_of), [8, 21, 16, 12],);
}

// Errors and their order.

// A once-used edge in a `CLOSED_SHELL` is refused before a pinch.
#[test]
fn a_once_used_edge_in_a_closed_shell_comes_before_a_pinch() {
    let built = bow_tie("CLOSED_SHELL");
    assert_eq!(import_error(&built.text), not_paired(built.edges[0]));
}

/// `text` with the CARTESIAN_POINT `#point` moved to z = 1.
fn lift_line_point(text: &str, point: u32) -> String {
    let from = format!("#{point}=CARTESIAN_POINT('',(");
    let start = text.find(&from).unwrap() + from.len();
    let end = start + text[start..].find("))").unwrap();
    let old = &text[start..end];
    let [x, y, _]: [&str; 3] = old.split(',').collect::<Vec<_>>().try_into().unwrap();
    edit(
        text,
        &format!("{from}{old}));"),
        &format!("{from}{x},{y},1.0));"),
    )
}

// A pinch is reported before a curve that is off its surface.
#[test]
fn a_pinch_comes_before_a_curve_off_its_surface() {
    let built = bow_tie("OPEN_SHELL");
    // The line of the first edge of the second square moves up by one.
    let second = built.edges.len() / 2;
    let point = built.line_points[second];
    let lifted = lift_line_point(&built.text, point);
    assert_eq!(import_error(&lifted), pinched(built.vertices[&2]));
    // The same lift on one square, which has no pinch, is an error of
    // another kind.
    let single = square(None);
    let lifted = lift_line_point(&single.text, single.line_points[1]);
    let error = import_error(&lifted);
    assert_ne!(error, pinched(built.vertices[&2]));
    assert!(!matches!(
        error,
        ImportError::Invalid {
            fault: Fault::PinchedBoundary,
            ..
        }
    ));
}

// With several bad edges, the first met is named, which need not be the one
// of the lowest instance number.
#[test]
fn the_first_bad_edge_met_is_named() {
    // One face on a closed shell: all four edges are used once. The face's
    // loop is made to start at the use of the edge #45, so that edge is met
    // first.
    let text = edit(
        SHEET,
        "#67=OPEN_SHELL('rcad:3',(#54,#66));",
        "#67=CLOSED_SHELL('rcad:3',(#66));",
    );
    let text = edit(
        &text,
        "#59=EDGE_LOOP('rcad:17',(#55,#56,#57,#58));",
        "#59=EDGE_LOOP('rcad:17',(#56,#57,#58,#55));",
    );
    assert_eq!(import_error(&text), not_paired(45));
}

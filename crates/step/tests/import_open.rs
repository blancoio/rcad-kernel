//! Task B5: importing open shells.
//!
//! Every file here is written by hand, as a `SHELL_BASED_SURFACE_MODEL` on an
//! `OPEN_SHELL` (or, where a test says so, a `CLOSED_SHELL`), with the header
//! of `golden/two_sided_square.stp`. An edge used once in an open shell gets a
//! free twin. The counts of each body are worked out by hand in the comment
//! above its builder, and the Euler-Poincare sum is checked on them with the
//! number of free cycles `B` counted here by walking `next`, not taken from
//! `validate()`.

use crate::bodies;
use geometry::{Point2, Point3, Vector2, Vector3};
use records::{Curve2Record, CurveRecord, SurfaceRecord};
use std::collections::{BTreeMap, BTreeSet};
use step::{IdOrigin, ImportError, ImportOptions, ImportedBody, import_body};
use topology::{Body, BodyKind, BodyRecord, BoundaryRecord, Fault, IdSource, StableId};

const BOX: &str = include_str!("golden/box.stp");
const SHEET: &str = include_str!("golden/two_sided_square.stp");

fn import_with(text: &str, ids: IdSource) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), ids)
}

fn imported(text: &str) -> ImportedBody {
    match import_with(text, IdSource::new()) {
        Ok(body) => body,
        Err(e) => panic!("import failed: {e}"),
    }
}

/// `text` with `from` replaced by `to`, which must occur exactly once.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn corpus(name: &str) -> Body {
    let (_, build) = bodies::ALL
        .iter()
        .chain(&bodies::TWO_SIDED)
        .find(|(n, _)| *n == name)
        .expect("a corpus body");
    build().expect("the corpus body builds")
}

// What "equal" means: copied from `import.rs`, so each test file stands alone.

/// How far apart two numbers of a curve or surface may be. The geometry is
/// written with every bit, so differences come only from recomputing a
/// direction or a parameter, a few units in the last place.
const NEAR: f64 = 1e-12;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= NEAR
}

fn near3(a: Point3, b: Point3) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z)
}

fn near_v3(a: Vector3, b: Vector3) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z)
}

fn near2(a: Point2, b: Point2) -> bool {
    near(a.u, b.u) && near(a.v, b.v)
}

fn near_v2(a: Vector2, b: Vector2) -> bool {
    near(a.u, b.u) && near(a.v, b.v)
}

fn same_curve(a: &CurveRecord, b: &CurveRecord) -> bool {
    match (a, b) {
        (
            CurveRecord::Line {
                origin: o1,
                direction: d1,
                domain: r1,
            },
            CurveRecord::Line {
                origin: o2,
                direction: d2,
                domain: r2,
            },
        ) => {
            near3(*o1, *o2) && near_v3(*d1, *d2) && near(r1.start, r2.start) && near(r1.end, r2.end)
        }
        (
            CurveRecord::Circle {
                frame: f1,
                radius: q1,
                domain: r1,
            },
            CurveRecord::Circle {
                frame: f2,
                radius: q2,
                domain: r2,
            },
        ) => {
            near3(f1.origin, f2.origin)
                && near_v3(f1.z_axis, f2.z_axis)
                && near_v3(f1.x_axis, f2.x_axis)
                && near(*q1, *q2)
                && near(r1.start, r2.start)
                && near(r1.end, r2.end)
        }
        _ => false,
    }
}

fn same_pcurve(a: &Curve2Record, b: &Curve2Record) -> bool {
    match (a, b) {
        (
            Curve2Record::Line2 {
                origin: o1,
                velocity: v1,
                domain: r1,
            },
            Curve2Record::Line2 {
                origin: o2,
                velocity: v2,
                domain: r2,
            },
        ) => {
            near2(*o1, *o2) && near_v2(*v1, *v2) && near(r1.start, r2.start) && near(r1.end, r2.end)
        }
        (
            Curve2Record::Circle2 {
                centre: c1,
                start: s1,
                winding: w1,
                domain: r1,
            },
            Curve2Record::Circle2 {
                centre: c2,
                start: s2,
                winding: w2,
                domain: r2,
            },
        ) => {
            near2(*c1, *c2)
                && near_v2(*s1, *s2)
                && w1 == w2
                && near(r1.start, r2.start)
                && near(r1.end, r2.end)
        }
        _ => false,
    }
}

/// A surface's placement and size, without its domain: STEP's planes and
/// cylinders are unbounded, so the domain is not in the file.
fn same_surface_shape(a: &SurfaceRecord, b: &SurfaceRecord) -> bool {
    match (a, b) {
        (SurfaceRecord::Plane { frame: f1, .. }, SurfaceRecord::Plane { frame: f2, .. }) => {
            near3(f1.origin, f2.origin)
                && near_v3(f1.z_axis, f2.z_axis)
                && near_v3(f1.x_axis, f2.x_axis)
        }
        (
            SurfaceRecord::Cylinder {
                frame: f1,
                radius: r1,
                ..
            },
            SurfaceRecord::Cylinder {
                frame: f2,
                radius: r2,
                ..
            },
        ) => {
            near3(f1.origin, f2.origin)
                && near_v3(f1.z_axis, f2.z_axis)
                && near_v3(f1.x_axis, f2.x_axis)
                && near(*r1, *r2)
        }
        _ => false,
    }
}

fn ids<T>(records: &[T], id: impl Fn(&T) -> StableId) -> Vec<StableId> {
    records.iter().map(id).collect()
}

/// The halfedges of the cycle a loop names, as a set.
fn cycle(record: &BodyRecord, loop_id: StableId) -> BTreeSet<StableId> {
    record
        .halfedges
        .iter()
        .filter(|h| h.parent_loop == Some(loop_id))
        .map(|h| h.id)
        .collect()
}

/// Two bodies are equal when, entity by entity under the same stable IDs:
/// - each kind has the same IDs, so the same counts;
/// - every link is the same: a halfedge's origin, twin, next, prev, edge and
///   loop; an edge's halfedge along its curve; a loop's face; a face's shell,
///   outer loop, holes (as a set) and sense; a shell's faces (as a set);
/// - links that only pick one of several equally good entities are compared
///   by what they must satisfy: a vertex's outgoing halfedge starts at it, or
///   is absent for a lone vertex; a loop's first halfedge is in its cycle;
/// - vertex positions are bit for bit the same (the file holds every bit);
/// - curves, p-curves, and surface placements and radii agree within `NEAR`;
/// - surface domains are not compared, since the file has none, but every
///   p-curve of a face lies inside its surface's domain.
fn assert_same_body(original: &Body, imported: &Body) {
    let a = original.record().expect("the original has records");
    let b = imported.record().expect("the import has records");

    assert_eq!(ids(&a.vertices, |r| r.id), ids(&b.vertices, |r| r.id));
    assert_eq!(ids(&a.halfedges, |r| r.id), ids(&b.halfedges, |r| r.id));
    assert_eq!(ids(&a.edges, |r| r.id), ids(&b.edges, |r| r.id));
    assert_eq!(ids(&a.loops, |r| r.id), ids(&b.loops, |r| r.id));
    assert_eq!(ids(&a.faces, |r| r.id), ids(&b.faces, |r| r.id));
    assert_eq!(ids(&a.shells, |r| r.id), ids(&b.shells, |r| r.id));

    for (x, y) in a.vertices.iter().zip(&b.vertices) {
        assert_eq!(x.position, y.position, "vertex {:?}", x.id);
        assert_eq!(x.outgoing.is_some(), y.outgoing.is_some());
        if let Some(out) = y.outgoing {
            let h = b.halfedges.iter().find(|h| h.id == out).expect("outgoing");
            assert_eq!(h.origin, y.id);
        }
    }
    for (x, y) in a.halfedges.iter().zip(&b.halfedges) {
        let links = |h: &topology::HalfEdgeRecord| {
            (h.origin, h.twin, h.next, h.prev, h.edge, h.parent_loop)
        };
        assert_eq!(links(x), links(y), "halfedge {:?}", x.id);
        assert!(
            same_pcurve(x.pcurve.as_ref().unwrap(), y.pcurve.as_ref().unwrap()),
            "halfedge {:?}: {:?} and {:?}",
            x.id,
            x.pcurve,
            y.pcurve
        );
    }
    for (x, y) in a.edges.iter().zip(&b.edges) {
        assert_eq!(x.halfedge, y.halfedge, "edge {:?}", x.id);
        assert!(
            same_curve(&x.curve, &y.curve),
            "edge {:?}: {:?} and {:?}",
            x.id,
            x.curve,
            y.curve
        );
    }
    for (x, y) in a.loops.iter().zip(&b.loops) {
        assert_eq!(x.face, y.face, "loop {:?}", x.id);
        match (x.boundary, y.boundary) {
            (BoundaryRecord::Vertex(p), BoundaryRecord::Vertex(q)) => assert_eq!(p, q),
            (BoundaryRecord::HalfEdges(_), BoundaryRecord::HalfEdges(q)) => {
                assert!(cycle(&b, y.id).contains(&q));
                assert_eq!(cycle(&a, x.id), cycle(&b, y.id));
            }
            other => panic!("loop {:?} differs: {other:?}", x.id),
        }
    }
    for (x, y) in a.faces.iter().zip(&b.faces) {
        assert_eq!(x.shell, y.shell, "face {:?}", x.id);
        assert_eq!(x.outer, y.outer);
        let set = |v: &[StableId]| v.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(set(&x.inner), set(&y.inner));
        assert_eq!(x.same_sense, y.same_sense);
        assert!(
            same_surface_shape(&x.surface, &y.surface),
            "face {:?}: {:?} and {:?}",
            x.id,
            x.surface,
            y.surface
        );
    }
    for (x, y) in a.shells.iter().zip(&b.shells) {
        let set = |v: &[StableId]| v.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(set(&x.faces), set(&y.faces), "shell {:?}", x.id);
    }
    assert_pcurves_inside_surfaces(imported);
}

/// Every p-curve's ends lie in its face's surface domain, so the surface can
/// be evaluated along it.
fn assert_pcurves_inside_surfaces(body: &Body) {
    for (_, halfedge) in body.halfedges().iter() {
        // A free halfedge has no face and no p-curve.
        let Some(bound) = halfedge.parent_loop() else {
            continue;
        };
        let bound = body.loops().get(bound).unwrap();
        let surface = body.faces().get(bound.face()).unwrap().surface();
        let pcurve = halfedge.pcurve().unwrap();
        for t in [pcurve.domain().start(), pcurve.domain().end()] {
            let p = pcurve.evaluate(t).unwrap();
            assert!(
                surface.evaluate(p.u, p.v).is_ok(),
                "{p:?} is off the surface"
            );
        }
    }
}

// Writing the files.

/// The header and context of `golden/two_sided_square.stp`: entities #1 to #14.
fn header() -> String {
    let end = SHEET.find("#15=").expect("the golden file has a #15");
    SHEET[..end].to_string()
}

/// A face as written: its instance.
struct Face {
    id: usize,
}

/// A file being written. Entity names are `rcad:<n>` with `n` counting up from
/// `start + 1` in the order entities are written, or empty when `start` is
/// `None`. `last` is the highest `n` given.
struct Doc {
    lines: Vec<String>,
    next: usize,
    start: Option<u64>,
    last: u64,
}

/// A written file, and the highest name in it (0 if it has none).
struct Built {
    text: String,
    last_name: u64,
}

fn real(x: f64) -> String {
    format!("{x:?}")
}

impl Doc {
    fn new(start: Option<u64>) -> Self {
        Doc {
            lines: Vec::new(),
            next: 15,
            start,
            last: start.unwrap_or(0),
        }
    }

    fn add(&mut self, body: String) -> usize {
        let id = self.next;
        self.next += 1;
        self.lines.push(format!("#{id}={body};"));
        id
    }

    /// The next name, as the number and the quoted text.
    fn name(&mut self) -> (u64, String) {
        match self.start {
            Some(_) => {
                self.last += 1;
                (self.last, format!("'rcad:{}'", self.last))
            }
            None => (0, "''".to_string()),
        }
    }

    fn point(&mut self, p: [f64; 3]) -> usize {
        self.add(format!(
            "CARTESIAN_POINT('',({},{},{}))",
            real(p[0]),
            real(p[1]),
            real(p[2])
        ))
    }

    fn direction(&mut self, d: [f64; 3]) -> usize {
        self.add(format!(
            "DIRECTION('',({},{},{}))",
            real(d[0]),
            real(d[1]),
            real(d[2])
        ))
    }

    fn vertex(&mut self, p: [f64; 3]) -> usize {
        let point = self.point(p);
        let (_, name) = self.name();
        self.add(format!("VERTEX_POINT({name},#{point})"))
    }

    fn line(&mut self, origin: [f64; 3], d: [f64; 3]) -> usize {
        let point = self.point(origin);
        let direction = self.direction(d);
        let vector = self.add(format!("VECTOR('',#{direction},1.0)"));
        self.add(format!("LINE('',#{point},#{vector})"))
    }

    fn placement(&mut self, origin: [f64; 3], z: [f64; 3], x: [f64; 3]) -> usize {
        let point = self.point(origin);
        let z = self.direction(z);
        let x = self.direction(x);
        self.add(format!("AXIS2_PLACEMENT_3D('',#{point},#{z},#{x})"))
    }

    fn circle(&mut self, origin: [f64; 3], z: [f64; 3], x: [f64; 3], radius: f64) -> usize {
        let frame = self.placement(origin, z, x);
        self.add(format!("CIRCLE('',#{frame},{})", real(radius)))
    }

    fn edge(&mut self, from: usize, to: usize, curve: usize, same: bool) -> usize {
        let (_, name) = self.name();
        let flag = if same { ".T." } else { ".F." };
        self.add(format!("EDGE_CURVE({name},#{from},#{to},#{curve},{flag})"))
    }

    /// An `ORIENTED_EDGE`, and its name's number.
    fn oriented(&mut self, edge: usize, flag: bool) -> (usize, u64) {
        let (n, name) = self.name();
        let flag = if flag { ".T." } else { ".F." };
        (
            self.add(format!("ORIENTED_EDGE({name},*,*,#{edge},{flag})")),
            n,
        )
    }

    /// A face of one outer bound (and the `.T.`/`.F.` of that bound) listing
    /// `uses`, an `(ORIENTED_EDGE, name)` for each, on `surface`.
    fn face(
        &mut self,
        uses: &[(usize, u64)],
        bound: bool,
        surface: usize,
        same_sense: bool,
    ) -> Face {
        let list: Vec<String> = uses.iter().map(|(id, _)| format!("#{id}")).collect();
        let (_, loop_name) = self.name();
        let bound_loop = self.add(format!("EDGE_LOOP({loop_name},({}))", list.join(",")));
        let flag = if bound { ".T." } else { ".F." };
        let outer = self.add(format!("FACE_OUTER_BOUND('',#{bound_loop},{flag})"));
        let (_, name) = self.name();
        let sense = if same_sense { ".T." } else { ".F." };
        let id = self.add(format!(
            "ADVANCED_FACE({name},(#{outer}),#{surface},{sense})"
        ));
        Face { id }
    }

    fn plane(&mut self) -> usize {
        let frame = self.placement([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        self.add(format!("PLANE('',#{frame})"))
    }

    /// Ends the file with `shell_kind` ("OPEN_SHELL" or "CLOSED_SHELL") on
    /// `faces`, in the order given, in a surface model.
    fn finish(mut self, shell_kind: &str, faces: &[&Face]) -> Built {
        let list: Vec<String> = faces.iter().map(|f| format!("#{}", f.id)).collect();
        let (_, name) = self.name();
        let shell = self.add(format!("{shell_kind}({name},({}))", list.join(",")));
        let model = self.add(format!("SHELL_BASED_SURFACE_MODEL('sheet',(#{shell}))"));
        let frame = self.placement([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let shape = self.add(format!(
            "MANIFOLD_SURFACE_SHAPE_REPRESENTATION('sheet',(#{model},#{frame}),#14)"
        ));
        self.add(format!("SHAPE_DEFINITION_REPRESENTATION(#9,#{shape})"));
        let mut text = header();
        for line in &self.lines {
            text.push_str(line);
            text.push('\n');
        }
        text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        Built {
            text,
            last_name: if self.start.is_some() { self.last } else { 0 },
        }
    }
}

/// How each edge of the square is written.
#[derive(Clone, Copy, Debug)]
enum Style {
    /// The edge runs with its line, and its use too.
    With,
    /// The edge runs from the far corner against its line, and its use is
    /// `.F.`: the use runs with the line.
    WithFlipped,
    /// The edge runs against its line (`.F.` on the edge), and its use is
    /// `.T.`: the use runs against the line, so the free halfedge runs with it.
    Against,
}

const CORNERS: [[f64; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
];
const SIDES: [[f64; 3]; 4] = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, -1.0, 0.0],
];

/// The unit square in the plane z = 0 as one face of a counter-clockwise
/// loop (so normal +z), with the loop written starting at edge `first`, and,
/// if `bound_reversed`, stored backwards (uses in the opposite order, each
/// flag flipped, the bound `.F.`), which reads as the same loop.
///
/// By hand: V = 4, E = 4, F = 1, L = 1, free halfedges = 4 (each side once),
/// B = 1 (one cycle of 4), S = 1.
fn square(style: Style, first: usize, bound_reversed: bool, start: Option<u64>) -> Built {
    let mut doc = Doc::new(start);
    let v: Vec<usize> = CORNERS.iter().map(|&p| doc.vertex(p)).collect();
    let mut edges = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        edges.push(match style {
            Style::With => {
                let c = doc.line(CORNERS[i], SIDES[i]);
                doc.edge(v[i], v[j], c, true)
            }
            Style::WithFlipped => {
                let c = doc.line(CORNERS[i], SIDES[i]);
                doc.edge(v[j], v[i], c, false)
            }
            Style::Against => {
                let back = SIDES[i].map(|x| -x);
                let c = doc.line(CORNERS[j], back);
                doc.edge(v[i], v[j], c, false)
            }
        });
    }
    // The flag of the use that runs from corner i to corner i + 1.
    let flag = !matches!(style, Style::WithFlipped);
    let order: Vec<usize> = (0..4).map(|k| (first + k) % 4).collect();
    let uses: Vec<(usize, u64)> = if bound_reversed {
        order
            .iter()
            .rev()
            .map(|&i| doc.oriented(edges[i], !flag))
            .collect()
    } else {
        order
            .iter()
            .map(|&i| doc.oriented(edges[i], flag))
            .collect()
    };
    let plane = doc.plane();
    let face = doc.face(&uses, !bound_reversed, plane, true);
    doc.finish("OPEN_SHELL", &[&face])
}

/// A flat ring between radius 1 and 2 in z = 0, cut at the x axis into two
/// half-annulus faces: the upper (y >= 0) and the lower, in the shell in the
/// order `lower_first` says. Corners a = (2,0), b = (-2,0), c = (-1,0),
/// d = (1,0).
///
/// By hand: V = 4; E = 6 (outer upper and lower arcs, inner upper and lower
/// arcs, radial b-c and d-a); F = 2; L = 2; the four arcs are used once, the
/// radial lines twice, so free halfedges = 4 on B = 2 cycles (the outer
/// circle's two, the inner circle's two); S = 1.
///
/// Returns the faces' `ORIENTED_EDGE` names too: `[upper outer, upper inner,
/// lower outer, lower inner]`, the once-used uses.
fn annulus(lower_first: bool, start: Option<u64>) -> (Built, [u64; 4]) {
    let mut doc = Doc::new(start);
    let (a, b, c, d) = (
        doc.vertex([2.0, 0.0, 0.0]),
        doc.vertex([-2.0, 0.0, 0.0]),
        doc.vertex([-1.0, 0.0, 0.0]),
        doc.vertex([1.0, 0.0, 0.0]),
    );
    let up = [0.0, 0.0, 1.0];
    let east = [1.0, 0.0, 0.0];
    let outer = doc.circle([0.0; 3], up, east, 2.0);
    let inner = doc.circle([0.0; 3], up, east, 1.0);
    let outer_upper = doc.edge(a, b, outer, true); // angle 0 to pi
    let outer_lower = doc.edge(b, a, outer, true); // pi to 2 pi
    let inner_upper = doc.edge(d, c, inner, true); // 0 to pi
    let inner_lower = doc.edge(c, d, inner, true); // pi to 2 pi
    let line_b = doc.line([-2.0, 0.0, 0.0], east);
    let radial_b = doc.edge(b, c, line_b, true);
    let line_d = doc.line([1.0, 0.0, 0.0], east);
    let radial_d = doc.edge(d, a, line_d, true);
    // Upper face, counter-clockwise: a to b over the top, b to c, c to d
    // back over the top (against the inner arc), d to a.
    let upper = [
        doc.oriented(outer_upper, true),
        doc.oriented(radial_b, true),
        doc.oriented(inner_upper, false),
        doc.oriented(radial_d, true),
    ];
    let plane = doc.plane();
    let upper_face = doc.face(&upper, true, plane, true);
    // Lower face: b to a under the bottom, a to d, d to c under the bottom
    // (against the inner arc), c to b.
    let lower = [
        doc.oriented(outer_lower, true),
        doc.oriented(radial_d, false),
        doc.oriented(inner_lower, false),
        doc.oriented(radial_b, false),
    ];
    let plane = doc.plane();
    let lower_face = doc.face(&lower, true, plane, true);
    let faces: Vec<&Face> = if lower_first {
        vec![&lower_face, &upper_face]
    } else {
        vec![&upper_face, &lower_face]
    };
    let once = [upper[0].1, upper[2].1, lower[0].1, lower[2].1];
    (doc.finish("OPEN_SHELL", &faces), once)
}

/// A cylinder of radius 1 and height 2, as one face of one full turn: the
/// bottom circle, the seam up, the top circle, the seam down (as in
/// `golden/cylinder.stp`), with no end faces.
///
/// By hand: V = 2; E = 3 (two circles, one seam); F = 1; L = 1; the circles
/// are used once and the seam twice, so free halfedges = 2, each on its own
/// cycle (a closed edge's free twin is its own `next`), B = 2; S = 1.
fn tube(start: Option<u64>) -> Built {
    let mut doc = Doc::new(start);
    let v0 = doc.vertex([1.0, 0.0, 0.0]);
    let bottom = doc.circle([0.0; 3], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 1.0);
    let e0 = doc.edge(v0, v0, bottom, true);
    let v1 = doc.vertex([1.0, 0.0, 2.0]);
    let seam_line = doc.line([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let seam = doc.edge(v0, v1, seam_line, true);
    let top = doc.circle([0.0, 0.0, 2.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 1.0);
    let e1 = doc.edge(v1, v1, top, true);
    let uses = [
        doc.oriented(e0, false),
        doc.oriented(seam, true),
        doc.oriented(e1, false),
        doc.oriented(seam, false),
    ];
    let frame = doc.placement([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let surface = doc.add(format!("CYLINDRICAL_SURFACE('',#{frame},1.0)"));
    let face = doc.face(&uses, true, surface, true);
    doc.finish("OPEN_SHELL", &[&face])
}

/// A unit disc in z = 0: one plane face on one full circle edge.
///
/// By hand: V = 1, E = 1, F = 1, L = 1, free halfedges = 1 (the circle's
/// twin, whose `next` is itself), B = 1, S = 1.
fn disc(start: Option<u64>) -> Built {
    let mut doc = Doc::new(start);
    let v = doc.vertex([1.0, 0.0, 0.0]);
    let circle = doc.circle([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 1.0);
    let e = doc.edge(v, v, circle, true);
    let uses = [doc.oriented(e, true)];
    let plane = doc.plane();
    let face = doc.face(&uses, true, plane, true);
    doc.finish("OPEN_SHELL", &[&face])
}

// Checking a body.

/// What a test knows about a body by hand.
struct Counts {
    v: usize,
    e: usize,
    f: usize,
    l: usize,
    b: usize,
    free: usize,
    s: usize,
}

/// The free halfedges of a record, by ID.
fn free_ids(record: &BodyRecord) -> BTreeSet<StableId> {
    record
        .halfedges
        .iter()
        .filter(|h| h.parent_loop.is_none())
        .map(|h| h.id)
        .collect()
}

/// The number of cycles of free halfedges, found by walking `next`, after
/// checking that each walk stays on free halfedges and closes.
fn count_cycles(record: &BodyRecord) -> usize {
    let by_id: BTreeMap<StableId, &topology::HalfEdgeRecord> =
        record.halfedges.iter().map(|h| (h.id, h)).collect();
    let mut seen = BTreeSet::new();
    let mut cycles = 0;
    for start in free_ids(record) {
        if seen.contains(&start) {
            continue;
        }
        cycles += 1;
        let mut at = start;
        loop {
            assert!(seen.insert(at), "a free cycle meets itself before closing");
            let h = by_id[&at];
            assert!(h.parent_loop.is_none(), "{at:?} is free");
            let next = by_id[&h.next];
            assert!(next.parent_loop.is_none(), "next of {at:?} is on a face");
            assert_eq!(next.prev, at, "prev is the inverse of next at {at:?}");
            at = h.next;
            if at == start {
                break;
            }
        }
    }
    cycles
}

/// The point of a line at the start of its domain.
fn line_start(curve: &CurveRecord) -> Option<Point3> {
    match curve {
        CurveRecord::Line {
            origin,
            direction,
            domain,
        } => Some(Point3::new(
            origin.x + direction.x * domain.start,
            origin.y + direction.y * domain.start,
            origin.z + direction.z * domain.start,
        )),
        _ => None,
    }
}

/// Everything B5 promises about an accepted open body.
fn check_sheet(import: &ImportedBody, want: &Counts) {
    let body = &import.body;
    assert_eq!(body.kind(), BodyKind::Sheet);
    assert_eq!(body.validate(import.tolerance), Ok(()));
    let record = body.record().expect("records");
    assert_eq!(record.kind, BodyKind::Sheet);
    assert_eq!(
        (
            record.vertices.len(),
            record.edges.len(),
            record.faces.len(),
            record.loops.len(),
            record.shells.len()
        ),
        (want.v, want.e, want.f, want.l, want.s)
    );
    let free = free_ids(&record);
    assert_eq!(free.len(), want.free);
    assert_eq!(record.halfedges.len(), 2 * want.e);

    // B is counted here, and the Euler-Poincare sum is zero (genus 0).
    let cycles = count_cycles(&record);
    assert_eq!(cycles, want.b);
    let sum = want.v as i64 - want.e as i64 + want.f as i64 + cycles as i64
        - (want.l as i64 - want.f as i64)
        - 2 * want.s as i64;
    assert_eq!(sum, 0, "V - E + F + B - (L - F) - 2S");

    // The same by the typed body: a halfedge has a loop exactly when it has a
    // p-curve, and the ones without are the free ones.
    let none = body
        .halfedges()
        .iter()
        .filter(|(_, h)| h.parent_loop().is_none())
        .count();
    assert_eq!(none, want.free);
    for (_, h) in body.halfedges().iter() {
        assert_eq!(h.parent_loop().is_none(), h.pcurve().is_none());
    }

    let by_id: BTreeMap<StableId, &topology::HalfEdgeRecord> =
        record.halfedges.iter().map(|h| (h.id, h)).collect();
    for &id in &free {
        let h = by_id[&id];
        assert!(h.parent_loop.is_none() && h.pcurve.is_none(), "{id:?}");
        let twin = by_id[&h.twin];
        assert!(
            twin.parent_loop.is_some(),
            "the twin of {id:?} is on a face"
        );
        assert_eq!(twin.twin, id);
        assert_eq!(twin.edge, h.edge);
        // The free halfedge starts where its twin ends.
        let twin_destination = by_id[&twin.next].origin;
        assert_eq!(h.origin, twin_destination, "origin of {id:?}");
        // And ends where its twin starts: the next free halfedge leaves there.
        assert_eq!(by_id[&h.next].origin, twin.origin, "next of {id:?}");
    }
    // Every other halfedge is on a face with a p-curve and a twin on a face
    // or a free halfedge, and every vertex's outgoing halfedge is on a face.
    for h in record.halfedges.iter().filter(|h| !free.contains(&h.id)) {
        assert!(h.parent_loop.is_some() && h.pcurve.is_some(), "{:?}", h.id);
    }
    for v in &record.vertices {
        if let Some(out) = v.outgoing {
            assert_eq!(by_id[&out].origin, v.id);
            assert!(by_id[&out].parent_loop.is_some(), "outgoing is on a face");
        }
    }
    // Each edge's along halfedge is one of its two, and for a line it starts
    // where the line does: the halfedge that runs with the curve.
    let position = |id: StableId| {
        record
            .vertices
            .iter()
            .find(|v| v.id == id)
            .expect("a vertex")
            .position
    };
    for edge in &record.edges {
        let along = by_id[&edge.halfedge];
        assert_eq!(along.edge, edge.id);
        if let Some(start) = line_start(&edge.curve) {
            let at = position(along.origin);
            assert!(
                near3(at, start),
                "edge {:?} runs from {at:?}, its line starts at {start:?}",
                edge.id
            );
        }
    }
}

// The oracles.

#[test]
fn a_square_of_one_face_is_a_sheet_with_four_free_halfedges() {
    let import = imported(&square(Style::With, 0, false, Some(0)).text);
    let want = Counts {
        v: 4,
        e: 4,
        f: 1,
        l: 1,
        b: 1,
        free: 4,
        s: 1,
    };
    check_sheet(&import, &want);
    assert_eq!(import.ids, IdOrigin::Restored);
    // The square's one cycle runs round the same corners as its face, the
    // other way.
    let record = import.body.record().unwrap();
    assert_eq!(count_cycles(&record), 1);
}

#[test]
fn an_annulus_of_two_faces_has_two_free_cycles() {
    for lower_first in [false, true] {
        let (built, _) = annulus(lower_first, Some(0));
        let want = Counts {
            v: 4,
            e: 6,
            f: 2,
            l: 2,
            b: 2,
            free: 4,
            s: 1,
        };
        check_sheet(&imported(&built.text), &want);
    }
}

#[test]
fn a_tube_has_a_free_halfedge_on_each_circle() {
    let import = imported(&tube(Some(0)).text);
    let want = Counts {
        v: 2,
        e: 3,
        f: 1,
        l: 1,
        b: 2,
        free: 2,
        s: 1,
    };
    check_sheet(&import, &want);
    // Each cycle is one halfedge whose `next` is itself: a closed edge.
    let record = import.body.record().unwrap();
    for h in record.halfedges.iter().filter(|h| h.parent_loop.is_none()) {
        assert_eq!(h.next, h.id);
        assert_eq!(h.prev, h.id);
    }
}

#[test]
fn a_disc_has_one_free_halfedge_that_follows_itself() {
    let import = imported(&disc(Some(0)).text);
    let want = Counts {
        v: 1,
        e: 1,
        f: 1,
        l: 1,
        b: 1,
        free: 1,
        s: 1,
    };
    check_sheet(&import, &want);
    let record = import.body.record().unwrap();
    let h = record
        .halfedges
        .iter()
        .find(|h| h.parent_loop.is_none())
        .unwrap();
    assert_eq!((h.next, h.prev), (h.id, h.id));
    assert_eq!(h.origin, record.vertices[0].id);
}

#[test]
fn the_same_bodies_import_with_no_names() {
    let (annulus, _) = annulus(false, None);
    for text in [
        square(Style::With, 0, false, None).text,
        annulus.text,
        tube(None).text,
        disc(None).text,
    ] {
        let import = imported(&text);
        assert_eq!(import.ids, IdOrigin::Fresh);
        assert_eq!(import.body.kind(), BodyKind::Sheet);
        assert_eq!(import.body.validate(import.tolerance), Ok(()));
    }
}

// Which side runs with the curve.

#[test]
fn the_free_halfedge_runs_with_the_curve_when_the_face_runs_against_it() {
    for style in [Style::With, Style::WithFlipped, Style::Against] {
        let import = imported(&square(style, 0, false, Some(0)).text);
        let want = Counts {
            v: 4,
            e: 4,
            f: 1,
            l: 1,
            b: 1,
            free: 4,
            s: 1,
        };
        check_sheet(&import, &want);
        let record = import.body.record().unwrap();
        let free = free_ids(&record);
        for edge in &record.edges {
            let along_is_free = free.contains(&edge.halfedge);
            assert_eq!(
                along_is_free,
                matches!(style, Style::Against),
                "{style:?}: edge {:?}",
                edge.id
            );
        }
    }
}

// Writing the same square another way gives the same body.

#[test]
fn the_square_is_the_same_wherever_its_loop_starts_and_however_it_is_written() {
    let styles = [Style::With, Style::WithFlipped, Style::Against];
    let want = Counts {
        v: 4,
        e: 4,
        f: 1,
        l: 1,
        b: 1,
        free: 4,
        s: 1,
    };
    for style in styles {
        for first in 0..4 {
            for bound_reversed in [false, true] {
                let built = square(style, first, bound_reversed, Some(0));
                let import = imported(&built.text);
                check_sheet(&import, &want);
                let record = import.body.record().unwrap();
                // Whatever the writing, the face's p-curves lie in the plane
                // and the face is one loop of four halfedges.
                let face_halfedges = record
                    .halfedges
                    .iter()
                    .filter(|h| h.parent_loop.is_some())
                    .count();
                assert_eq!(face_halfedges, 4, "{style:?} {first} {bound_reversed}");
            }
        }
    }
}

// The kind.

#[test]
fn the_kind_follows_the_model_and_not_the_shell() {
    // A solid on a closed shell.
    assert_eq!(imported(BOX).body.kind(), BodyKind::Solid);
    // The same shell in a surface model is a closed sheet.
    let in_model = edit(
        BOX,
        "#164=MANIFOLD_SOLID_BREP('box',#163);",
        "#164=SHELL_BASED_SURFACE_MODEL('box',(#163));",
    );
    let import = imported(&in_model);
    assert_eq!(import.body.kind(), BodyKind::Sheet);
    assert_eq!(free_ids(&import.body.record().unwrap()).len(), 0);
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
    // A solid brep on an open shell is still refused.
    let text = disc(Some(0)).text;
    let at = text.find("SHELL_BASED_SURFACE_MODEL('sheet',(#").unwrap();
    let rest = &text[at + "SHELL_BASED_SURFACE_MODEL('sheet',(#".len()..];
    let shell: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let text = edit(
        &text,
        &format!("SHELL_BASED_SURFACE_MODEL('sheet',(#{shell}))"),
        &format!("MANIFOLD_SOLID_BREP('sheet',#{shell})"),
    );
    let file = step::read(text.as_bytes()).unwrap();
    assert!(matches!(
        import_body(&file, &ImportOptions::default(), IdSource::new()),
        Err(ImportError::Malformed { .. })
    ));
}

#[test]
fn a_two_sided_sheet_is_a_sheet_with_both_faces_and_no_free_edge() {
    let import = imported(SHEET);
    assert_eq!(import.body.kind(), BodyKind::Sheet);
    assert_eq!(import.ids, IdOrigin::Restored);
    let record = import.body.record().unwrap();
    assert_eq!(record.faces.len(), 2);
    assert_eq!(free_ids(&record).len(), 0);
    assert_eq!(count_cycles(&record), 0);
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
    // Equal to the corpus body in everything but its kind.
    let original = corpus("two_sided_square");
    assert_same_body(&original, &import.body);
    assert_ne!(original.kind(), import.body.kind());
}

// A closed shell has no boundary to give.

#[test]
fn a_closed_shell_refuses_an_edge_used_once() {
    // The square on a closed shell: each edge is used once, and the first met
    // is refused, named by its `EDGE_CURVE`.
    let text = square(Style::With, 0, false, Some(0)).text;
    let closed = edit(&text, "OPEN_SHELL(", "CLOSED_SHELL(");
    let file = step::read(closed.as_bytes()).unwrap();
    match import_body(&file, &ImportOptions::default(), IdSource::new()) {
        Err(ImportError::EdgeNotPaired { instance }) => {
            let line = closed
                .lines()
                .find(|l| l.starts_with(&format!("#{instance}=")))
                .expect("the named instance exists");
            assert!(line.contains("EDGE_CURVE"), "{line}");
        }
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("a closed shell cannot have a boundary"),
    }
}

// Stable IDs.

/// The IDs of every entity of a record, in one list.
fn all_ids(record: &BodyRecord) -> Vec<u64> {
    let mut ids: Vec<u64> = Vec::new();
    ids.extend(record.vertices.iter().map(|r| r.id.get()));
    ids.extend(record.halfedges.iter().map(|r| r.id.get()));
    ids.extend(record.edges.iter().map(|r| r.id.get()));
    ids.extend(record.loops.iter().map(|r| r.id.get()));
    ids.extend(record.faces.iter().map(|r| r.id.get()));
    ids.extend(record.shells.iter().map(|r| r.id.get()));
    ids
}

#[test]
fn named_free_halfedges_take_the_numbers_above_the_names_in_the_order_met() {
    // Names 1.. in the order written. The annulus has the faces written upper
    // then lower, and listed in the shell lower then upper, so the free
    // halfedges' edges are first met: lower outer, lower inner, upper outer,
    // upper inner.
    let (built, once) = annulus(true, Some(0));
    let [upper_outer, upper_inner, lower_outer, lower_inner] = once;
    let import = imported(&built.text);
    assert_eq!(import.ids, IdOrigin::Restored);
    let record = import.body.record().unwrap();
    let max = built.last_name;
    // The file entities: 4 vertices, 6 edges, 8 uses, 2 loops, 2 faces, 1
    // shell, named 1..=23.
    assert_eq!(max, 23);
    let by_id: BTreeMap<u64, &topology::HalfEdgeRecord> =
        record.halfedges.iter().map(|h| (h.id.get(), h)).collect();
    let free_of = |use_name: u64| by_id[&use_name].twin.get();
    assert_eq!(free_of(lower_outer), max + 1);
    assert_eq!(free_of(lower_inner), max + 2);
    assert_eq!(free_of(upper_outer), max + 3);
    assert_eq!(free_of(upper_inner), max + 4);
    // The rest of the IDs are exactly the names.
    let mut ids = all_ids(&record);
    ids.sort_unstable();
    assert_eq!(ids, (1..=max + 4).collect::<Vec<_>>());
}

#[test]
fn the_other_order_of_faces_gives_the_other_order_of_free_ids() {
    let (built, once) = annulus(false, Some(0));
    let [upper_outer, upper_inner, lower_outer, lower_inner] = once;
    let import = imported(&built.text);
    let record = import.body.record().unwrap();
    let max = built.last_name;
    let by_id: BTreeMap<u64, &topology::HalfEdgeRecord> =
        record.halfedges.iter().map(|h| (h.id.get(), h)).collect();
    let free_of = |use_name: u64| by_id[&use_name].twin.get();
    assert_eq!(free_of(upper_outer), max + 1);
    assert_eq!(free_of(upper_inner), max + 2);
    assert_eq!(free_of(lower_outer), max + 3);
    assert_eq!(free_of(lower_inner), max + 4);
}

#[test]
fn a_gap_in_the_names_does_not_matter_but_the_highest_does() {
    // The square's names start at 100: 4 vertices, 4 edges, 4 uses, 1 loop, 1
    // face, 1 shell, so 101..=115. The free halfedges are 116..=119.
    let built = square(Style::With, 0, false, Some(100));
    assert_eq!(built.last_name, 115);
    let import = imported(&built.text);
    assert_eq!(import.ids, IdOrigin::Restored);
    let record = import.body.record().unwrap();
    let free: Vec<u64> = free_ids(&record).iter().map(|i| i.get()).collect();
    assert_eq!(free, vec![116, 117, 118, 119]);
}

#[test]
fn without_names_the_free_halfedges_come_after_every_other_id() {
    for text in [
        square(Style::With, 0, false, None).text,
        annulus(false, None).0.text,
        tube(None).text,
        disc(None).text,
    ] {
        let import = imported(&text);
        assert_eq!(import.ids, IdOrigin::Fresh);
        let record = import.body.record().unwrap();
        let free: BTreeSet<u64> = free_ids(&record).iter().map(|i| i.get()).collect();
        let total = all_ids(&record).len() as u64;
        let k = free.len() as u64;
        // IDs 1..=total, the free halfedges the top k.
        let mut ids = all_ids(&record);
        ids.sort_unstable();
        assert_eq!(ids, (1..=total).collect::<Vec<_>>());
        assert_eq!(free, ((total - k + 1)..=total).collect::<BTreeSet<_>>());
    }
}

#[test]
fn an_unnamed_square_numbers_its_free_halfedges_in_the_order_met() {
    // Entities in tag order: 4 vertices (1-4), the file's 4 halfedges (5-8),
    // 4 edges (9-12), 1 loop, 1 face, 1 shell (13-15); the free ones follow:
    // 16..=19, the twin of the first use read first.
    let import = imported(&square(Style::With, 0, false, None).text);
    let record = import.body.record().unwrap();
    let first = record
        .loops
        .first()
        .and_then(|l| match l.boundary {
            BoundaryRecord::HalfEdges(h) => Some(h),
            BoundaryRecord::Vertex(_) => None,
        })
        .unwrap();
    let by_id: BTreeMap<StableId, &topology::HalfEdgeRecord> =
        record.halfedges.iter().map(|h| (h.id, h)).collect();
    // Walk the face's loop from its first halfedge; each halfedge's twin is
    // free with an ID in 16..=19, all distinct.
    let mut twins = BTreeSet::new();
    let mut at = first;
    for _ in 0..4 {
        let twin = by_id[&at].twin.get();
        assert!((16..=19).contains(&twin), "{twin}");
        twins.insert(twin);
        at = by_id[&at].next;
    }
    assert_eq!(twins.len(), 4);
}

#[test]
fn the_id_source_is_past_every_free_halfedge() {
    for text in [
        square(Style::With, 0, false, Some(0)).text,
        square(Style::With, 0, false, None).text,
        tube(Some(0)).text,
    ] {
        let source = IdSource::new();
        let import = import_with(&text, source.clone()).expect("imports");
        let record = import.body.record().unwrap();
        let highest = all_ids(&record).into_iter().max().unwrap();
        let next = source.next_id().expect("room for another").get();
        assert!(next > highest, "{next} after {highest}");
    }
}

#[test]
fn importing_twice_gives_the_same_ids() {
    for text in [
        square(Style::Against, 1, true, Some(0)).text,
        square(Style::With, 0, false, None).text,
        annulus(true, Some(0)).0.text,
        tube(None).text,
    ] {
        let a = imported(&text).body.record().unwrap();
        let b = imported(&text).body.record().unwrap();
        assert_eq!(all_ids(&a), all_ids(&b));
        assert_eq!(a.halfedges, b.halfedges);
        assert_eq!(a.edges, b.edges);
        assert_eq!(a.last_id, b.last_id);
    }
}

#[test]
fn the_last_id_of_the_record_is_the_highest_free_one() {
    let import = imported(&square(Style::With, 0, false, Some(0)).text);
    let record = import.body.record().unwrap();
    let highest = all_ids(&record).into_iter().max().unwrap();
    assert_eq!(record.last_id.map(|i| i.get()), Some(highest));
}

// Tolerance of the checks is the import's.

#[test]
fn an_open_body_is_valid_at_the_import_tolerance() {
    let import = imported(&disc(Some(0)).text);
    assert_eq!(import.tolerance, ImportOptions::default().tolerance);
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
    // A free edge on a solid is a fault: the kind is what allows it.
    let mut solid = import.body;
    solid.set_kind(BodyKind::Solid);
    let error = solid.validate(import.tolerance).unwrap_err();
    assert_eq!(error.fault, Fault::FreeEdgeOnSolid);
}

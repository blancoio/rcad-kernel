//! Task 37: importing analytic bodies.
//!
//! The golden files of task 35 are read back and compared with the bodies
//! they were written from. "Equal" is defined by `assert_same_body` below.
//! Other tests edit a golden file's text to make one thing wrong, or
//! different, at a time.

use crate::bodies;

use geometry::{Point2, Point3, Vector2, Vector3, Winding};
use numeric::Tolerance;
use records::{Curve2Record, CurveRecord, RangeRecord, SurfaceRecord};
use std::collections::BTreeSet;
use std::f64::consts::TAU;
use step::{IdOrigin, ImportError, ImportOptions, ImportedBody, import_body};
use topology::{
    Body, BodyKind, BodyRecord, BoundaryRecord, Fault, IdSource, LoopBoundary, StableId,
};

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");
const SHEET: &str = include_str!("golden/two_sided_square.stp");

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

/// `text` with every entity name `'rcad:<n>'` made empty.
fn strip_names(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("'rcad:") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = after.find('\'').expect("a closing quote");
        out.push_str("''");
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn corpus(name: &str) -> Body {
    let (_, build) = bodies::ALL
        .iter()
        .chain(&bodies::TWO_SIDED)
        .find(|(n, _)| *n == name)
        .expect("a corpus body");
    build().expect("the corpus body builds")
}

// What "equal" means.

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
        let bound = body.loops().get(halfedge.parent_loop().unwrap()).unwrap();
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

// Round trips.

#[test]
fn the_box_imports_to_the_body_it_was_written_from() {
    let import = imported(BOX);
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_same_body(&corpus("box"), &import.body);
}

#[test]
fn the_cylinder_imports_to_the_body_it_was_written_from() {
    let import = imported(CYLINDER);
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_same_body(&corpus("cylinder"), &import.body);
}

// An open shell in a surface model, as the export writes a sheet.
// The bottom cap's plane is turned, so that the circle's reference direction
// (1, 0, 0) has a part along both of the plane's axes, (0.6, 0.8, 0) and
// (0.8, -0.6, 0). Its p-curve then starts at the radius times (0.6, 0.8).
#[test]
fn a_circle_on_a_turned_plane_has_its_radius_along_both_axes() {
    for radius in [0.5, 2.0] {
        let text = CYLINDER
            .replace("(1.0,0.0,2.0));", &format!("({radius:?},0.0,2.0));"))
            .replace(
                "CARTESIAN_POINT('',(1.0,0.0,0.0));",
                &format!("CARTESIAN_POINT('',({radius:?},0.0,0.0));"),
            )
            .replace("#20,1.0);", &format!("#20,{radius:?});"))
            .replace("#35,1.0);", &format!("#35,{radius:?});"))
            .replace("#45,1.0);", &format!("#45,{radius:?});"));
        let text = edit(
            &text,
            "#53=DIRECTION('',(1.0,0.0,0.0));",
            "#53=DIRECTION('',(0.6,0.8,0.0));",
        );
        let record = imported(&text).body.record().expect("records");
        let on_cap = record.halfedges.iter().find(|h| h.id.get() == 7).unwrap();
        let want = Curve2Record::Circle2 {
            centre: Point2::new(0.0, 0.0),
            start: Vector2::new(0.6 * radius, 0.8 * radius),
            winding: Winding::CounterClockwise,
            domain: RangeRecord {
                start: 0.0,
                end: TAU,
            },
        };
        assert!(
            same_pcurve(on_cap.pcurve.as_ref().unwrap(), &want),
            "{:?}",
            on_cap.pcurve
        );
    }
}

#[test]
fn the_sheet_imports_to_the_body_it_was_written_from() {
    let import = imported(SHEET);
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_same_body(&corpus("two_sided_square"), &import.body);
}

// A surface model may hold a closed shell too.
#[test]
fn a_closed_shell_in_a_surface_model_imports() {
    let text = edit(
        BOX,
        "#164=MANIFOLD_SOLID_BREP('box',#163);",
        "#164=SHELL_BASED_SURFACE_MODEL('box',(#163));",
    );
    assert_same_body(&corpus("box"), &imported(&text).body);
}

// The checks are those of `validate()`, at the tolerance the import used.
#[test]
fn an_imported_body_validates_at_the_import_tolerance() {
    for text in [BOX, CYLINDER, SHEET] {
        let import = imported(text);
        assert_eq!(import.tolerance, ImportOptions::default().tolerance);
        assert_eq!(import.body.validate(import.tolerance), Ok(()));
    }
}

// The model gives the kind: a `MANIFOLD_SOLID_BREP` is a solid, and a
// `SHELL_BASED_SURFACE_MODEL` is a sheet, on a closed shell as on an open one.
#[test]
fn the_model_gives_the_kind() {
    let surface_model = edit(
        BOX,
        "#164=MANIFOLD_SOLID_BREP('box',#163);",
        "#164=SHELL_BASED_SURFACE_MODEL('box',(#163));",
    );
    for text in [BOX, CYLINDER] {
        assert_eq!(imported(text).body.kind(), BodyKind::Solid);
    }
    for text in [SHEET, &surface_model] {
        assert_eq!(imported(text).body.kind(), BodyKind::Sheet);
    }
}

#[test]
fn the_default_import_tolerance_is_a_tenth_of_a_micrometre_and_the_kernel_angle() {
    let t = ImportOptions::default().tolerance;
    assert_eq!(t.linear(), 1e-4);
    assert_eq!(t.linear(), step::IMPORT_LINEAR_TOLERANCE_MM);
    assert_eq!(t.angular(), Tolerance::default().angular());
}

#[test]
fn the_import_uses_the_tolerance_it_is_given() {
    let file = step::read(BOX.as_bytes()).unwrap();
    let tolerance = Tolerance::new(1e-3, 1e-9).unwrap();
    let options = ImportOptions { tolerance };
    let Ok(import) = import_body(&file, &options, IdSource::new()) else {
        panic!("the box imports");
    };
    assert_eq!(import.tolerance, tolerance);
}

// An edge whose curve runs against it, and a bound that runs against its
// loop, are other ways of writing the same body.
#[test]
fn an_edge_curve_against_its_curve_imports_to_the_same_body() {
    // The seam: from the bottom vertex #16 to the top #25 along a line going
    // up. Written the other way round, it runs from #25 to #16 against the
    // curve, and each use of it flips.
    let text = edit(
        CYLINDER,
        "#30=EDGE_CURVE('rcad:13',#16,#25,#29,.T.);",
        "#30=EDGE_CURVE('rcad:13',#25,#16,#29,.F.);",
    );
    let text = edit(
        &text,
        "#31=ORIENTED_EDGE('rcad:11',*,*,#30,.T.);",
        "#31=ORIENTED_EDGE('rcad:11',*,*,#30,.F.);",
    );
    let text = edit(
        &text,
        "#39=ORIENTED_EDGE('rcad:12',*,*,#30,.F.);",
        "#39=ORIENTED_EDGE('rcad:12',*,*,#30,.T.);",
    );
    assert_same_body(&corpus("cylinder"), &imported(&text).body);
}

#[test]
fn a_bound_against_its_loop_imports_to_the_same_body() {
    // The top face's loop, written backwards with each use flipped, and its
    // bound marked as running against it.
    let text = edit(
        BOX,
        "#47=EDGE_LOOP('rcad:2',(#24,#32,#40,#46));",
        "#47=EDGE_LOOP('rcad:2',(#46,#40,#32,#24));",
    );
    let mut text = edit(
        &text,
        "#48=FACE_OUTER_BOUND('',#47,.T.);",
        "#48=FACE_OUTER_BOUND('',#47,.F.);",
    );
    for (n, name) in [(24, 41), (32, 46), (40, 51), (46, 56)] {
        let from = format!("#{n}=ORIENTED_EDGE('rcad:{name}',*,*,");
        let at = text.find(&from).unwrap();
        let end = at + text[at..].find(");").unwrap();
        let flipped = match &text[end - 3..end] {
            ".F." => ".T.",
            _ => ".F.",
        };
        text.replace_range(end - 3..end, flipped);
    }
    assert_same_body(&corpus("box"), &imported(&text).body);
}

// A face with one bound may give it as a plain FACE_BOUND.
#[test]
fn a_lone_face_bound_is_the_outer_bound() {
    let text = edit(
        SHEET,
        "#48=FACE_OUTER_BOUND('',#47,.T.);",
        "#48=FACE_BOUND('',#47,.T.);",
    );
    assert_same_body(&corpus("two_sided_square"), &imported(&text).body);
}

#[test]
fn several_bounds_with_none_outer_are_malformed() {
    let text = edit(
        SHEET,
        "#59=EDGE_LOOP('rcad:17',(#55,#56,#57,#58));",
        "#59=EDGE_LOOP('rcad:17',(#55,#56,#57,#58));\n#100=CARTESIAN_POINT('',(0.5,0.5,0.0));\n#101=VERTEX_POINT('rcad:90',#100);\n#102=VERTEX_LOOP('rcad:91',#101);\n#103=FACE_BOUND('',#102,.T.);",
    );
    let text = edit(
        &text,
        "#60=FACE_OUTER_BOUND('',#59,.T.);",
        "#60=FACE_BOUND('',#59,.T.);",
    );
    let text = edit(
        &text,
        "#66=ADVANCED_FACE('rcad:18',(#60),",
        "#66=ADVANCED_FACE('rcad:18',(#60,#103),",
    );
    match import_error(&text) {
        ImportError::Malformed {
            keyword, instance, ..
        } => {
            assert_eq!((keyword.as_str(), instance), ("ADVANCED_FACE", 66))
        }
        other => panic!("{other:?}"),
    }
}

// Some writers give whole numbers without a decimal point.
#[test]
fn integers_are_read_as_reals() {
    let text = edit(
        SHEET,
        "#17=CARTESIAN_POINT('',(1.0,0.0,0.0));",
        "#17=CARTESIAN_POINT('',(1,0,0));",
    );
    assert_same_body(&corpus("two_sided_square"), &imported(&text).body);
}

// Stable IDs.

#[test]
fn restored_ids_are_the_numbers_in_the_names() {
    let import = imported(SHEET);
    let body = &import.body;
    let shell = body.shells().iter().next().unwrap().0;
    assert_eq!(body.shells().id(shell).unwrap().get(), 3);
    let mut faces: Vec<u64> = body
        .faces()
        .iter()
        .map(|(h, _)| body.faces().id(h).unwrap().get())
        .collect();
    faces.sort();
    assert_eq!(faces, [4, 18]);
}

#[test]
fn the_source_skips_past_restored_ids() {
    let source = IdSource::new();
    let Ok(import) = import_with(BOX, source.clone()) else {
        panic!("the box imports");
    };
    let record = import.body.record().unwrap();
    let highest = record.halfedges.iter().map(|h| h.id).max().unwrap();
    assert!(source.next_id().unwrap() > highest);
}

#[test]
fn a_file_without_names_gets_fresh_ids() {
    let source = IdSource::new();
    source.next_id().unwrap();
    let Ok(import) = import_with(&strip_names(BOX), source.clone()) else {
        panic!("the box imports");
    };
    assert_eq!(import.ids, IdOrigin::Fresh);
    let record = import.body.record().unwrap();
    assert_eq!(record.vertices.len(), 8);
    assert_eq!(record.edges.len(), 12);
    assert_eq!(record.faces.len(), 6);
    // All from the source, after the one it had given out.
    let all: Vec<u64> = record
        .vertices
        .iter()
        .map(|r| r.id)
        .chain(record.halfedges.iter().map(|r| r.id))
        .chain(record.edges.iter().map(|r| r.id))
        .chain(record.loops.iter().map(|r| r.id))
        .chain(record.faces.iter().map(|r| r.id))
        .chain(record.shells.iter().map(|r| r.id))
        .map(StableId::get)
        .collect();
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len());
    assert!(all.iter().all(|&n| n > 1));
    assert_eq!(source.last().map(StableId::get), all.iter().max().copied());
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
}

// Names are restored for all entities or for none.
#[test]
fn one_missing_name_gives_every_entity_a_fresh_id() {
    let text = edit(SHEET, "VERTEX_POINT('rcad:1',", "VERTEX_POINT('',");
    assert_eq!(imported(&text).ids, IdOrigin::Fresh);
    let text = edit(SHEET, "VERTEX_POINT('rcad:1',", "VERTEX_POINT('corner',");
    assert_eq!(imported(&text).ids, IdOrigin::Fresh);
    let text = edit(SHEET, "VERTEX_POINT('rcad:1',", "VERTEX_POINT('rcad:0',");
    assert_eq!(imported(&text).ids, IdOrigin::Fresh);
    let text = edit(SHEET, "VERTEX_POINT('rcad:1',", "VERTEX_POINT('rcad:+1',");
    assert_eq!(imported(&text).ids, IdOrigin::Fresh);
}

#[test]
fn a_repeated_name_gives_every_entity_a_fresh_id() {
    let text = edit(SHEET, "VERTEX_POINT('rcad:5',", "VERTEX_POINT('rcad:1',");
    assert_eq!(imported(&text).ids, IdOrigin::Fresh);
}

// A source that has given out an ID the file names could give a model two
// entities with one ID, so the import takes fresh ones. The sheet's lowest
// ID is 1, so any source that has given one out clashes; the boundary is
// between a source that has given out nothing and one that has given one.
#[test]
fn a_source_that_may_have_given_out_a_named_id_gives_fresh_ids() {
    let source = IdSource::new();
    let Ok(import) = import_with(SHEET, source.clone()) else {
        panic!("the sheet imports");
    };
    assert_eq!(import.ids, IdOrigin::Restored);
    // The same source again: every ID is taken now.
    let Ok(again) = import_with(SHEET, source.clone()) else {
        panic!("the sheet imports");
    };
    assert_eq!(again.ids, IdOrigin::Fresh);

    let used = IdSource::new();
    used.next_id().unwrap();
    let Ok(import) = import_with(SHEET, used) else {
        panic!("the sheet imports");
    };
    assert_eq!(import.ids, IdOrigin::Fresh);
}

// Unsupported entities, one in each place the mapping has.

fn assert_unsupported(text: &str, keyword: &str, instance: u32) {
    match import_error(text) {
        ImportError::Unsupported {
            keyword: k,
            instance: i,
        } => assert_eq!((k.as_str(), i), (keyword, instance)),
        other => panic!("expected {keyword} #{instance} unsupported, got {other:?}"),
    }
}

#[test]
fn an_ellipse_is_unsupported() {
    let text = edit(
        CYLINDER,
        "#21=CIRCLE('',#20,1.0);",
        "#21=ELLIPSE('',#20,1.0,0.5);",
    );
    assert_unsupported(&text, "ELLIPSE", 21);
}

#[test]
fn a_spline_curve_is_unsupported() {
    let text = edit(
        CYLINDER,
        "#29=LINE('',#26,#28);",
        "#29=B_SPLINE_CURVE_WITH_KNOTS('',1,(#26,#24),.POLYLINE_FORM.,.F.,.F.,(2,2),(0.0,1.0),.UNSPECIFIED.);",
    );
    assert_unsupported(&text, "B_SPLINE_CURVE_WITH_KNOTS", 29);
}

#[test]
fn a_surface_curve_is_unsupported() {
    let text = edit(
        CYLINDER,
        "#29=LINE('',#26,#28);",
        "#29=SURFACE_CURVE('',#28,(#46),.CURVE_3D.);",
    );
    assert_unsupported(&text, "SURFACE_CURVE", 29);
}

#[test]
fn a_sphere_and_a_cone_are_unsupported() {
    let text = edit(
        CYLINDER,
        "#46=CYLINDRICAL_SURFACE('',#45,1.0);",
        "#46=SPHERICAL_SURFACE('',#45,1.0);",
    );
    assert_unsupported(&text, "SPHERICAL_SURFACE", 46);
    let text = edit(
        CYLINDER,
        "#46=CYLINDRICAL_SURFACE('',#45,1.0);",
        "#46=CONICAL_SURFACE('',#45,1.0,0.5);",
    );
    assert_unsupported(&text, "CONICAL_SURFACE", 46);
}

#[test]
fn a_complex_curve_is_unsupported_by_all_its_parts() {
    let text = edit(
        CYLINDER,
        "#21=CIRCLE('',#20,1.0);",
        "#21=(CIRCLE('',#20,1.0) GEOMETRIC_REPRESENTATION_ITEM());",
    );
    assert_unsupported(&text, "CIRCLE GEOMETRIC_REPRESENTATION_ITEM", 21);
}

#[test]
fn a_face_surface_is_unsupported() {
    let text = edit(
        CYLINDER,
        "#47=ADVANCED_FACE('rcad:4',(#41),#46,.T.);",
        "#47=FACE_SURFACE('rcad:4',(#41),#46,.T.);",
    );
    assert_unsupported(&text, "FACE_SURFACE", 47);
}

#[test]
fn a_poly_loop_is_unsupported() {
    let text = edit(
        SHEET,
        "#47=EDGE_LOOP('rcad:2',(#24,#32,#40,#46));",
        "#47=POLY_LOOP('rcad:2',(#15,#17,#25));",
    );
    assert_unsupported(&text, "POLY_LOOP", 47);
}

#[test]
fn a_subedge_is_unsupported() {
    let text = edit(
        SHEET,
        "#23=EDGE_CURVE('rcad:8',#16,#18,#22,.T.);",
        "#23=SUBEDGE('rcad:8',#16,#18,#22);",
    );
    assert_unsupported(&text, "SUBEDGE", 23);
}

#[test]
fn a_loop_of_anything_but_oriented_edges_is_unsupported() {
    let text = edit(
        SHEET,
        "#47=EDGE_LOOP('rcad:2',(#24,#32,#40,#46));",
        "#47=EDGE_LOOP('rcad:2',(#23,#32,#40,#46));",
    );
    assert_unsupported(&text, "EDGE_CURVE", 23);
}

#[test]
fn a_point_on_a_curve_as_a_vertex_is_unsupported() {
    let text = edit(
        SHEET,
        "#15=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        "#15=POINT_ON_CURVE('',#22,0.0);",
    );
    assert_unsupported(&text, "POINT_ON_CURVE", 15);
}

#[test]
fn a_vertex_of_another_kind_is_unsupported() {
    let text = edit(
        SHEET,
        "#16=VERTEX_POINT('rcad:1',#15);",
        "#16=VERTEX('rcad:1');",
    );
    assert_unsupported(&text, "VERTEX", 16);
}

#[test]
fn a_bound_of_another_kind_is_unsupported() {
    let text = edit(
        SHEET,
        "#48=FACE_OUTER_BOUND('',#47,.T.);",
        "#48=SUBFACE('',#47,.T.);",
    );
    assert_unsupported(&text, "SUBFACE", 48);
}

#[test]
fn a_shell_of_another_kind_is_unsupported() {
    let text = edit(
        SHEET,
        "#67=OPEN_SHELL('rcad:3',(#54,#66));",
        "#67=ORIENTED_OPEN_SHELL('rcad:3',*,#54,.T.);",
    );
    assert_unsupported(&text, "ORIENTED_OPEN_SHELL", 67);
}

#[test]
fn a_solid_with_voids_is_unsupported() {
    let text = edit(
        CYLINDER,
        "#67=MANIFOLD_SOLID_BREP('cylinder',#66);",
        "#67=BREP_WITH_VOIDS('cylinder',#66,(#66));",
    );
    assert_unsupported(&text, "BREP_WITH_VOIDS", 67);
}

#[test]
fn a_plane_placed_in_two_dimensions_is_unsupported() {
    let text = edit(
        SHEET,
        "#52=AXIS2_PLACEMENT_3D('',#49,#50,#51);",
        "#52=AXIS2_PLACEMENT_2D('',#49,#51);",
    );
    assert_unsupported(&text, "AXIS2_PLACEMENT_2D", 52);
}

// Malformed files.

#[test]
fn a_file_with_no_body_fails() {
    let text = edit(
        SHEET,
        "#68=SHELL_BASED_SURFACE_MODEL('square_sheet',(#67));",
        "#68=SHELL_BASED_SURFACE_MODEL_X('square_sheet',(#67));",
    );
    assert_eq!(import_error(&text), ImportError::NoBody);
}

#[test]
fn a_file_with_two_bodies_fails() {
    let text = edit(
        SHEET,
        "#68=SHELL_BASED_SURFACE_MODEL('square_sheet',(#67));",
        "#68=SHELL_BASED_SURFACE_MODEL('square_sheet',(#67));\n#99=SHELL_BASED_SURFACE_MODEL('again',(#67));",
    );
    assert_eq!(
        import_error(&text),
        ImportError::MultipleBodies {
            instances: vec![68, 99]
        }
    );
}

#[test]
fn a_surface_model_of_two_shells_fails() {
    let text = edit(
        SHEET,
        "#68=SHELL_BASED_SURFACE_MODEL('square_sheet',(#67));",
        "#68=SHELL_BASED_SURFACE_MODEL('square_sheet',(#67,#67));",
    );
    assert_eq!(
        import_error(&text),
        ImportError::MultipleShells { instance: 68 }
    );
}

#[test]
fn a_solid_on_an_open_shell_is_malformed() {
    let text = edit(CYLINDER, "#66=CLOSED_SHELL(", "#66=OPEN_SHELL(");
    match import_error(&text) {
        ImportError::Malformed { instance, .. } => assert_eq!(instance, 67),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_point_with_two_coordinates_is_malformed() {
    let text = edit(
        SHEET,
        "#15=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        "#15=CARTESIAN_POINT('',(0.0,0.0));",
    );
    match import_error(&text) {
        ImportError::Malformed {
            keyword, instance, ..
        } => {
            assert_eq!((keyword.as_str(), instance), ("CARTESIAN_POINT", 15))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_loop_whose_edges_do_not_meet_is_malformed() {
    let text = edit(
        SHEET,
        "#47=EDGE_LOOP('rcad:2',(#24,#32,#40,#46));",
        "#47=EDGE_LOOP('rcad:2',(#24,#40,#32,#46));",
    );
    match import_error(&text) {
        ImportError::Malformed {
            keyword, instance, ..
        } => {
            assert_eq!((keyword.as_str(), instance), ("EDGE_LOOP", 47))
        }
        other => panic!("{other:?}"),
    }
}

// Each edge must be used once each way: that is what pairs its halfedges.
#[test]
fn an_edge_not_used_once_each_way_fails() {
    // Both faces bounded by the same loop: each edge is used twice one way.
    let text = edit(
        SHEET,
        "#60=FACE_OUTER_BOUND('',#59,.T.);",
        "#60=FACE_OUTER_BOUND('',#47,.T.);",
    );
    assert_eq!(
        import_error(&text),
        ImportError::EdgeNotPaired { instance: 23 }
    );
    // One face only, on a `CLOSED_SHELL`: each edge is used once, and a
    // closed shell has no boundary to give it.
    let text = edit(
        SHEET,
        "#67=OPEN_SHELL('rcad:3',(#54,#66));",
        "#67=CLOSED_SHELL('rcad:3',(#54));",
    );
    assert_eq!(
        import_error(&text),
        ImportError::EdgeNotPaired { instance: 23 }
    );
    // The same on an `OPEN_SHELL` is a one-sided square: each edge gets a free
    // twin.
    let text = edit(
        SHEET,
        "#67=OPEN_SHELL('rcad:3',(#54,#66));",
        "#67=OPEN_SHELL('rcad:3',(#54));",
    );
    let import = imported(&text);
    assert_eq!(import.body.kind(), BodyKind::Sheet);
    let record = import.body.record().expect("records");
    let free = record
        .halfedges
        .iter()
        .filter(|h| h.parent_loop.is_none())
        .count();
    assert_eq!(free, 4);
}

// A line's vector must have a magnitude above zero (`>`). Its size is not
// used: the line's parameter is a length. One that is not finite cannot be
// read from a file.
#[test]
fn a_line_whose_vector_has_no_magnitude_above_zero_is_malformed() {
    let with = |magnitude: f64| {
        let real = step::encode_real(magnitude).expect("a finite real");
        edit(
            CYLINDER,
            "#28=VECTOR('',#27,1.0);",
            &format!("#28=VECTOR('',#27,{real});"),
        )
    };
    let smallest = f64::from_bits(1);
    for magnitude in [0.0, -0.0, -smallest, -1.0] {
        match import_error(&with(magnitude)) {
            ImportError::Malformed {
                keyword, instance, ..
            } => assert_eq!((keyword.as_str(), instance), ("VECTOR", 28), "{magnitude}"),
            other => panic!("{magnitude}: {other:?}"),
        }
    }
    for magnitude in [smallest, 2.5] {
        assert_same_body(&corpus("cylinder"), &imported(&with(magnitude)).body);
    }
}

// A body that fails `validate()` is named by the instance the fault is on.
#[test]
fn a_face_with_the_wrong_sense_fails_validation_at_its_loop() {
    let text = edit(
        BOX,
        "#54=ADVANCED_FACE('rcad:4',(#48),#53,.T.);",
        "#54=ADVANCED_FACE('rcad:4',(#48),#53,.F.);",
    );
    match import_error(&text) {
        ImportError::Invalid {
            fault,
            keyword,
            instance,
        } => {
            assert_eq!(fault, Fault::WrongLoopWinding);
            assert_eq!((keyword.as_str(), instance), ("EDGE_LOOP", 47));
        }
        other => panic!("{other:?}"),
    }
}

// The lone-vertex loop maps to VERTEX_LOOP. No golden file has one, so it is
// written by hand: one face of a sheet bounded by a single vertex.
#[test]
fn a_vertex_loop_imports_as_a_lone_vertex() {
    let text = edit(
        SHEET,
        "#59=EDGE_LOOP('rcad:17',(#55,#56,#57,#58));",
        "#59=EDGE_LOOP('rcad:17',(#55,#56,#57,#58));\n#100=CARTESIAN_POINT('',(0.5,0.5,0.0));\n#101=VERTEX_POINT('rcad:90',#100);\n#102=VERTEX_LOOP('rcad:91',#101);\n#103=FACE_BOUND('',#102,.T.);",
    );
    let text = edit(
        &text,
        "#66=ADVANCED_FACE('rcad:18',(#60),",
        "#66=ADVANCED_FACE('rcad:18',(#60,#103),",
    );
    let import = imported(&text);
    let body = &import.body;
    let lone = body
        .loops()
        .iter()
        .find(|(h, _)| body.loops().id(*h).unwrap().get() == 91)
        .map(|(_, l)| l.boundary())
        .unwrap();
    let LoopBoundary::Vertex(v) = lone else {
        panic!("{lone:?}");
    };
    assert_eq!(body.vertices().id(v).unwrap().get(), 90);
    assert_eq!(body.vertices().get(v).unwrap().outgoing(), None);
    assert_eq!(body.validate(import.tolerance), Ok(()));
}

#[test]
fn errors_name_the_entity_and_instance() {
    let text = edit(
        CYLINDER,
        "#21=CIRCLE('',#20,1.0);",
        "#21=ELLIPSE('',#20,1.0,0.5);",
    );
    assert_eq!(
        import_error(&text).to_string(),
        "#21 is an ELLIPSE, which the kernel cannot represent"
    );
}

//! Task V2: several pieces, both ways.
//!
//! `golden/two_boxes.stp` holds two boxes as two `MANIFOLD_SOLID_BREP`s in one
//! representation, and `golden/two_sheets.stp` two surface models likewise. In
//! each, the second piece is the first moved 2 along x, with its entity names
//! (`rcad:n`) 100 higher. Both files were written by hand from the corpus
//! files, not by the exporter. Import reads each as one body with two shells.

use geometry::{Frame, Point3, Vector3};
use numeric::Tolerance;
use std::collections::BTreeSet;
use step::{ExportOptions, IdOrigin, ImportError, ImportOptions, ImportedBody};
use step::{export_body, import_body, read};
use topology::{Body, BodyKind, BodyRecord, BoundaryRecord, IdSource, StableId};

const TWO_BOXES: &str = include_str!("golden/two_boxes.stp");
const TWO_SHEETS: &str = include_str!("golden/two_sheets.stp");

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    let file = read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), IdSource::new())
}

fn imported(text: &str) -> ImportedBody {
    match import(text) {
        Ok(body) => body,
        Err(e) => panic!("import failed: {e}"),
    }
}

fn options() -> ExportOptions {
    crate::corpus::options("t")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

/// The numbers n of every `'rcad:n'` in `text`.
fn names(text: &str) -> BTreeSet<u64> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("'rcad:") {
        let after = &rest[at + 6..];
        let end = after.find('\'').expect("a closing quote");
        found.insert(after[..end].parse().expect("a number"));
        rest = &after[end..];
    }
    found
}

fn ids(record: &BodyRecord) -> BTreeSet<u64> {
    let all = record
        .vertices
        .iter()
        .map(|r| r.id)
        .chain(record.halfedges.iter().map(|r| r.id))
        .chain(record.edges.iter().map(|r| r.id))
        .chain(record.loops.iter().map(|r| r.id))
        .chain(record.faces.iter().map(|r| r.id))
        .chain(record.shells.iter().map(|r| r.id));
    all.map(StableId::get).collect()
}

fn shell_faces(record: &BodyRecord) -> Vec<(u64, BTreeSet<u64>)> {
    let mut shells: Vec<_> = record
        .shells
        .iter()
        .map(|s| (s.id.get(), s.faces.iter().map(|f| f.get()).collect()))
        .collect();
    shells.sort();
    shells
}

fn count(text: &str, keyword: &str) -> usize {
    text.matches(&format!("={keyword}(")).count()
}

// Two boxes.

#[test]
fn two_boxes_import_as_one_solid_with_two_shells() {
    let import = imported(TWO_BOXES);
    let body = &import.body;
    assert_eq!(body.kind(), BodyKind::Solid);
    assert_eq!(body.shells().len(), 2);
    assert_eq!(body.faces().len(), 12);
    assert_eq!(body.edges().len(), 24);
    assert_eq!(body.vertices().len(), 16);
    assert!(body.validate(import.tolerance).is_ok());
}

#[test]
fn two_boxes_keep_the_ids_of_the_file() {
    let import = imported(TWO_BOXES);
    assert_eq!(import.ids, IdOrigin::Restored);
    let record = import.body.record().unwrap();
    assert_eq!(ids(&record), names(TWO_BOXES));
    let shells = shell_faces(&record);
    assert_eq!(shells.iter().map(|s| s.0).collect::<Vec<_>>(), [3, 103]);
    let first: BTreeSet<u64> = [4, 18, 39, 44, 49, 54].into();
    let second: BTreeSet<u64> = first.iter().map(|n| n + 100).collect();
    assert_eq!(shells[0].1, first);
    assert_eq!(shells[1].1, second);
}

#[test]
fn the_second_box_is_where_the_file_puts_it() {
    let record = imported(TWO_BOXES).body.record().unwrap();
    let corner = |x: f64| {
        record
            .vertices
            .iter()
            .any(|v| v.position == Point3::new(x, 1.0, 1.0))
    };
    assert!(corner(0.0) && corner(1.0) && corner(2.0) && corner(3.0));
    assert_eq!(record.vertices.len(), 16);
}

#[test]
fn two_boxes_read_back_equal_through_export() {
    let first = imported(TWO_BOXES);
    let text = export_body(&first.body, &options()).unwrap();
    let again = imported(&text);
    assert_eq!(again.ids, IdOrigin::Restored);
    assert_eq!(first.body.record().unwrap(), again.body.record().unwrap());
}

#[test]
fn export_writes_two_boxes_as_two_solids_with_the_same_names() {
    let first = imported(TWO_BOXES);
    let text = export_body(&first.body, &options()).unwrap();
    assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 2);
    assert_eq!(count(&text, "CLOSED_SHELL"), 2);
    assert_eq!(count(&text, "ADVANCED_FACE"), 12);
    assert_eq!(count(&text, "ADVANCED_BREP_SHAPE_REPRESENTATION"), 1);
    assert_eq!(names(&text), names(TWO_BOXES));
}

#[test]
fn the_pieces_may_be_listed_in_either_order() {
    let swapped = edit(
        TWO_BOXES,
        "('two_boxes',(#164,#314,#318),#14)",
        "('two_boxes',(#314,#164,#318),#14)",
    );
    let a = imported(TWO_BOXES).body.record().unwrap();
    let b = imported(&swapped).body.record().unwrap();
    assert_eq!(a, b);
}

// Two sheets.

#[test]
fn two_surface_models_import_as_one_sheet_with_two_shells() {
    let import = imported(TWO_SHEETS);
    let body = &import.body;
    assert_eq!(body.kind(), BodyKind::Sheet);
    assert_eq!(body.shells().len(), 2);
    assert_eq!(body.faces().len(), 4);
    assert_eq!(import.ids, IdOrigin::Restored);
    assert_eq!(ids(&body.record().unwrap()), names(TWO_SHEETS));
}

#[test]
fn two_sheets_read_back_equal_through_export() {
    let first = imported(TWO_SHEETS);
    let text = export_body(&first.body, &options()).unwrap();
    assert_eq!(count(&text, "SHELL_BASED_SURFACE_MODEL"), 2);
    assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 0);
    assert_eq!(names(&text), names(TWO_SHEETS));
    let again = imported(&text);
    assert_eq!(again.body.kind(), BodyKind::Sheet);
    assert_eq!(first.body.record().unwrap(), again.body.record().unwrap());
}

// A solid beside a sheet.

#[test]
fn a_solid_beside_a_sheet_is_several_bodies() {
    let text = edit(
        &edit(
            TWO_BOXES,
            "#314=MANIFOLD_SOLID_BREP('box',#313);",
            "#314=SHELL_BASED_SURFACE_MODEL('box',(#313));",
        ),
        "#313=CLOSED_SHELL(",
        "#313=OPEN_SHELL(",
    );
    match import(&text) {
        Err(ImportError::MultipleBodies { instances }) => assert_eq!(instances, vec![164, 314]),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("import succeeded"),
    }
}

// Export of a body built in memory, not read from a file.

/// A unit box, moved `x` along x, with every ID raised by
/// `by`.
fn block_record(x: f64, by: u64) -> BodyRecord {
    let tolerance = Tolerance::default();
    let place = Frame::new(
        Point3::new(x, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        tolerance,
    )
    .unwrap();
    let body = test_bodies::block([1.0; 3], &place, tolerance)
        .unwrap()
        .body;
    let mut r = body.record().unwrap();
    let up = |id: StableId| StableId::new(id.get() + by).unwrap();
    for v in &mut r.vertices {
        v.id = up(v.id);
        v.outgoing = v.outgoing.map(up);
    }
    for h in &mut r.halfedges {
        h.id = up(h.id);
        h.origin = up(h.origin);
        h.twin = up(h.twin);
        h.next = up(h.next);
        h.prev = up(h.prev);
        h.edge = up(h.edge);
        h.parent_loop = h.parent_loop.map(up);
    }
    for e in &mut r.edges {
        e.id = up(e.id);
        e.halfedge = up(e.halfedge);
    }
    for l in &mut r.loops {
        l.id = up(l.id);
        l.face = up(l.face);
        l.boundary = match l.boundary {
            BoundaryRecord::Vertex(v) => BoundaryRecord::Vertex(up(v)),
            BoundaryRecord::HalfEdges(h) => BoundaryRecord::HalfEdges(up(h)),
        };
    }
    for f in &mut r.faces {
        f.id = up(f.id);
        f.shell = up(f.shell);
        f.outer = up(f.outer);
        f.inner = f.inner.iter().copied().map(up).collect();
    }
    for s in &mut r.shells {
        s.id = up(s.id);
        s.faces = s.faces.iter().copied().map(up).collect();
    }
    r.last_id = r.last_id.map(up);
    r
}

fn two_boxes_in_memory() -> Body {
    let mut record = block_record(0.0, 0);
    let second = block_record(2.0, 1000);
    record.vertices.extend(second.vertices);
    record.halfedges.extend(second.halfedges);
    record.edges.extend(second.edges);
    record.loops.extend(second.loops);
    record.faces.extend(second.faces);
    record.shells.extend(second.shells);
    record.last_id = second.last_id;
    Body::from_record(&record, IdSource::new(), Tolerance::default()).unwrap()
}

#[test]
fn a_body_with_two_shells_exports_both() {
    let body = two_boxes_in_memory();
    assert_eq!(body.shells().len(), 2);
    let text = export_body(&body, &options()).unwrap();
    assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 2);
    assert_eq!(count(&text, "CLOSED_SHELL"), 2);
    assert_eq!(count(&text, "ADVANCED_FACE"), 12);
    let record = body.record().unwrap();
    let ids = ids(&record);
    assert_eq!(names(&text), ids);
}

#[test]
fn a_body_with_two_shells_reads_back_with_the_same_shells_and_ids() {
    let body = two_boxes_in_memory();
    let before = body.record().unwrap();
    let text = export_body(&body, &options()).unwrap();
    let back = imported(&text);
    assert_eq!(back.body.kind(), BodyKind::Solid);
    assert_eq!(back.ids, IdOrigin::Restored);
    let after = back.body.record().unwrap();
    assert_eq!(ids(&before), ids(&after));
    assert_eq!(shell_faces(&before), shell_faces(&after));
    let at = |r: &BodyRecord| {
        let mut v: Vec<_> = r
            .vertices
            .iter()
            .map(|v| (v.id.get(), v.position))
            .collect();
        v.sort_by_key(|p| p.0);
        v
    };
    assert_eq!(at(&before), at(&after));
}

#[test]
fn exporting_what_was_imported_gives_the_same_text() {
    let body = two_boxes_in_memory();
    let text = export_body(&body, &options()).unwrap();
    let again = export_body(&imported(&text).body, &options()).unwrap();
    assert_eq!(text, again);
}

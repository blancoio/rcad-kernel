//! Task B6: the model and the shell follow the body's kind and its free edges.
//!
//! The one-sided square and the open box are read from the golden files of the
//! two-sided sheet and the box, with a face dropped from the shell, so the
//! free halfedges come from B5's import. Each is exported and read back, and
//! the result is the same body: every record equal, the ids of the free
//! halfedges included, since the import numbers them the same way each time.

use crate::bodies;
use crate::corpus;

use step::{ImportOptions, export_body, import_body};
use topology::{Body, BodyKind, IdSource};

const SHEET: &str = include_str!("golden/two_sided_square.stp");
const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");

/// `text` with `from` replaced by `to`, which must occur exactly once.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn import(text: &str) -> Body {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), IdSource::new())
        .expect("the test file imports")
        .body
}

/// The two-sided square with its back face left out of the shell: one face,
/// four free halfedges.
fn one_sided_square() -> Body {
    import(&edit(SHEET, "(#54,#66)", "(#54)"))
}

/// The box as an open surface: its last face left out of the shell, leaving
/// five faces and a free cycle of four halfedges.
fn open_box() -> Body {
    let text = edit(
        BOX,
        "(#54,#94,#116,#133,#150,#162)",
        "(#54,#94,#116,#133,#150)",
    );
    let text = edit(&text, "CLOSED_SHELL", "OPEN_SHELL");
    let text = edit(
        &text,
        "MANIFOLD_SOLID_BREP('box',#163)",
        "SHELL_BASED_SURFACE_MODEL('box',(#163))",
    );
    let text = edit(
        &text,
        "ADVANCED_BREP_SHAPE_REPRESENTATION",
        "MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
    );
    import(&text)
}

/// The cylinder without its last cap: three faces become two, and the one
/// rim that was shared with the cap is the only free halfedge.
fn open_can() -> Body {
    let text = edit(CYLINDER, "(#47,#56,#65)", "(#47,#56)");
    let text = edit(&text, "CLOSED_SHELL", "OPEN_SHELL");
    let text = edit(
        &text,
        "MANIFOLD_SOLID_BREP('cylinder',#66)",
        "SHELL_BASED_SURFACE_MODEL('cylinder',(#66))",
    );
    let text = edit(
        &text,
        "ADVANCED_BREP_SHAPE_REPRESENTATION",
        "MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
    );
    import(&text)
}

fn free_halfedges(body: &Body) -> usize {
    body.halfedges()
        .iter()
        .filter(|(_, h)| h.parent_loop().is_none())
        .count()
}

fn export(body: &Body, name: &str) -> String {
    export_body(body, &corpus::options(name)).unwrap()
}

fn keywords(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|l| l.split_once('=').map(|(_, rest)| rest))
        .filter_map(|rest| rest.split_once('(').map(|(k, _)| k))
        .collect()
}

fn count(text: &str, keyword: &str) -> usize {
    keywords(text).iter().filter(|&&k| k == keyword).count()
}

fn assert_round_trips(body: &Body, name: &str) {
    let again = import(&export(body, name));
    assert_eq!(body.kind(), again.kind());
    assert_eq!(body.record().unwrap(), again.record().unwrap());
}

// The bodies are what the test says they are.

#[test]
fn the_sources_have_the_free_halfedges_the_tests_count_on() {
    assert_eq!(one_sided_square().faces().len(), 1);
    assert_eq!(free_halfedges(&one_sided_square()), 4);
    assert_eq!(open_box().faces().len(), 5);
    assert_eq!(free_halfedges(&open_box()), 4);
    assert_eq!(open_can().faces().len(), 2);
    assert_eq!(free_halfedges(&open_can()), 1);
    for body in [one_sided_square(), open_box(), open_can()] {
        assert_eq!(body.kind(), BodyKind::Sheet);
    }
}

// Golden files.

#[test]
fn the_one_sided_square_matches_its_golden_file() {
    let text = export(&one_sided_square(), "one_sided_square");
    assert_eq!(text, include_str!("golden/one_sided_square.stp"));
}

#[test]
fn the_open_box_matches_its_golden_file() {
    let text = export(&open_box(), "open_box");
    assert_eq!(text, include_str!("golden/open_box.stp"));
}

#[test]
fn the_golden_files_read_back_to_the_body_they_came_from() {
    let square = import(include_str!("golden/one_sided_square.stp"));
    assert_eq!(
        square.record().unwrap(),
        one_sided_square().record().unwrap()
    );
    let open = import(include_str!("golden/open_box.stp"));
    assert_eq!(open.record().unwrap(), open_box().record().unwrap());
}

// The model follows the kind; the shell follows the free edges.

#[test]
fn a_sheet_with_free_edges_is_a_surface_model_on_an_open_shell() {
    for (body, name) in [
        (one_sided_square(), "a"),
        (open_box(), "b"),
        (open_can(), "c"),
    ] {
        let text = export(&body, name);
        assert_eq!(count(&text, "SHELL_BASED_SURFACE_MODEL"), 1, "{name}");
        assert_eq!(count(&text, "OPEN_SHELL"), 1, "{name}");
        assert_eq!(count(&text, "CLOSED_SHELL"), 0, "{name}");
        assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 0, "{name}");
        assert_eq!(count(&text, "MANIFOLD_SURFACE_SHAPE_REPRESENTATION"), 1);
        assert_round_trips(&body, name);
    }
}

#[test]
fn the_open_box_is_not_written_as_a_solid() {
    // Its faces lie on six planes, which no test of one surface can see past.
    let text = export(&open_box(), "b");
    assert_eq!(count(&text, "ADVANCED_FACE"), 5);
    assert_eq!(count(&text, "ADVANCED_BREP_SHAPE_REPRESENTATION"), 0);
}

#[test]
fn one_free_halfedge_is_enough_to_open_the_shell() {
    assert_eq!(free_halfedges(&open_can()), 1);
    assert_eq!(count(&export(&open_can(), "c"), "OPEN_SHELL"), 1);
}

#[test]
fn no_free_halfedge_gives_a_closed_shell_under_a_surface_model() {
    let mut body = bodies::unit_box().unwrap();
    assert_eq!(free_halfedges(&body), 0);
    body.set_kind(BodyKind::Sheet);
    let text = export(&body, "t");
    assert_eq!(count(&text, "SHELL_BASED_SURFACE_MODEL"), 1);
    assert_eq!(count(&text, "CLOSED_SHELL"), 1);
    assert_eq!(count(&text, "OPEN_SHELL"), 0);
    assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 0);
    assert_eq!(count(&text, "MANIFOLD_SURFACE_SHAPE_REPRESENTATION"), 1);
    // The box's surfaces have domains the file does not hold, so the records
    // differ there; the kind and the shape of the body do not.
    let again = import(&text);
    assert_eq!(again.kind(), BodyKind::Sheet);
    assert_eq!(again.faces().len(), 6);
    assert_eq!(free_halfedges(&again), 0);
}

#[test]
fn a_solid_is_a_solid_brep_on_a_closed_shell() {
    let text = export(&bodies::unit_box().unwrap(), "t");
    assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 1);
    assert_eq!(count(&text, "CLOSED_SHELL"), 1);
    assert_eq!(count(&text, "SHELL_BASED_SURFACE_MODEL"), 0);
}

#[test]
fn a_solid_with_free_edges_is_still_a_closed_solid() {
    // It is not valid, and `validate` says so; a solid has no mapping onto an
    // open shell, so the file is the one it was before the kind decided.
    let mut body = open_box();
    body.set_kind(BodyKind::Solid);
    let text = export(&body, "t");
    assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 1);
    assert_eq!(count(&text, "CLOSED_SHELL"), 1);
    assert_eq!(count(&text, "OPEN_SHELL"), 0);
}

// The shell follows the free halfedges, not the number of faces: a two-sided
// sheet has none, so it is a closed shell under a surface model.

#[test]
fn a_two_sided_sheet_is_a_surface_model_on_a_closed_shell() {
    let mut body = bodies::two_sided_square().unwrap();
    body.set_kind(BodyKind::Sheet);
    let text = export(&body, "two_sided_square");
    assert_eq!(count(&text, "SHELL_BASED_SURFACE_MODEL"), 1);
    assert_eq!(count(&text, "CLOSED_SHELL"), 1);
    assert_eq!(count(&text, "OPEN_SHELL"), 0);
    assert_eq!(count(&text, "MANIFOLD_SOLID_BREP"), 0);
}

#[test]
fn the_square_sheet_is_the_one_sided_square() {
    let sheet = bodies::square_sheet().unwrap();
    assert_eq!(sheet.kind(), BodyKind::Sheet);
    assert_eq!(sheet.faces().len(), 1);
    assert_eq!(free_halfedges(&sheet), 4);
}

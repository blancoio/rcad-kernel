//! Task T3, part 2: export writes the tolerances a body stores, and import
//! can read the file's uncertainty back.
//!
//! The file has one uncertainty, not one per entity. Export writes the
//! caller's value, bit for bit, and refuses one under the largest value stored
//! on a vertex or an edge with `ExportError::UncertaintyBelowTolerance`, so a
//! file never claims to be tighter than its geometry. Import ignores
//! the file's uncertainty unless `use_file_uncertainty` is set; then a file
//! whose uncertainty `u` is at least the option's tolerance is imported at
//! `u.next_up()`, so that a gap of exactly `u` is accepted.
//!
//! Expected values are `f64` neighbours of 1e-4 and 1e-5, which are exact by
//! construction (`next_up` and `next_down`), and boundary gaps are written to
//! the file with every bit so that the gap is the number meant.

#[path = "../../topology/examples/shared/bodies.rs"]
mod bodies;
#[path = "../examples/shared/corpus.rs"]
mod corpus;

use numeric::Tolerance;
use std::collections::BTreeMap;
use step::{
    ExportError, ImportError, ImportOptions, ImportedBody, StepError, ToleranceOrigin, export_body,
    import_body,
};
use topology::{Body, Fault, IdSource};

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");
const SHEET: &str = include_str!("golden/square_sheet.stp");

const T: f64 = step::IMPORT_LINEAR_TOLERANCE_MM;
const KERNEL: f64 = 1e-5;

/// The bottom face's edges, by the numbers in their names.
const BOTTOM_EDGES: [u64; 4] = [8, 12, 16, 21];

fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn options(use_file_uncertainty: bool) -> ImportOptions {
    ImportOptions::default().with_use_file_uncertainty(use_file_uncertainty)
}

fn try_import(text: &str, use_file_uncertainty: bool) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &options(use_file_uncertainty), IdSource::new())
}

fn imported(text: &str, use_file_uncertainty: bool) -> ImportedBody {
    match try_import(text, use_file_uncertainty) {
        Ok(import) => import,
        Err(e) => panic!("refused: {e}"),
    }
}

fn export_at(body: &Body, caller: f64) -> Result<String, ExportError> {
    export_body(
        body,
        &corpus::options("box").with_length_uncertainty_mm(caller),
    )
}

/// `export_at` refuses `caller` as under `largest`.
fn assert_refused(body: &Body, caller: f64, largest: f64) {
    match export_at(body, caller) {
        Err(ExportError::UncertaintyBelowTolerance {
            requested,
            largest: l,
        }) => {
            assert_eq!(requested.to_bits(), caller.to_bits(), "{caller:e}");
            assert_eq!(l.to_bits(), largest.to_bits(), "{caller:e}");
        }
        other => panic!("{caller:e}: {:?}", other.map(|_| "written")),
    }
}

/// The uncertainty a file states, as the number in its
/// `UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(...`.
fn written(text: &str) -> f64 {
    let key = "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(";
    assert_eq!(text.matches(key).count(), 1);
    let rest = &text[text.find(key).unwrap() + key.len()..];
    let digits = &rest[..rest.find(')').unwrap()];
    digits.parse().unwrap_or_else(|_| panic!("{digits:?}"))
}

fn kernel_box() -> Body {
    let (_, build) = bodies::ALL.iter().find(|(n, _)| *n == "box").unwrap();
    build().unwrap()
}

fn edge_values(body: &Body) -> BTreeMap<u64, Option<f64>> {
    body.edges()
        .iter()
        .map(|(h, e)| (body.edges().id(h).unwrap().get(), e.tolerance()))
        .collect()
}

/// The box with its bottom plane moved up by `gap`, so each of the bottom
/// face's four edges is off it by exactly `gap`.
fn box_with_bottom_plane_at(gap: f64) -> String {
    edit(
        BOX,
        "#89=CARTESIAN_POINT('',(0.5,0.5,0.0));",
        &format!("#89=CARTESIAN_POINT('',(0.5,0.5,{}));", real(gap)),
    )
}

fn with_uncertainty(text: &str, u: f64) -> String {
    edit(
        text,
        "LENGTH_MEASURE(1.E-5)",
        &format!("LENGTH_MEASURE({})", real(u)),
    )
}

fn assert_bottom_edges(body: &Body, value: f64) {
    let values = edge_values(body);
    for id in BOTTOM_EDGES {
        assert_eq!(values[&id], Some(value), "edge {id}");
    }
    for (id, v) in &values {
        if !BOTTOM_EDGES.contains(id) {
            assert_eq!(*v, None, "edge {id}");
        }
    }
    for (_, vertex) in body.vertices().iter() {
        assert_eq!(vertex.tolerance(), None);
    }
}

/// A kernel box with `edge` and `vertex` values stored, either optional.
fn box_storing(edge: Option<f64>, vertex: Option<f64>) -> Body {
    let mut body = kernel_box();
    if let Some(value) = edge {
        let handle = body.edges().iter().next().map(|(h, _)| h).unwrap();
        body.set_edge_tolerance(handle, Some(value)).unwrap();
    }
    if let Some(value) = vertex {
        let handle = body.vertices().iter().next().map(|(h, _)| h).unwrap();
        body.set_vertex_tolerance(handle, Some(value)).unwrap();
    }
    body
}

// The options.

#[test]
fn the_file_uncertainty_is_not_read_unless_asked_for() {
    assert!(!ImportOptions::default().use_file_uncertainty);
    assert_eq!(
        ImportOptions::default().tolerance.linear(),
        step::IMPORT_LINEAR_TOLERANCE_MM
    );
}

#[test]
fn a_default_import_says_its_tolerance_came_from_the_options() {
    for text in [BOX, CYLINDER, SHEET] {
        let import = imported(text, false);
        assert_eq!(import.tolerance_origin, ToleranceOrigin::Options);
        assert_eq!(import.tolerance, ImportOptions::default().tolerance);
    }
}

// Our own files state 1e-5, under the option's tolerance: with the flag on,
// the tolerance is still the option's.
#[test]
fn a_file_of_ours_imports_the_same_with_the_flag_on() {
    for text in [BOX, CYLINDER, SHEET] {
        let off = imported(text, false);
        let on = imported(text, true);
        assert_eq!(on.tolerance_origin, ToleranceOrigin::Options);
        assert_eq!(on.tolerance, off.tolerance);
        assert_eq!(edge_values(&on.body), edge_values(&off.body));
    }
}

// Export: the caller's value, never under the body's largest.

#[test]
fn export_refuses_a_caller_value_under_a_stored_value() {
    let body = box_storing(Some(T), None);
    assert_refused(&body, KERNEL, T);
}

#[test]
fn export_writes_the_callers_value_when_it_is_larger() {
    let body = box_storing(Some(T), None);
    assert_eq!(written(&export_at(&body, 1e-3).unwrap()), 1e-3);
}

#[test]
fn export_writes_the_value_when_the_caller_and_the_body_are_equal() {
    let body = box_storing(Some(T), None);
    assert_eq!(written(&export_at(&body, T).unwrap()), T);
}

#[test]
fn a_value_stored_on_a_vertex_alone_counts() {
    let body = box_storing(None, Some(7e-5));
    assert_refused(&body, KERNEL, 7e-5);
    assert_eq!(written(&export_at(&body, 7e-5).unwrap()), 7e-5);
}

#[test]
fn the_largest_of_several_stored_values_is_the_one_named() {
    let body = box_storing(Some(6e-5), Some(3e-5));
    assert_refused(&body, KERNEL, 6e-5);
    assert_refused(&body, 4e-5, 6e-5);
    assert_eq!(written(&export_at(&body, 6e-5).unwrap()), 6e-5);
    let body = box_storing(Some(2e-5), Some(9e-5));
    assert_refused(&body, KERNEL, 9e-5);
    assert_refused(&body, 5e-5, 9e-5);
    assert_eq!(written(&export_at(&body, 9e-5).unwrap()), 9e-5);
}

// One ulp either side of the largest stored value: `<` refuses, `>=` writes.
#[test]
fn the_caller_is_refused_one_ulp_under_and_written_at_and_over() {
    let body = box_storing(Some(T), None);
    assert_refused(&body, T.next_down(), T);
    assert_eq!(
        written(&export_at(&body, T).unwrap()).to_bits(),
        T.to_bits()
    );
    assert_eq!(
        written(&export_at(&body, T.next_up()).unwrap()).to_bits(),
        T.next_up().to_bits()
    );
}

// The refusal says what was asked for and what the body needs.
#[test]
fn the_refusal_names_both_values() {
    let body = box_storing(Some(T), None);
    let message = export_at(&body, KERNEL).unwrap_err().to_string();
    assert!(message.contains(&format!("{KERNEL}")), "{message}");
    assert!(message.contains(&format!("{T}")), "{message}");
}

#[test]
fn a_body_with_no_stored_value_writes_the_callers_bit_for_bit() {
    let body = kernel_box();
    for caller in [KERNEL, 0.1 + 0.2, 7.3e-6, 1e-12, 2.5, f64::MIN_POSITIVE] {
        let text = export_at(&body, caller).unwrap();
        assert_eq!(written(&text).to_bits(), caller.to_bits(), "{caller}");
    }
}

#[test]
fn the_golden_files_are_unchanged() {
    let golden = [
        ("square_sheet", SHEET),
        ("box", BOX),
        ("cylinder", CYLINDER),
    ];
    for (name, build) in bodies::ALL {
        let body = build().unwrap();
        let text = export_body(&body, &corpus::options(name)).unwrap();
        let expected = golden.iter().find(|(n, _)| *n == name).unwrap().1;
        assert_eq!(text, expected, "{name}");
    }
}

#[test]
fn an_invalid_caller_value_is_refused_whatever_the_body_stores() {
    for body in [kernel_box(), box_storing(Some(T), Some(5e-5))] {
        for caller in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(
                matches!(
                    export_at(&body, caller),
                    Err(ExportError::Step(StepError::InvalidUncertainty { .. }))
                ),
                "{caller}"
            );
        }
    }
}

// The round trip at exactly the growth limit.

#[test]
fn an_edge_at_ten_times_the_kernel_tolerance_survives_export_and_import() {
    let gap = T.next_down();
    assert_eq!(gap.next_up(), T);
    let first = imported(&box_with_bottom_plane_at(gap), false);
    assert_bottom_edges(&first.body, T);
    // The growth limit, exactly: valid at the kernel's tolerance.
    assert_eq!(first.body.validate(Tolerance::default()), Ok(()));

    // The caller must state at least the edge's value.
    assert_refused(&first.body, KERNEL, T);
    let text = export_at(&first.body, T).unwrap();
    assert_eq!(written(&text), T);

    // Without the flag: the option's tolerance.
    let plain = imported(&text, false);
    assert_bottom_edges(&plain.body, T);
    assert_eq!(plain.tolerance.linear(), T);
    assert_eq!(plain.tolerance_origin, ToleranceOrigin::Options);
    assert_eq!(plain.body.validate(plain.tolerance), Ok(()));
    assert_eq!(plain.body.validate(Tolerance::default()), Ok(()));

    // With it: the file's uncertainty, and one ulp more.
    let file = imported(&text, true);
    assert_bottom_edges(&file.body, T);
    assert_eq!(file.tolerance.linear(), T.next_up());
    assert_eq!(file.tolerance.angular(), Tolerance::default().angular());
    assert_eq!(file.tolerance_origin, ToleranceOrigin::File);
    assert_eq!(file.body.validate(file.tolerance), Ok(()));
    assert_eq!(file.body.validate(Tolerance::default()), Ok(()));
}

// A gap exactly at the file's uncertainty.

fn file_with_gap_at_its_uncertainty() -> String {
    with_uncertainty(&box_with_bottom_plane_at(T), T)
}

#[test]
fn a_gap_exactly_at_the_files_uncertainty_needs_the_flag() {
    let text = file_with_gap_at_its_uncertainty();
    assert!(matches!(
        try_import(&text, false),
        Err(ImportError::CurveOffSurface { .. })
    ));

    let import = imported(&text, true);
    assert_eq!(import.tolerance_origin, ToleranceOrigin::File);
    assert_eq!(import.tolerance.linear(), T.next_up());
    assert_bottom_edges(&import.body, T.next_up());
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
    // The value is over the growth limit of the kernel's tolerance.
    let error = import.body.validate(Tolerance::default()).unwrap_err();
    assert_eq!(error.fault, Fault::ToleranceTooLoose);
}

#[test]
fn export_of_a_body_with_a_value_one_ulp_over_the_limit_needs_that_value() {
    let import = imported(&file_with_gap_at_its_uncertainty(), true);
    assert_refused(&import.body, T, T.next_up());
    let text = export_at(&import.body, T.next_up()).unwrap();
    assert_eq!(written(&text), T.next_up());
}

// Several trips: the stored value stays, and the tolerance moves up by at
// most one ulp a trip. Each export states the largest value the body stored,
// the least it may; the tolerance of a trip is one ulp over the uncertainty
// of the file it read, so it can rise on the first trip back and then holds.
#[test]
fn the_stored_value_is_stable_and_the_tolerance_rises_by_one_ulp_at_most_a_trip() {
    let mut text = file_with_gap_at_its_uncertainty();
    let mut previous: Option<f64> = None;
    let mut tolerances = Vec::new();
    for trip in 0..4 {
        // The flag is required every time.
        assert!(
            matches!(
                try_import(&text, false),
                Err(ImportError::CurveOffSurface { .. })
            ),
            "trip {trip}"
        );
        let import = imported(&text, true);
        assert_bottom_edges(&import.body, T.next_up());
        assert_eq!(import.tolerance_origin, ToleranceOrigin::File);
        assert_eq!(import.body.validate(import.tolerance), Ok(()));
        let now = import.tolerance.linear();
        if let Some(before) = previous {
            assert!(now >= before, "trip {trip}");
            assert!(now <= before.next_up(), "trip {trip}");
        }
        previous = Some(now);
        tolerances.push(now);
        assert_refused(&import.body, T, T.next_up());
        text = export_at(&import.body, T.next_up()).unwrap();
        assert_eq!(written(&text), T.next_up(), "trip {trip}");
    }
    assert_eq!(tolerances[0], T.next_up());
    assert_eq!(tolerances[1], T.next_up().next_up());
}

// The order of errors: what the body is, before what the caller asked for;
// a bad value before one that is too small.
#[test]
fn a_shape_export_cannot_write_is_named_before_the_uncertainty() {
    use geometry::{Cone, Frame, ParameterRange, Point3, Vector3};
    use std::sync::Arc;
    let t = Tolerance::default();
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    let v = ParameterRange::new(0.0, 3.0).unwrap();
    let cone = Arc::new(Cone::new(frame, 1.0, 0.5, ParameterRange::FULL_TURN, v, t).unwrap());
    let mut body = Body::new(IdSource::new());
    body.make_vertex_face_shell(Point3::new(1.0, 0.0, 0.0), cone)
        .unwrap();
    let vertex = body.vertices().iter().next().map(|(h, _)| h).unwrap();
    body.set_vertex_tolerance(vertex, Some(T)).unwrap();
    assert!(matches!(
        export_at(&body, KERNEL),
        Err(ExportError::Unsupported { .. })
    ));
}

#[test]
fn an_invalid_caller_value_is_named_before_one_under_the_body() {
    let body = box_storing(Some(T), None);
    for caller in [0.0, -1e-3, f64::NAN] {
        assert!(
            matches!(
                export_at(&body, caller),
                Err(ExportError::Step(StepError::InvalidUncertainty { .. }))
            ),
            "{caller}"
        );
    }
}

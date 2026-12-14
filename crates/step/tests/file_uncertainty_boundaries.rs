//! Task T3, part 2: the file's own length uncertainty, and the uncertainty an
//! export writes, at the boundaries.
//!
//! With `use_file_uncertainty` on, the import tolerance is the next `f64`
//! above the file's largest length uncertainty `u`, when that is strictly
//! over the option, which is when `u >= option`. A gap exactly at `u` is then
//! accepted: it is strictly under `u.next_up()`.

use numeric::Tolerance;
use step::{
    ExportError, ExportOptions, ImportError, ImportOptions, ImportedBody, ProductSpec, StepError,
    ToleranceOrigin, export_body,
};
use topology::{Fault, IdSource};

const BOX: &str = include_str!("golden/box.stp");

/// The option, `1e-4`.
const T: f64 = step::IMPORT_LINEAR_TOLERANCE_MM;
const K: f64 = 1e-5;

const FACE_EDGES: [u64; 4] = [8, 29, 42, 25];
const UNCERTAINTY: u32 = 13;

fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn options(use_file_uncertainty: bool) -> ImportOptions {
    ImportOptions::default()
        .with_tolerance(Tolerance::new(T, Tolerance::default().angular()).unwrap())
        .with_use_file_uncertainty(use_file_uncertainty)
}

fn import_with(text: &str, flag: bool) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    step::import_body(&file, &options(flag), IdSource::new())
}

/// The box with its length uncertainty set to `u`.
fn with_uncertainty(u: f64) -> String {
    edit(
        BOX,
        "LENGTH_MEASURE(1.E-5)",
        &format!("LENGTH_MEASURE({})", real(u)),
    )
}

fn corner_raised(text: &str, gap: f64) -> String {
    edit(
        text,
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        &format!("#55=CARTESIAN_POINT('',(0.0,0.0,{}));", real(gap)),
    )
}

fn plane_moved(text: &str, y: f64) -> String {
    edit(
        text,
        "#111=CARTESIAN_POINT('',(0.5,0.0,0.5));",
        &format!("#111=CARTESIAN_POINT('',(0.5,{},0.5));", real(y)),
    )
}

/// `text` with a second uncertainty `#171`, on `unit`, with value text
/// `value`, and the context's list set to `list`.
fn with_second(text: &str, value: &str, unit: &str, list: &str) -> String {
    let text = edit(
        text,
        "#170=SHAPE_DEFINITION_REPRESENTATION(#9,#169);",
        &format!(
            "#170=SHAPE_DEFINITION_REPRESENTATION(#9,#169);\n\
             #171=UNCERTAINTY_MEASURE_WITH_UNIT({value},{unit},'distance_accuracy_value','second');"
        ),
    );
    edit(
        &text,
        "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#13))",
        &format!("GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT({list})"),
    )
}

fn edge_values(import: &ImportedBody) -> Vec<(u64, Option<f64>)> {
    let body = &import.body;
    let mut v: Vec<_> = body
        .edges()
        .iter()
        .map(|(h, e)| (body.edges().id(h).unwrap().get(), e.tolerance()))
        .collect();
    v.sort_by_key(|x| x.0);
    v
}

fn vertex_values(import: &ImportedBody) -> Vec<(u64, Option<f64>)> {
    let body = &import.body;
    let mut v: Vec<_> = body
        .vertices()
        .iter()
        .map(|(h, x)| (body.vertices().id(h).unwrap().get(), x.tolerance()))
        .collect();
    v.sort_by_key(|x| x.0);
    v
}

// The file's uncertainty against the option.

#[test]
fn a_file_uncertainty_picks_the_tolerance_at_and_over_the_option() {
    let cases = [
        // (u, origin, linear tolerance of the import)
        (T.next_down(), ToleranceOrigin::Options, T),
        (T, ToleranceOrigin::File, T.next_up()),
        (T.next_up(), ToleranceOrigin::File, T.next_up().next_up()),
        (K, ToleranceOrigin::Options, T),
        (K.next_down(), ToleranceOrigin::Options, T),
    ];
    for (u, origin, linear) in cases {
        let import = import_with(&with_uncertainty(u), true).expect("accepted");
        assert_eq!(import.tolerance_origin, origin, "u = {u:e}");
        assert_eq!(import.tolerance.linear(), linear, "u = {u:e}");
        // The angular tolerance is the option's.
        assert_eq!(
            import.tolerance.angular(),
            Tolerance::default().angular(),
            "u = {u:e}"
        );
        assert_eq!(import.body.validate(import.tolerance), Ok(()), "u = {u:e}");
    }
}

#[test]
fn a_loose_file_uncertainty_is_used_with_the_flag_and_ignored_without() {
    let text = with_uncertainty(1e-2);
    let on = import_with(&text, true).expect("accepted");
    assert_eq!(on.tolerance_origin, ToleranceOrigin::File);
    assert_eq!(on.tolerance.linear(), 1e-2_f64.next_up());
    let off = import_with(&text, false).expect("accepted");
    assert_eq!(off.tolerance_origin, ToleranceOrigin::Options);
    assert_eq!(off.tolerance.linear(), T);
    // The flag is off by default.
    assert!(!ImportOptions::default().use_file_uncertainty);
}

#[test]
fn a_file_with_no_uncertainty_assignment_uses_the_options() {
    let text = edit(BOX, " GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#13))", "");
    let import = import_with(&text, true).expect("accepted");
    assert_eq!(import.tolerance_origin, ToleranceOrigin::Options);
    assert_eq!(import.tolerance.linear(), T);
}

#[test]
fn a_bare_real_is_a_length() {
    let text = edit(BOX, "LENGTH_MEASURE(1.E-5)", &real(T));
    let import = import_with(&text, true).expect("accepted");
    assert_eq!(import.tolerance_origin, ToleranceOrigin::File);
    assert_eq!(import.tolerance.linear(), T.next_up());
}

// Values that are not a positive, finite length.

#[test]
fn an_invalid_uncertainty_is_malformed_with_the_flag_and_imports_without() {
    for u in [0.0, -T, f64::MAX] {
        let text = with_uncertainty(u);
        match import_with(&text, true) {
            Err(ImportError::Malformed {
                keyword,
                instance,
                detail,
            }) => {
                assert_eq!(keyword, "UNCERTAINTY_MEASURE_WITH_UNIT", "{u:e}");
                assert_eq!(instance, UNCERTAINTY, "{u:e}");
                assert!(
                    detail.contains("is not a positive, finite length"),
                    "{u:e}: {detail}"
                );
            }
            other => panic!("{u:e}: {:?}", other.err()),
        }
        let off = import_with(&text, false).expect("imports with the flag off");
        assert_eq!(off.tolerance_origin, ToleranceOrigin::Options, "{u:e}");
        assert_eq!(off.tolerance.linear(), T, "{u:e}");
    }
}

#[test]
fn an_integer_zero_uncertainty_is_malformed() {
    let text = edit(BOX, "LENGTH_MEASURE(1.E-5)", "0");
    assert!(matches!(
        import_with(&text, true),
        Err(ImportError::Malformed {
            instance: UNCERTAINTY,
            ..
        })
    ));
}

#[test]
fn the_first_invalid_uncertainty_in_the_list_is_named() {
    // #13 is made 0.0; #171 is -1.0.
    let both =
        |list: &str| with_second(&with_uncertainty(0.0), "LENGTH_MEASURE(-1.0)", "#10", list);
    for (list, first) in [("(#13,#171)", 13), ("(#171,#13)", 171)] {
        match import_with(&both(list), true) {
            Err(ImportError::Malformed { instance, .. }) => assert_eq!(instance, first, "{list}"),
            other => panic!("{list}: {:?}", other.err()),
        }
    }
}

#[test]
fn an_invalid_uncertainty_is_named_even_beside_a_valid_larger_one() {
    let text = with_second(
        &with_uncertainty(0.0),
        "LENGTH_MEASURE(1.E-2)",
        "#10",
        "(#13,#171)",
    );
    assert!(matches!(
        import_with(&text, true),
        Err(ImportError::Malformed {
            instance: UNCERTAINTY,
            ..
        })
    ));
}

// Several uncertainties, and units.

#[test]
fn the_larger_of_two_length_uncertainties_decides() {
    for list in ["(#13,#171)", "(#171,#13)"] {
        // #13 is 1e-4 and #171 is 2e-4, then the other way round.
        for (first, second) in [(T, 2.0 * T), (2.0 * T, T)] {
            let text = with_second(
                &with_uncertainty(first),
                &format!("LENGTH_MEASURE({})", real(second)),
                "#10",
                list,
            );
            let import = import_with(&text, true).expect("accepted");
            assert_eq!(import.tolerance_origin, ToleranceOrigin::File, "{list}");
            assert_eq!(
                import.tolerance.linear(),
                (2.0 * T).next_up(),
                "{list} {first:e} {second:e}"
            );
        }
    }
}

#[test]
fn an_uncertainty_on_another_unit_is_ignored() {
    // #11 is the plane angle unit. A huge value, then an invalid one.
    for value in [
        "LENGTH_MEASURE(5.0)",
        "PLANE_ANGLE_MEASURE(5.0)",
        "0.0",
        "-1.0",
    ] {
        let text = with_second(BOX, value, "#11", "(#13,#171)");
        let import = import_with(&text, true).expect("accepted");
        assert_eq!(import.tolerance_origin, ToleranceOrigin::Options, "{value}");
        assert_eq!(import.tolerance.linear(), T, "{value}");
    }
}

// Error order.

#[test]
fn a_unit_error_comes_before_an_uncertainty_error() {
    let text = edit(
        &with_uncertainty(0.0),
        "SI_UNIT(.MILLI.,.METRE.)",
        "SI_UNIT($,.METRE.)",
    );
    assert!(
        matches!(
            import_with(&text, true),
            Err(ImportError::Unsupported { instance: 10, .. })
        ),
        "{:?}",
        import_with(&text, true).err()
    );
}

#[test]
fn an_uncertainty_error_comes_before_a_gap_error() {
    // A vertex off its curve, and a line off its plane, both over the option.
    for gap_text in [
        corner_raised(&with_uncertainty(0.0), T),
        plane_moved(&with_uncertainty(0.0), T),
    ] {
        assert!(matches!(
            import_with(&gap_text, true),
            Err(ImportError::Malformed {
                instance: UNCERTAINTY,
                ..
            })
        ));
    }
}

// A gap exactly at the uncertainty.

#[test]
fn a_line_off_its_plane_by_exactly_the_uncertainty_is_refused_without_the_flag() {
    let text = plane_moved(&with_uncertainty(T), T);
    assert!(matches!(
        import_with(&text, false),
        Err(ImportError::CurveOffSurface { face: 116, .. })
    ));
}

#[test]
fn a_line_off_its_plane_by_exactly_the_uncertainty_is_accepted_with_the_flag() {
    for h in [T, -T] {
        let text = plane_moved(&with_uncertainty(T), h);
        let import = import_with(&text, true).expect("accepted");
        assert_eq!(import.tolerance.linear(), T.next_up());
        assert_eq!(import.tolerance_origin, ToleranceOrigin::File);
        for (id, e) in edge_values(&import) {
            let want = FACE_EDGES.contains(&id).then(|| T.next_up());
            assert_eq!(e, want, "{h:e}, edge {id}");
        }
        for (id, v) in vertex_values(&import) {
            assert_eq!(v, None, "vertex {id}");
        }
        // Valid at the imported tolerance, but over the growth limit of the
        // default, so refused there.
        assert_eq!(import.body.validate(import.tolerance), Ok(()));
        let error = import.body.validate(Tolerance::default()).unwrap_err();
        assert_eq!(error.fault, Fault::ToleranceTooLoose, "{h:e}");
    }
}

#[test]
fn a_gap_just_over_the_uncertainty_is_refused_even_with_the_flag() {
    let text = plane_moved(&with_uncertainty(T), T.next_up());
    // T.next_up() is the tolerance: the gap is not strictly under it.
    assert!(matches!(
        import_with(&text, true),
        Err(ImportError::CurveOffSurface { face: 116, .. })
    ));
    let text = plane_moved(&with_uncertainty(T), T);
    assert!(import_with(&text, true).is_ok());
}

#[test]
fn a_vertex_off_its_curve_by_exactly_the_uncertainty_is_accepted_with_the_flag() {
    let text = corner_raised(&with_uncertainty(T), T);
    assert!(matches!(
        import_with(&text, false),
        Err(ImportError::VertexOffCurve { vertex: 56, .. })
    ));
    let import = import_with(&text, true).expect("accepted");
    for (id, v) in vertex_values(&import) {
        let want = (id == 1).then(|| T.next_up());
        assert_eq!(v, want, "vertex {id}");
    }
    for (id, e) in edge_values(&import) {
        assert_eq!(e, None, "edge {id}");
    }
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
}

// Export.

fn export_options(uncertainty: f64) -> ExportOptions {
    let product = ProductSpec {
        id: "t".to_string(),
        name: "t".to_string(),
        description: String::new(),
    };
    ExportOptions::new(product, "2026-01-02T03:04:05")
        .with_description("rcad corpus: t")
        .with_file_name("t.stp")
        .with_length_uncertainty_mm(uncertainty)
}

/// Export at `caller` is refused as under `largest`.
fn assert_refused(body: &topology::Body, caller: f64, largest: f64) {
    assert_eq!(
        export_body(body, &export_options(caller)).err(),
        Some(ExportError::UncertaintyBelowTolerance {
            requested: caller,
            largest
        }),
        "caller {caller:e}"
    );
}

/// The text of the uncertainty value the file states.
fn stated(file: &str) -> String {
    let at = file
        .find("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(")
        .expect("an uncertainty");
    let rest = &file[at + "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(".len()..];
    rest[..rest.find(')').unwrap()].to_string()
}

/// The box with one edge at `edge` and, if given, one vertex at `vertex`.
fn body_with(edge: Option<f64>, vertex: Option<f64>) -> topology::Body {
    let mut import = import_with(BOX, false).expect("the box imports");
    if let Some(x) = edge {
        let h = import.body.edges().iter().next().map(|(h, _)| h).unwrap();
        import.body.set_edge_tolerance(h, Some(x)).unwrap();
    }
    if let Some(x) = vertex {
        let h = import
            .body
            .vertices()
            .iter()
            .next()
            .map(|(h, _)| h)
            .unwrap();
        import.body.set_vertex_tolerance(h, Some(x)).unwrap();
    }
    import.body
}

#[test]
fn the_file_states_the_callers_value_at_or_over_the_body_and_refuses_under() {
    let body = body_with(Some(T), None);
    for caller in [K, T.next_down()] {
        assert_refused(&body, caller, T);
    }
    // Equal to the body's largest, and above it: the caller's, as given.
    for caller in [T, T.next_up(), 1e-3] {
        let file = export_body(&body, &export_options(caller)).expect("exports");
        assert_eq!(stated(&file), real(caller), "caller {caller:e}");
    }
}

#[test]
fn a_stored_vertex_value_counts_like_an_edge_value() {
    let body = body_with(None, Some(T));
    assert_refused(&body, K, T);
    assert_refused(&body, T.next_down(), T);
    let file = export_body(&body, &export_options(T)).expect("exports");
    assert_eq!(stated(&file), real(T));
    // Both: the larger is the one that counts.
    for body in [
        body_with(Some(2e-5), Some(T)),
        body_with(Some(T), Some(2e-5)),
    ] {
        assert_refused(&body, 5e-5, T);
        let file = export_body(&body, &export_options(T)).expect("exports");
        assert_eq!(stated(&file), real(T));
    }
}

#[test]
fn a_body_with_no_stored_values_writes_the_callers_value() {
    let body = body_with(None, None);
    for caller in [K, 3e-5, T] {
        let file = export_body(&body, &export_options(caller)).expect("exports");
        assert_eq!(stated(&file), real(caller));
    }
}

#[test]
fn an_invalid_caller_value_is_refused_even_when_the_body_has_stored_values() {
    for body in [
        body_with(Some(T), None),
        body_with(None, Some(T)),
        body_with(None, None),
    ] {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            match export_body(&body, &export_options(bad)) {
                Err(ExportError::Step(StepError::InvalidUncertainty { value })) => {
                    assert!(value.to_bits() == bad.to_bits(), "{bad}");
                }
                other => panic!("{bad}: {:?}", other.err()),
            }
        }
    }
}

// A body whose gap sits exactly at the uncertainty comes back with the same
// stored value, one ulp looser tolerance each trip.
#[test]
fn a_body_at_the_uncertainty_exports_and_reimports_with_the_same_stored_value() {
    let text = plane_moved(&with_uncertainty(T), T);
    let first = import_with(&text, true).expect("accepted");
    assert_refused(&first.body, K, T.next_up());
    let file = export_body(&first.body, &export_options(T.next_up())).expect("exports");
    assert_eq!(stated(&file), real(T.next_up()));
    let second = import_with(&file, true).expect("reimports");
    assert_eq!(second.tolerance_origin, ToleranceOrigin::File);
    assert_eq!(second.tolerance.linear(), T.next_up().next_up());
    assert_eq!(edge_values(&second), edge_values(&first));
    // Without the flag the option's tolerance is `T`, and the gap is `T`:
    // not strictly under it.
    assert!(matches!(
        import_with(&file, false),
        Err(ImportError::CurveOffSurface { .. })
    ));
}

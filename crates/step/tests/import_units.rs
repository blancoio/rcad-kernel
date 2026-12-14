//! Task X2: the length and plane angle units of a file.
//!
//! Lengths are scaled to millimetres once, as they are read. A file in
//! millimetres gives, bit for bit, what it gave before units were read.

use records::{CurveRecord, SurfaceRecord};
use step::{ImportError, ImportOptions, ImportedBody, import_body};
use topology::IdSource;

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");

const MM: &str = "#10=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));";
const RAD: &str = "#11=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));";

/// Every SI prefix a length unit may have, and its power of ten.
const PREFIXES: [(&str, i32); 16] = [
    ("EXA", 18),
    ("PETA", 15),
    ("TERA", 12),
    ("GIGA", 9),
    ("MEGA", 6),
    ("KILO", 3),
    ("HECTO", 2),
    ("DECA", 1),
    ("DECI", -1),
    ("CENTI", -2),
    ("MILLI", -3),
    ("MICRO", -6),
    ("NANO", -9),
    ("PICO", -12),
    ("FEMTO", -15),
    ("ATTO", -18),
];

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), IdSource::new())
}

fn imported(text: &str) -> ImportedBody {
    match import(text) {
        Ok(body) => body,
        Err(e) => panic!("import failed: {e}"),
    }
}

fn refused(text: &str) -> ImportError {
    match import(text) {
        Ok(_) => panic!("accepted"),
        Err(e) => e,
    }
}

/// The error's kind, keyword and instance; a detail is not compared.
fn shape(e: &ImportError) -> (&'static str, String, u32) {
    match e {
        ImportError::Malformed {
            keyword, instance, ..
        } => ("malformed", keyword.clone(), *instance),
        ImportError::Unsupported { keyword, instance } => {
            ("unsupported", keyword.clone(), *instance)
        }
        other => panic!("{other:?}"),
    }
}

fn assert_malformed(text: &str, keyword: &str, instance: u32) {
    assert_eq!(
        shape(&refused(text)),
        ("malformed", keyword.to_string(), instance)
    );
}

fn assert_unsupported(text: &str, keyword: &str, instance: u32) {
    assert_eq!(
        shape(&refused(text)),
        ("unsupported", keyword.to_string(), instance)
    );
}

/// `text` with the length unit (#10) replaced by `unit`, and `extra` added
/// after it.
fn with_length(text: &str, unit: &str, extra: &str) -> String {
    edit(text, MM, &format!("{unit}\n{extra}"))
}

fn with_si_length(text: &str, prefix: &str, name: &str) -> String {
    with_length(
        text,
        &format!("#10=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT({prefix},.{name}.));"),
        "",
    )
}

fn with_angle(text: &str, unit: &str, extra: &str) -> String {
    edit(text, RAD, &format!("{unit}\n{extra}"))
}

/// A unit converted from a length unit of `base`, by `factor` as written.
fn converted_length(factor: &str, base: &str) -> String {
    with_length(
        BOX,
        "#10=(CONVERSION_BASED_UNIT('INCH',#1001) LENGTH_UNIT() NAMED_UNIT(*));",
        &format!("#1001=LENGTH_MEASURE_WITH_UNIT({factor},#1002);\n#1002={base};"),
    )
}

const MM_BASE: &str = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))";
const INCH: &str = "LENGTH_MEASURE(25.4)";

fn positions(import: &ImportedBody) -> Vec<[f64; 3]> {
    let record = import.body.record().expect("records");
    record
        .vertices
        .iter()
        .map(|v| [v.position.x, v.position.y, v.position.z])
        .collect()
}

/// Every coordinate of every `CARTESIAN_POINT` written as `0.0`, `0.5` or
/// `1.0`, with the `1.0` replaced by `one` and the `0.5` by `half`.
fn points_with_unit_length(text: &str, one: &str, half: &str) -> String {
    text.lines()
        .map(|line| {
            if line.contains("=CARTESIAN_POINT(") {
                line.replace("1.0", one).replace("0.5", half)
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 4.0 * f64::EPSILON * a.abs().max(b.abs())
}

// Files in millimetres are read as before.

#[test]
fn a_file_in_millimetres_gives_the_same_body_as_its_values() {
    let body = imported(BOX);
    for p in positions(&body) {
        assert!(p.iter().all(|c| *c == 0.0 || *c == 1.0), "{p:?}");
    }
}

#[test]
fn a_negative_zero_coordinate_in_millimetres_keeps_its_sign() {
    let text = edit(
        BOX,
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        "#55=CARTESIAN_POINT('',(-0.0,0.0,0.0));",
    );
    let body = imported(&text);
    let record = body.body.record().unwrap();
    let corner = record.vertices.iter().find(|v| v.id.get() == 1).unwrap();
    assert_eq!(corner.position.x.to_bits(), (-0.0_f64).to_bits());
}

// Lengths.

#[test]
fn every_si_prefix_scales_lengths_to_millimetres() {
    for (prefix, power) in PREFIXES {
        // A box one millimetre across, written in the file's unit.
        let one = format!("1.E{}", -(power + 3));
        let half = format!("5.E{}", -(power + 3) - 1);
        let text = points_with_unit_length(
            &with_si_length(BOX, &format!(".{prefix}."), "METRE"),
            &one,
            &half,
        );
        let body = imported(&text);
        for p in positions(&body) {
            for c in p {
                assert!(c == 0.0 || close(c, 1.0), "{prefix}: {p:?}");
            }
        }
        assert_eq!(body.body.validate(body.tolerance), Ok(()), "{prefix}");
    }
}

#[test]
fn a_metre_is_a_thousand_millimetres_exactly() {
    let text = with_si_length(BOX, "$", "METRE");
    let body = imported(&text);
    let mut seen = positions(&body).into_iter().flatten().collect::<Vec<_>>();
    seen.sort_by(f64::total_cmp);
    seen.dedup();
    assert_eq!(seen, [0.0, 1000.0]);
}

#[test]
fn a_kilometre_and_a_micrometre_scale_up_and_down() {
    let km = imported(&with_si_length(BOX, ".KILO.", "METRE"));
    assert!(
        positions(&km)
            .iter()
            .flatten()
            .all(|c| *c == 0.0 || *c == 1e6)
    );
    let um = imported(&points_with_unit_length(
        &with_si_length(BOX, ".MICRO.", "METRE"),
        "1000.0",
        "500.0",
    ));
    for p in positions(&um).iter().flatten() {
        assert!(*p == 0.0 || *p == 1.0, "{p}");
    }
}

#[test]
fn an_inch_is_25_point_4_millimetres_rounded_once() {
    let body = imported(&converted_length(INCH, MM_BASE));
    for c in positions(&body).iter().flatten() {
        assert!(*c == 0.0 || *c == 25.4, "{c}");
    }
    let text = points_with_unit_length(&converted_length(INCH, MM_BASE), "3.0", "1.5");
    let body = imported(&text);
    for c in positions(&body).iter().flatten() {
        assert!(*c == 0.0 || *c == 3.0 * 25.4, "{c}");
    }
}

#[test]
fn an_inch_based_on_the_metre_is_the_same_inch() {
    let metre = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.))";
    let body = imported(&converted_length("LENGTH_MEASURE(0.0254)", metre));
    for c in positions(&body).iter().flatten() {
        assert!(*c == 0.0 || close(*c, 25.4), "{c}");
    }
}

#[test]
fn a_factor_written_as_an_integer_is_read() {
    let body = imported(&converted_length("LENGTH_MEASURE(10)", MM_BASE));
    for c in positions(&body).iter().flatten() {
        assert!(*c == 0.0 || *c == 10.0, "{c}");
    }
}

#[test]
fn the_same_part_in_millimetres_inches_and_metres_is_the_same_body() {
    let mm = imported(BOX);
    let metres = imported(&points_with_unit_length(
        &with_si_length(BOX, "$", "METRE"),
        "0.001",
        "0.0005",
    ));
    assert_eq!(positions(&mm), positions(&metres));
    // One inch is not an exact number of millimetres in a double: the file
    // holds 1/25.4, and the product is the value rounded once.
    let inch = (1.0_f64 / 25.4).to_string();
    let inches = imported(&points_with_unit_length(
        &converted_length(INCH, MM_BASE),
        &inch,
        &(0.5_f64 / 25.4).to_string(),
    ));
    for (a, b) in positions(&mm)
        .iter()
        .flatten()
        .zip(positions(&inches).iter().flatten())
    {
        assert!(close(*a, *b), "{a} {b}");
        assert!(*a == 0.0 || *b == (1.0_f64 / 25.4) * 25.4);
    }
}

#[test]
fn radii_and_placements_are_scaled_too() {
    let text = with_si_length(CYLINDER, "$", "METRE");
    let body = imported(&text);
    let record = body.body.record().unwrap();
    let mut radii = Vec::new();
    for e in &record.edges {
        if let CurveRecord::Circle { radius, .. } = e.curve {
            radii.push(radius);
        }
    }
    assert_eq!(radii, [1000.0, 1000.0]);
    let surface_radius = record.faces.iter().find_map(|f| match f.surface {
        SurfaceRecord::Cylinder { radius, .. } => Some(radius),
        _ => None,
    });
    assert_eq!(surface_radius, Some(1000.0));
    let top = positions(&body)
        .iter()
        .map(|p| p[2])
        .fold(f64::MIN, f64::max);
    assert_eq!(top, 2000.0);
}

#[test]
fn a_length_that_overflows_in_millimetres_is_refused() {
    let text = edit(
        &with_si_length(BOX, ".EXA.", "METRE"),
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        "#55=CARTESIAN_POINT('',(0.0,0.0,1.E300));",
    );
    assert_malformed(&text, "CARTESIAN_POINT", 55);
}

// Gaps are checked in millimetres whatever the file's unit.

fn box_in_inches_with_corner_raised(gap: f64) -> String {
    edit(
        &converted_length(INCH, MM_BASE),
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        &format!(
            "#55=CARTESIAN_POINT('',({}));",
            [
                "0.0".to_string(),
                "0.0".to_string(),
                step::encode_real(gap).unwrap()
            ]
            .join(",")
        ),
    )
}

#[test]
fn a_gap_at_the_tolerance_in_a_file_in_inches_is_refused_and_just_under_it_accepted() {
    let tolerance = step::IMPORT_LINEAR_TOLERANCE_MM;
    // The smallest gap in inches that is, scaled, no less than the tolerance.
    let mut at = tolerance / 25.4;
    while at * 25.4 < tolerance {
        at = at.next_up();
    }
    while (at.next_down()) * 25.4 >= tolerance {
        at = at.next_down();
    }
    let under = at.next_down();
    assert!(under * 25.4 < tolerance);
    let accepted = imported(&box_in_inches_with_corner_raised(under));
    assert_eq!(accepted.body.validate(accepted.tolerance), Ok(()));
    match refused(&box_in_inches_with_corner_raised(at)) {
        ImportError::VertexOffCurve { vertex: 56, .. } => {}
        other => panic!("{other:?}"),
    }
    match refused(&box_in_inches_with_corner_raised(at.next_up())) {
        ImportError::VertexOffCurve { vertex: 56, .. } => {}
        other => panic!("{other:?}"),
    }
}

// Errors in the length unit.

#[test]
fn a_context_with_two_length_units_fails() {
    let text = with_length(
        BOX,
        MM,
        "#1001=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.));",
    );
    let text = edit(&text, "((#10,#11,#12))", "((#10,#1001,#11,#12))");
    assert_malformed(&text, "GLOBAL_UNIT_ASSIGNED_CONTEXT", 14);
}

#[test]
fn a_unit_list_with_something_other_than_a_reference_fails() {
    let text = edit(BOX, "((#10,#11,#12))", "((#10,#11,#12,5))");
    assert_malformed(&text, "GLOBAL_UNIT_ASSIGNED_CONTEXT", 14);
}

#[test]
fn an_unknown_prefix_is_unsupported_and_a_wrong_name_malformed() {
    assert_unsupported(
        &with_si_length(BOX, ".FOO.", "METRE"),
        "LENGTH_UNIT NAMED_UNIT SI_UNIT",
        10,
    );
    assert_unsupported(
        &with_si_length(BOX, ".DEKA.", "METRE"),
        "LENGTH_UNIT NAMED_UNIT SI_UNIT",
        10,
    );
}

#[test]
fn a_length_unit_that_is_not_a_metre_is_malformed() {
    for (prefix, name) in [(".MILLI.", "GRAM"), ("$", "RADIAN"), (".DEKA.", "GRAM")] {
        let text = with_si_length(BOX, prefix, name);
        assert_malformed(&text, "LENGTH_UNIT NAMED_UNIT SI_UNIT", 10);
    }
}

#[test]
fn a_length_unit_that_is_neither_si_nor_converted_is_unsupported() {
    let text = with_length(BOX, "#10=(LENGTH_UNIT() NAMED_UNIT(*));", "");
    assert_unsupported(&text, "LENGTH_UNIT NAMED_UNIT", 10);
}

// Errors in a converted unit.

#[test]
fn a_converted_unit_whose_base_is_not_si_is_unsupported_at_the_base() {
    let text = converted_length(INCH, "(LENGTH_UNIT() NAMED_UNIT(*))");
    assert_unsupported(&text, "LENGTH_UNIT NAMED_UNIT", 1002);
}

#[test]
fn a_converted_unit_based_on_a_converted_unit_is_unsupported() {
    let text = converted_length(
        INCH,
        "(CONVERSION_BASED_UNIT('X',#1001) LENGTH_UNIT() NAMED_UNIT(*))",
    );
    assert_unsupported(&text, "CONVERSION_BASED_UNIT LENGTH_UNIT NAMED_UNIT", 1002);
}

#[test]
fn a_bad_factor_is_reported_before_a_bad_base() {
    let text = converted_length("25.4", "(LENGTH_UNIT() NAMED_UNIT(*))");
    assert_malformed(&text, "LENGTH_MEASURE_WITH_UNIT", 1001);
}

#[test]
fn a_factor_that_is_zero_negative_or_not_finite_is_malformed() {
    for factor in ["0.0", "-25.4", "1.E308"] {
        let metre = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.))";
        let text = converted_length(&format!("LENGTH_MEASURE({factor})"), metre);
        let (kind, keyword, instance) = shape(&refused(&text));
        assert_eq!(
            (kind, keyword.as_str(), instance),
            ("malformed", "LENGTH_MEASURE_WITH_UNIT", 1001),
            "{factor}"
        );
    }
}

#[test]
fn a_factor_that_is_not_a_length_measure_with_unit_is_unsupported() {
    let text = edit(
        &converted_length(INCH, MM_BASE),
        "#1001=LENGTH_MEASURE_WITH_UNIT",
        "#1001=PLANE_ANGLE_MEASURE_WITH_UNIT",
    );
    assert_unsupported(&text, "PLANE_ANGLE_MEASURE_WITH_UNIT", 1001);
}

// Plane angle units.

const DEGREE_FACTOR: &str = "PLANE_ANGLE_MEASURE(0.017453292519943295)";

fn degrees(factor: &str, base: &str) -> String {
    with_angle(
        BOX,
        "#11=(CONVERSION_BASED_UNIT('DEGREE',#1003) NAMED_UNIT(*) PLANE_ANGLE_UNIT());",
        &format!("#1003=PLANE_ANGLE_MEASURE_WITH_UNIT({factor},#1004);\n#1004={base};"),
    )
}

const RADIAN_BASE: &str = "(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.))";

#[test]
fn radians_and_degrees_are_accepted_and_change_no_length() {
    let radians = positions(&imported(BOX));
    assert_eq!(
        positions(&imported(&degrees(DEGREE_FACTOR, RADIAN_BASE))),
        radians
    );
    let prefixed = with_angle(
        BOX,
        "#11=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT(.MILLI.,.RADIAN.));",
        "",
    );
    assert_eq!(positions(&imported(&prefixed)), radians);
}

#[test]
fn a_file_with_no_angle_unit_is_accepted() {
    let text = edit(BOX, "((#10,#11,#12))", "((#10,#12))");
    imported(&text);
}

#[test]
fn a_context_with_two_plane_angle_units_fails() {
    let text = edit(BOX, "((#10,#11,#12))", "((#10,#11,#11,#12))");
    assert_malformed(&text, "GLOBAL_UNIT_ASSIGNED_CONTEXT", 14);
}

#[test]
fn an_unknown_angle_prefix_is_unsupported_and_a_wrong_name_malformed() {
    let unit = |prefix: &str, name: &str| {
        with_angle(
            BOX,
            &format!("#11=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT({prefix},.{name}.));"),
            "",
        )
    };
    assert_unsupported(
        &unit(".FOO.", "RADIAN"),
        "NAMED_UNIT PLANE_ANGLE_UNIT SI_UNIT",
        11,
    );
    assert_malformed(
        &unit("$", "METRE"),
        "NAMED_UNIT PLANE_ANGLE_UNIT SI_UNIT",
        11,
    );
}

#[test]
fn a_degree_factor_that_is_not_positive_or_whose_base_is_not_an_angle_fails() {
    assert_malformed(
        &degrees("PLANE_ANGLE_MEASURE(0.0)", RADIAN_BASE),
        "PLANE_ANGLE_MEASURE_WITH_UNIT",
        1003,
    );
    assert_unsupported(
        &degrees(DEGREE_FACTOR, MM_BASE),
        "LENGTH_UNIT NAMED_UNIT SI_UNIT",
        1004,
    );
}

// The order the units are checked in: length count, angle count, length
// scale, angle scale, then the shell.

#[test]
fn several_angle_units_are_reported_before_the_length_units_own_error() {
    let text = edit(
        &with_si_length(BOX, ".DEKA.", "METRE"),
        "((#10,#11,#12))",
        "((#10,#11,#11,#12))",
    );
    assert_malformed(&text, "GLOBAL_UNIT_ASSIGNED_CONTEXT", 14);
}

#[test]
fn a_length_units_own_error_is_reported_before_the_angle_units() {
    let text = with_angle(
        &with_si_length(BOX, ".DEKA.", "METRE"),
        "#11=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.METRE.));",
        "",
    );
    assert_unsupported(&text, "LENGTH_UNIT NAMED_UNIT SI_UNIT", 10);
}

#[test]
fn units_are_read_before_the_shell() {
    let text = edit(
        &with_si_length(BOX, ".FOO.", "METRE"),
        "#164=MANIFOLD_SOLID_BREP('box',#163);",
        "#164=MANIFOLD_SOLID_BREP('box',#12);",
    );
    assert_unsupported(&text, "LENGTH_UNIT NAMED_UNIT SI_UNIT", 10);
}

// Several representations of the body.

fn with_representation(text: &str, extra: &str) -> String {
    edit(
        text,
        "ENDSEC;\nEND-ISO",
        &format!("{extra}ENDSEC;\nEND-ISO"),
    )
}

#[test]
fn a_body_in_two_representations_with_the_same_units_imports() {
    let text = with_representation(
        BOX,
        "#171=ADVANCED_BREP_SHAPE_REPRESENTATION('again',(#164),#14);\n",
    );
    imported(&text);
}

#[test]
fn a_body_in_representations_with_different_units_fails() {
    let text = with_representation(
        BOX,
        "#171=ADVANCED_BREP_SHAPE_REPRESENTATION('again',(#164),#172);\n\
         #172=(GEOMETRIC_REPRESENTATION_CONTEXT(3) \
         GLOBAL_UNIT_ASSIGNED_CONTEXT((#1001,#11,#12)) REPRESENTATION_CONTEXT('','3D'));\n\
         #1001=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.));\n",
    );
    assert_malformed(&text, "MANIFOLD_SOLID_BREP", 164);
}

#[test]
fn many_representations_sharing_one_context_are_read_once() {
    let n = 20_000;
    let extra: String = (0..n)
        .map(|k| {
            format!(
                "#{}=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#164),#14);\n",
                2000 + k
            )
        })
        .collect();
    let long = vec!["#12"; n].join(",");
    let text = edit(
        &with_representation(BOX, &extra),
        "((#10,#11,#12))",
        &format!("((#10,#11,#12,{long}))"),
    );
    let start = std::time::Instant::now();
    imported(&text);
    assert!(start.elapsed().as_secs() < 3, "{:?}", start.elapsed());
}

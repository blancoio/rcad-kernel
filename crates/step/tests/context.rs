//! The AP242 header and context block, and the uncertainty helper.

use step::{
    AP242_APPLICATION_PROTOCOL_YEAR, AP242_ED4_OBJECT_ID, AP242_FILE_SCHEMA, AP242_SCHEMA_NAME,
    ContextIds, Header, ProductSpec, StepError, Value, context_uncertainty,
    write_ap242_header_and_context,
};

const GOLDEN: &str = include_str!("golden/context_only.stp");

fn header() -> Header {
    Header::ap242("rcad golden", "golden.stp", "2026-01-02T03:04:05")
}

fn product() -> ProductSpec {
    ProductSpec {
        id: "P1".to_string(),
        name: "Part".to_string(),
        description: String::new(),
    }
}

fn golden_output() -> String {
    let (w, _) = write_ap242_header_and_context(header(), &product(), 1e-5).unwrap();
    w.finish()
}

fn with_uncertainty(u: f64) -> Result<String, StepError> {
    let (w, _) = write_ap242_header_and_context(header(), &product(), u)?;
    Ok(w.finish())
}

/// The token inside `LENGTH_MEASURE(...)` on the uncertainty line.
fn uncertainty_token(file: &str) -> &str {
    let line = file
        .lines()
        .find(|l| l.starts_with("#13=UNCERTAINTY_MEASURE_WITH_UNIT("))
        .unwrap();
    let rest = line
        .strip_prefix("#13=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(")
        .unwrap();
    &rest[..rest.find(')').unwrap()]
}

const PERMUTATIONS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

#[test]
fn constants() {
    assert_eq!(
        AP242_SCHEMA_NAME,
        "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF"
    );
    assert_eq!(AP242_ED4_OBJECT_ID, "{ 1 0 10303 442 7 1 4 }");
    assert_eq!(
        AP242_FILE_SCHEMA,
        "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 7 1 4 }"
    );
    assert_eq!(
        AP242_FILE_SCHEMA,
        format!("{AP242_SCHEMA_NAME} {AP242_ED4_OBJECT_ID}")
    );
    assert_eq!(AP242_APPLICATION_PROTOCOL_YEAR, 2014);
}

#[test]
fn golden_header_and_context() {
    assert_eq!(golden_output(), GOLDEN);
}

#[test]
fn golden_file_is_well_formed() {
    assert!(GOLDEN.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));
    assert!(!GOLDEN.contains('\r'));
    assert_eq!(GOLDEN.lines().filter(|l| l.starts_with('#')).count(), 14);
}

#[test]
fn context_ids() {
    let (w, ids) = write_ap242_header_and_context(header(), &product(), 1e-5).unwrap();
    assert_eq!(ids.product_definition.get(), 8);
    assert_eq!(ids.product_definition_shape.get(), 9);
    assert_eq!(ids.length_unit.get(), 10);
    assert_eq!(ids.representation_context.get(), 14);
    assert_eq!(w.next_id().get(), 15);
}

#[test]
fn context_ids_are_copyable_and_comparable() {
    let (_, ids) = write_ap242_header_and_context(header(), &product(), 1e-5).unwrap();
    let copy: ContextIds = ids;
    assert_eq!(copy, ids);
}

#[test]
fn the_returned_writer_continues_at_the_next_id() {
    let (mut w, ids) = write_ap242_header_and_context(header(), &product(), 1e-5).unwrap();
    let id = w
        .add(
            "SHAPE_STUB",
            &[
                Value::Reference(ids.product_definition_shape),
                Value::Reference(ids.representation_context),
            ],
        )
        .unwrap();
    assert_eq!(id.get(), 15);
    let out = w.finish();
    assert!(
        out.contains("\n#15=SHAPE_STUB(#9,#14);\nENDSEC;\nEND-ISO-10303-21;\n"),
        "{out}"
    );
    // Everything before the new instance is the golden text.
    let prefix = &GOLDEN[..GOLDEN.len() - "ENDSEC;\nEND-ISO-10303-21;\n".len()];
    assert!(out.starts_with(prefix));
}

#[test]
fn output_is_deterministic() {
    assert_eq!(golden_output(), golden_output());
}

#[test]
fn task_35_content_is_not_written_yet() {
    let out = golden_output();
    assert!(!out.contains("SHAPE_DEFINITION_REPRESENTATION"));
    assert!(!out.contains("ADVANCED_BREP_SHAPE_REPRESENTATION"));
}

#[test]
fn product_strings_are_escaped() {
    let spec = ProductSpec {
        id: "P'1".to_string(),
        name: "Pärt\\".to_string(),
        description: "d\n".to_string(),
    };
    let (w, _) = write_ap242_header_and_context(header(), &spec, 1e-5).unwrap();
    let out = w.finish();
    let line = r"#4=PRODUCT('P''1','P\X2\00E4\X0\rt\\','d\X\0A',(#3));";
    assert!(out.is_ascii());
    let expected = GOLDEN.replace("#4=PRODUCT('P1','Part','',(#3));", line);
    assert_ne!(expected, GOLDEN);
    assert_eq!(out, expected);
}

#[test]
fn product_description_appears_on_the_product_line() {
    let spec = ProductSpec {
        id: "ID-7".to_string(),
        name: "Bracket".to_string(),
        description: "A bracket".to_string(),
    };
    let (w, _) = write_ap242_header_and_context(header(), &spec, 1e-5).unwrap();
    let out = w.finish();
    assert!(
        out.contains("\n#4=PRODUCT('ID-7','Bracket','A bracket',(#3));\n"),
        "{out}"
    );
}

#[test]
fn invalid_header_is_reported() {
    let mut h = header();
    h.description = vec![];
    assert_eq!(
        write_ap242_header_and_context(h, &product(), 1e-5).unwrap_err(),
        StepError::EmptyHeaderList {
            field: "description"
        }
    );
    let h = Header::ap242("d", "f.stp", "2026-01-02 03:04:05");
    assert_eq!(
        write_ap242_header_and_context(h, &product(), 1e-5).unwrap_err(),
        StepError::InvalidTimestamp {
            timestamp: "2026-01-02 03:04:05".to_string()
        }
    );
}

#[test]
fn over_long_product_string_is_reported() {
    let spec = ProductSpec {
        id: "a".repeat(32768),
        name: String::new(),
        description: String::new(),
    };
    assert_eq!(
        write_ap242_header_and_context(header(), &spec, 1e-5).unwrap_err(),
        StepError::StringTooLong { encoded_len: 32770 }
    );
}

#[test]
fn smallest_normal_uncertainty_is_accepted() {
    let out = with_uncertainty(f64::MIN_POSITIVE).unwrap();
    let token = uncertainty_token(&out);
    assert_eq!(token, "2.2250738585072014E-308");
    let back: f64 = token.parse().unwrap();
    assert_eq!(back.to_bits(), f64::MIN_POSITIVE.to_bits());
}

#[test]
fn smallest_subnormal_uncertainty_is_accepted() {
    let tiny = f64::from_bits(1);
    let out = with_uncertainty(tiny).unwrap();
    assert_eq!(uncertainty_token(&out), "5.E-324");
}

#[test]
fn zero_and_negative_uncertainty_are_refused() {
    for u in [0.0, -0.0, -1e-5, -f64::MIN_POSITIVE, f64::MIN] {
        assert!(
            matches!(
                with_uncertainty(u),
                Err(StepError::InvalidUncertainty { .. })
            ),
            "{u:e}"
        );
    }
    assert_eq!(
        with_uncertainty(-1e-5),
        Err(StepError::InvalidUncertainty { value: -1e-5 })
    );
}

#[test]
fn non_finite_uncertainty_is_refused() {
    assert!(matches!(
        with_uncertainty(f64::NAN),
        Err(StepError::InvalidUncertainty { value }) if value.is_nan()
    ));
    assert_eq!(
        with_uncertainty(f64::INFINITY),
        Err(StepError::InvalidUncertainty {
            value: f64::INFINITY
        })
    );
    assert_eq!(
        with_uncertainty(f64::NEG_INFINITY),
        Err(StepError::InvalidUncertainty {
            value: f64::NEG_INFINITY
        })
    );
}

#[test]
fn uncertainties_read_back_bit_exact() {
    for u in [1e-5, 1.5e-4, 0.1] {
        let out = with_uncertainty(u).unwrap();
        let back: f64 = uncertainty_token(&out).parse().unwrap();
        assert_eq!(back.to_bits(), u.to_bits(), "{u:e}");
    }
    assert_eq!(
        uncertainty_token(&with_uncertainty(1.5e-4).unwrap()),
        "0.00015"
    );
    assert_eq!(uncertainty_token(&with_uncertainty(0.1).unwrap()), "0.1");
}

#[test]
fn uncertainty_appears_in_the_context_line_chain() {
    let out = with_uncertainty(0.1).unwrap();
    assert!(
        out.contains(
            "\n#13=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.1),#10,'distance_accuracy_value','confusion accuracy');\n"
        ),
        "{out}"
    );
    assert!(out.contains("GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#13))"));
}

#[test]
fn context_uncertainty_takes_the_largest_in_every_order() {
    let v = [1e-5, 1.5e-4, 3e-6];
    for p in PERMUTATIONS {
        let got = context_uncertainty([v[p[0]], v[p[1]], v[p[2]]]).unwrap();
        assert_eq!(got.to_bits(), 1.5e-4f64.to_bits(), "order {p:?}");
    }
}

#[test]
fn context_uncertainty_largest_in_each_position() {
    assert_eq!(context_uncertainty([3.0, 2.0, 1.0]), Ok(3.0));
    assert_eq!(context_uncertainty([1.0, 3.0, 2.0]), Ok(3.0));
    assert_eq!(context_uncertainty([1.0, 2.0, 3.0]), Ok(3.0));
}

#[test]
fn context_uncertainty_single_and_equal_values() {
    assert_eq!(context_uncertainty([1e-5]), Ok(1e-5));
    assert_eq!(context_uncertainty([2e-5, 2e-5, 2e-5]), Ok(2e-5));
}

#[test]
fn context_uncertainty_accepts_any_iterator() {
    assert_eq!(context_uncertainty(vec![1.0, 4.0, 2.0]), Ok(4.0));
    assert_eq!(
        context_uncertainty([1u8, 2, 3].iter().map(|&n| f64::from(n))),
        Ok(3.0)
    );
    assert_eq!(context_uncertainty(std::iter::once(0.5)), Ok(0.5));
}

#[test]
fn context_uncertainty_of_nothing_is_an_error() {
    assert_eq!(
        context_uncertainty(std::iter::empty::<f64>()),
        Err(StepError::NoTolerances)
    );
    assert_eq!(
        context_uncertainty(Vec::<f64>::new()),
        Err(StepError::NoTolerances)
    );
}

#[test]
fn context_uncertainty_refuses_bad_values_wherever_they_are() {
    for bad in [0.0, -0.0, -1.0, f64::INFINITY, f64::NEG_INFINITY] {
        for p in PERMUTATIONS {
            let v = [1e-5, 1.0, bad];
            let got = context_uncertainty([v[p[0]], v[p[1]], v[p[2]]]);
            assert!(
                matches!(got, Err(StepError::InvalidUncertainty { value }) if value == bad),
                "bad {bad:?}, order {p:?}: {got:?}"
            );
        }
    }
    for p in PERMUTATIONS {
        let v = [1e-5, 1.0, f64::NAN];
        let got = context_uncertainty([v[p[0]], v[p[1]], v[p[2]]]);
        assert!(
            matches!(got, Err(StepError::InvalidUncertainty { value }) if value.is_nan()),
            "NaN, order {p:?}: {got:?}"
        );
    }
}

#[test]
fn context_uncertainty_single_bad_value() {
    assert_eq!(
        context_uncertainty([0.0]),
        Err(StepError::InvalidUncertainty { value: 0.0 })
    );
    assert_eq!(
        context_uncertainty([f64::MIN_POSITIVE]),
        Ok(f64::MIN_POSITIVE)
    );
    assert_eq!(
        context_uncertainty([f64::from_bits(1)]),
        Ok(f64::from_bits(1))
    );
}

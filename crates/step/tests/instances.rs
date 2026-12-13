//! Instance ids, references, complex instances and the file layout.

use step::{Header, InstanceId, Part21Writer, StepError, Value};

const STAMP: &str = "2026-01-02T03:04:05";

fn header() -> Header {
    Header::ap242("d", "f.stp", STAMP)
}

fn writer() -> Part21Writer {
    Part21Writer::new(header()).unwrap()
}

fn data_lines(file: &str) -> Vec<&str> {
    let start = file.find("\nDATA;\n").unwrap() + "\nDATA;\n".len();
    let end = file.rfind("ENDSEC;\nEND-ISO-10303-21;\n").unwrap();
    file[start..end].lines().collect()
}

/// An id that is valid in a writer that already holds `n` instances.
fn id_from_other_writer(n: usize) -> InstanceId {
    let mut w = writer();
    let mut last = None;
    for _ in 0..n {
        last = Some(w.add("X", &[]).unwrap());
    }
    last.unwrap()
}

#[test]
fn first_id_is_one() {
    let mut w = writer();
    assert_eq!(w.next_id().get(), 1);
    assert_eq!(w.add("X", &[]).unwrap().get(), 1);
}

#[test]
fn ids_are_sequential_and_match_next_id() {
    let mut w = writer();
    for expected in 1..=10u32 {
        let predicted = w.next_id();
        assert_eq!(predicted.get(), expected);
        let id = w.add("X", &[]).unwrap();
        assert_eq!(id, predicted);
        assert_eq!(id.get(), expected);
    }
    assert_eq!(w.next_id().get(), 11);
}

#[test]
fn ids_are_ordered_and_hashable() {
    let mut w = writer();
    let a = w.add("X", &[]).unwrap();
    let b = w.add("X", &[]).unwrap();
    assert!(a < b);
    assert_eq!(a, a);
    assert_ne!(a, b);
    let set: std::collections::HashSet<InstanceId> = [a, b, a].into_iter().collect();
    assert_eq!(set.len(), 2);
}

#[test]
fn reference_renders_as_hash_and_number() {
    let mut w = writer();
    let a = w.add("A", &[]).unwrap();
    w.add("B", &[Value::Reference(a)]).unwrap();
    let out = w.finish();
    assert_eq!(data_lines(&out), vec!["#1=A();", "#2=B(#1);"]);
}

#[test]
fn reference_to_any_earlier_instance_is_accepted() {
    let mut w = writer();
    let mut ids = Vec::new();
    for _ in 0..12 {
        ids.push(w.add("X", &[]).unwrap());
    }
    w.add(
        "L",
        &[Value::List(vec![
            Value::Reference(ids[11]),
            Value::Reference(ids[0]),
        ])],
    )
    .unwrap();
    let out = w.finish();
    assert_eq!(data_lines(&out)[12], "#13=L((#12,#1));");
}

#[test]
fn dangling_reference_to_the_next_id_is_refused() {
    let mut w = writer();
    let a = w.add("A", &[]).unwrap();
    assert_eq!(a.get(), 1);
    // A second writer, one instance further along, hands out #2.
    let two = id_from_other_writer(2);
    assert_eq!(two.get(), 2);
    assert_eq!(w.next_id(), two);
    assert_eq!(
        w.add("B", &[Value::Reference(two)]),
        Err(StepError::DanglingReference { id: 2 })
    );
}

#[test]
fn dangling_reference_to_the_next_id_via_next_id_is_refused() {
    let mut w = writer();
    w.add("A", &[]).unwrap();
    let next = w.next_id();
    assert_eq!(
        w.add("B", &[Value::Reference(next)]),
        Err(StepError::DanglingReference { id: 2 })
    );
}

#[test]
fn dangling_reference_beyond_the_next_id_is_refused() {
    let mut w = writer();
    w.add("A", &[]).unwrap();
    let beyond = id_from_other_writer(7);
    assert_eq!(
        w.add("B", &[Value::Reference(beyond)]),
        Err(StepError::DanglingReference { id: 7 })
    );
}

#[test]
fn reference_to_the_last_assigned_id_is_accepted() {
    let mut w = writer();
    w.add("A", &[]).unwrap();
    w.add("A", &[]).unwrap();
    let last = id_from_other_writer(2);
    // #2 now exists in w, so it is no longer dangling.
    w.add("B", &[Value::Reference(last)]).unwrap();
    let out = w.finish();
    assert_eq!(data_lines(&out)[2], "#3=B(#2);");
}

#[test]
fn self_reference_is_dangling() {
    let mut w = writer();
    let own = w.next_id();
    assert_eq!(
        w.add("A", &[Value::Reference(own)]),
        Err(StepError::DanglingReference { id: 1 })
    );
}

#[test]
fn failed_add_leaves_no_trace() {
    let mut clean = writer();
    clean.add("A", &[Value::Integer(1)]).unwrap();
    let expected = clean.finish();

    let mut w = writer();
    w.add("A", &[Value::Integer(1)]).unwrap();
    let before = w.next_id();

    let far = id_from_other_writer(9);
    assert!(w.add("lower", &[]).is_err());
    assert!(
        w.add("B", &[Value::Integer(1), Value::Real(f64::NAN)])
            .is_err()
    );
    assert!(
        w.add(
            "B",
            &[
                Value::string("fine"),
                Value::List(vec![Value::Real(f64::INFINITY)])
            ]
        )
        .is_err()
    );
    assert!(
        w.add("B", &[Value::Integer(1), Value::Reference(far)])
            .is_err()
    );
    assert!(
        w.add("B", &[Value::Enumeration("bad".to_string())])
            .is_err()
    );
    assert!(w.add("B", &[Value::string("a".repeat(40000))]).is_err());

    assert_eq!(w.next_id(), before);
    assert_eq!(w.finish(), expected);
}

#[test]
fn failed_add_then_success_reuses_the_id() {
    let mut w = writer();
    assert!(w.add("X", &[Value::Real(f64::NAN)]).is_err());
    let id = w.add("X", &[Value::Real(1.0)]).unwrap();
    assert_eq!(id.get(), 1);
    let out = w.finish();
    assert_eq!(data_lines(&out), vec!["#1=X(1.0);"]);
}

#[test]
fn failed_add_complex_leaves_no_trace() {
    let mut clean = writer();
    clean.add("A", &[]).unwrap();
    let expected = clean.finish();

    let mut w = writer();
    w.add("A", &[]).unwrap();
    // The first part is fine; the second is not.
    let r = w.add_complex(&[
        ("OK", &[Value::Integer(1)]),
        ("BAD", &[Value::Real(f64::NAN)]),
    ]);
    assert!(matches!(r, Err(StepError::NonFiniteReal { .. })));
    let r = w.add_complex(&[("OK", &[]), ("bad", &[])]);
    assert_eq!(
        r,
        Err(StepError::InvalidKeyword {
            keyword: "bad".to_string()
        })
    );
    assert_eq!(w.next_id().get(), 2);
    assert_eq!(w.finish(), expected);
}

#[test]
fn complex_instance() {
    let mut w = writer();
    let id = w
        .add_complex(&[
            ("LENGTH_UNIT", &[]),
            ("NAMED_UNIT", &[Value::Derived]),
            (
                "SI_UNIT",
                &[
                    Value::Enumeration("MILLI".to_string()),
                    Value::Enumeration("METRE".to_string()),
                ],
            ),
        ])
        .unwrap();
    assert_eq!(id.get(), 1);
    let out = w.finish();
    assert_eq!(
        data_lines(&out),
        vec!["#1=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));"]
    );
}

#[test]
fn complex_instance_keeps_the_order_given() {
    let mut w = writer();
    w.add_complex(&[("ZED", &[]), ("ALPHA", &[Value::Integer(1)]), ("MID", &[])])
        .unwrap();
    let out = w.finish();
    assert_eq!(data_lines(&out), vec!["#1=(ZED() ALPHA(1) MID());"]);
}

#[test]
fn complex_instance_with_one_part() {
    let mut w = writer();
    w.add_complex(&[("ONLY", &[Value::Unset])]).unwrap();
    let out = w.finish();
    assert_eq!(data_lines(&out), vec!["#1=(ONLY($));"]);
}

#[test]
fn complex_instance_takes_an_id_and_can_be_referenced() {
    let mut w = writer();
    let c = w.add_complex(&[("A", &[]), ("B", &[])]).unwrap();
    let next = w.add("USER", &[Value::Reference(c)]).unwrap();
    assert_eq!(c.get(), 1);
    assert_eq!(next.get(), 2);
    let out = w.finish();
    assert_eq!(data_lines(&out), vec!["#1=(A() B());", "#2=USER(#1);"]);
}

#[test]
fn complex_instance_dangling_reference_is_refused() {
    let mut w = writer();
    let own = w.next_id();
    assert_eq!(
        w.add_complex(&[("A", &[Value::Reference(own)])]),
        Err(StepError::DanglingReference { id: 1 })
    );
    assert_eq!(w.next_id().get(), 1);
}

#[test]
fn empty_complex_instance_is_an_error() {
    let mut w = writer();
    assert_eq!(w.add_complex(&[]), Err(StepError::EmptyComplexInstance));
    assert_eq!(w.next_id().get(), 1);
}

#[test]
fn simple_instance_without_parameters() {
    let mut w = writer();
    w.add("X", &[]).unwrap();
    let out = w.finish();
    assert_eq!(data_lines(&out), vec!["#1=X();"]);
}

#[test]
fn cartesian_point_line() {
    let mut w = writer();
    w.add(
        "CARTESIAN_POINT",
        &[
            Value::string(""),
            Value::List(vec![Value::Real(0.0), Value::Real(1.5), Value::Real(-2.0)]),
        ],
    )
    .unwrap();
    let out = w.finish();
    assert_eq!(
        data_lines(&out),
        vec!["#1=CARTESIAN_POINT('',(0.0,1.5,-2.0));"]
    );
}

#[test]
fn string_parameters_are_escaped() {
    let mut w = writer();
    w.add("X", &[Value::string("it's é")]).unwrap();
    let out = w.finish();
    assert_eq!(data_lines(&out), vec![r"#1=X('it''s \X2\00E9\X0\');"]);
}

#[test]
fn file_without_instances_has_an_empty_data_section() {
    let out = writer().finish();
    assert!(
        out.ends_with("\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n"),
        "{out}"
    );
    assert!(data_lines(&out).is_empty());
}

#[test]
fn file_layout() {
    let mut w = writer();
    w.add("X", &[]).unwrap();
    w.add("Y", &[Value::Integer(2)]).unwrap();
    let out = w.finish();
    assert!(out.starts_with("ISO-10303-21;\nHEADER;\n"), "{out}");
    assert!(
        out.ends_with("ENDSEC;\nDATA;\n#1=X();\n#2=Y(2);\nENDSEC;\nEND-ISO-10303-21;\n"),
        "{out}"
    );
}

#[test]
fn file_ends_with_endsec_and_end_marker_and_has_no_carriage_return() {
    let mut w = writer();
    w.add("X", &[Value::string("line\r\nbreak")]).unwrap();
    let out = w.finish();
    assert!(out.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));
    assert!(!out.ends_with("\n\n"));
    assert!(!out.contains('\r'));
    // The newline and carriage return inside the string are escaped.
    assert!(out.contains(r"'line\X\0D\X\0Abreak'"));
}

#[test]
fn output_is_ascii() {
    let mut w = writer();
    w.add("X", &[Value::string("π😀é")]).unwrap();
    assert!(w.finish().is_ascii());
}

#[test]
fn five_thousand_references_stay_on_one_line() {
    let mut w = writer();
    let a = w.add("A", &[]).unwrap();
    let refs = vec![Value::Reference(a); 5000];
    w.add("BIG", &[Value::List(refs)]).unwrap();
    let out = w.finish();
    let lines = data_lines(&out);
    assert_eq!(lines.len(), 2);
    let expected = format!("#2=BIG(({}));", vec!["#1"; 5000].join(","));
    assert_eq!(lines[1], expected);
    assert!(lines[1].len() > 10_000);
}

#[test]
fn writing_is_deterministic() {
    let build = || {
        let mut w = writer();
        let a = w.add("A", &[Value::Real(0.1 + 0.2)]).unwrap();
        w.add("B", &[Value::Reference(a), Value::string("x")])
            .unwrap();
        w.finish()
    };
    assert_eq!(build(), build());
}

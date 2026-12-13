//! How each `Value` kind is written, and which values are refused.

use step::{Header, InstanceId, Part21Writer, StepError, Value};

fn writer() -> Part21Writer {
    Part21Writer::new(Header::ap242("d", "f.stp", "2026-01-02T03:04:05")).unwrap()
}

/// The lines of the DATA section.
fn data_lines(file: &str) -> Vec<&str> {
    let start = file.find("\nDATA;\n").unwrap() + "\nDATA;\n".len();
    let end = file.rfind("ENDSEC;\nEND-ISO-10303-21;\n").unwrap();
    file[start..end].lines().collect()
}

/// Writes `X(params)` as instance #1 and returns the parameter text between
/// the parentheses.
fn render(params: &[Value]) -> Result<String, StepError> {
    let mut w = writer();
    w.add("X", params)?;
    let out = w.finish();
    let lines = data_lines(&out);
    assert_eq!(lines.len(), 1, "{out}");
    let line = lines[0];
    let inner = line
        .strip_prefix("#1=X(")
        .and_then(|l| l.strip_suffix(");"))
        .unwrap_or_else(|| panic!("unexpected line {line:?}"));
    Ok(inner.to_string())
}

fn one(v: Value) -> String {
    render(&[v]).unwrap()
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
fn integers() {
    assert_eq!(one(Value::Integer(0)), "0");
    assert_eq!(one(Value::Integer(7)), "7");
    assert_eq!(one(Value::Integer(-7)), "-7");
    assert_eq!(one(Value::Integer(i64::MAX)), "9223372036854775807");
    assert_eq!(one(Value::Integer(i64::MIN)), "-9223372036854775808");
}

#[test]
fn reals_inside_values_use_the_real_encoding() {
    assert_eq!(one(Value::Real(1.0)), "1.0");
    assert_eq!(one(Value::Real(-0.0)), "-0.0");
    assert_eq!(one(Value::Real(1e-5)), "1.E-5");
}

#[test]
fn strings() {
    assert_eq!(one(Value::string("")), "''");
    assert_eq!(one(Value::string("abc")), "'abc'");
    assert_eq!(one(Value::string(String::from("a'b"))), "'a''b'");
    assert_eq!(one(Value::String("é".to_string())), r"'\X2\00E9\X0\'");
}

#[test]
fn over_long_string_is_reported() {
    let r = render(&[Value::string("a".repeat(32768))]);
    assert_eq!(r, Err(StepError::StringTooLong { encoded_len: 32770 }));
    assert!(render(&[Value::string("a".repeat(32767))]).is_ok());
}

#[test]
fn booleans_are_enumerations() {
    assert_eq!(Value::bool(true), Value::Enumeration("T".to_string()));
    assert_eq!(Value::bool(false), Value::Enumeration("F".to_string()));
    assert_eq!(one(Value::bool(true)), ".T.");
    assert_eq!(one(Value::bool(false)), ".F.");
}

#[test]
fn enumerations() {
    for (name, text) in [
        ("T", ".T."),
        ("F", ".F."),
        ("MILLI", ".MILLI."),
        ("NOT_KNOWN", ".NOT_KNOWN."),
        ("_", "._."),
        ("_A1", "._A1."),
        ("A", ".A."),
        ("Z9_", ".Z9_."),
    ] {
        assert_eq!(one(Value::Enumeration(name.to_string())), text);
    }
}

#[test]
fn invalid_enumerations_are_refused() {
    for name in [
        "", "t", "1A", "A B", "A.", ".T.", "a", "Ab", "A-B", "É", "_a", "A\n", " A",
    ] {
        assert_eq!(
            render(&[Value::Enumeration(name.to_string())]),
            Err(StepError::InvalidEnumeration {
                name: name.to_string()
            }),
            "name {name:?}"
        );
    }
}

#[test]
fn unset_and_derived() {
    assert_eq!(one(Value::Unset), "$");
    assert_eq!(one(Value::Derived), "*");
    assert_eq!(render(&[Value::Unset, Value::Derived]).unwrap(), "$,*");
}

#[test]
fn no_parameters_gives_empty_parentheses() {
    assert_eq!(render(&[]).unwrap(), "");
}

#[test]
fn several_parameters_are_comma_separated_without_spaces() {
    assert_eq!(
        render(&[Value::Integer(1), Value::string("a"), Value::Real(2.0)]).unwrap(),
        "1,'a',2.0"
    );
}

#[test]
fn lists() {
    assert_eq!(one(Value::List(vec![])), "()");
    assert_eq!(
        one(Value::List(vec![Value::Integer(1), Value::Integer(2)])),
        "(1,2)"
    );
    assert_eq!(
        one(Value::List(vec![
            Value::List(vec![Value::Integer(1), Value::Integer(2)]),
            Value::List(vec![]),
        ])),
        "((1,2),())"
    );
    assert_eq!(
        one(Value::List(vec![Value::List(vec![Value::List(vec![])])])),
        "((()))"
    );
}

#[test]
fn mixed_list_with_a_reference() {
    let mut w = writer();
    let a = w.add("A", &[]).unwrap();
    w.add(
        "B",
        &[Value::List(vec![
            Value::Integer(-3),
            Value::Real(2.5),
            Value::string("s"),
            Value::Enumeration("E".to_string()),
            Value::Reference(a),
            Value::Unset,
            Value::Derived,
            Value::List(vec![]),
        ])],
    )
    .unwrap();
    let out = w.finish();
    assert_eq!(
        data_lines(&out),
        vec!["#1=A();", "#2=B((-3,2.5,'s',.E.,#1,$,*,()));"]
    );
}

#[test]
fn typed_values() {
    assert_eq!(
        one(Value::typed("LENGTH_MEASURE", Value::Real(1e-5))),
        "LENGTH_MEASURE(1.E-5)"
    );
    assert_eq!(
        one(Value::typed(String::from("LABEL"), Value::string("x"))),
        "LABEL('x')"
    );
    assert_eq!(one(Value::typed("COUNT", Value::Integer(3))), "COUNT(3)");
}

#[test]
fn typed_inside_a_list() {
    assert_eq!(
        one(Value::List(vec![
            Value::typed("LENGTH_MEASURE", Value::Real(1e-5)),
            Value::typed("LENGTH_MEASURE", Value::Real(2.0)),
        ])),
        "(LENGTH_MEASURE(1.E-5),LENGTH_MEASURE(2.0))"
    );
}

#[test]
fn typed_inside_typed() {
    assert_eq!(
        one(Value::typed("A", Value::typed("B", Value::Integer(1)))),
        "A(B(1))"
    );
}

#[test]
fn typed_keyword_is_validated() {
    for k in [
        "",
        "x",
        "length_measure",
        "1A",
        "A B",
        "A-B",
        "A.",
        "!",
        "!1",
        "!!A",
        "(A)",
    ] {
        assert_eq!(
            render(&[Value::typed(k, Value::Integer(1))]),
            Err(StepError::InvalidKeyword {
                keyword: k.to_string()
            }),
            "keyword {k:?}"
        );
    }
}

#[test]
fn typed_keyword_accepts_user_defined_form() {
    assert_eq!(
        one(Value::typed("!MY_TYPE", Value::Integer(1))),
        "!MY_TYPE(1)"
    );
}

#[test]
fn entity_keyword_is_validated() {
    for k in [
        "",
        "x",
        "cartesian_point",
        "1A",
        "A B",
        "A-B",
        "A.",
        "!",
        "!1",
        "!!A",
        "A(",
        " A",
    ] {
        let mut w = writer();
        assert_eq!(
            w.add(k, &[]),
            Err(StepError::InvalidKeyword {
                keyword: k.to_string()
            }),
            "keyword {k:?}"
        );
    }
}

#[test]
fn entity_keyword_accepts_valid_forms() {
    for k in [
        "X",
        "A1",
        "_A",
        "_",
        "CARTESIAN_POINT",
        "!FOO",
        "!FOO_1",
        "A_B_C_9",
    ] {
        let mut w = writer();
        w.add(k, &[]).unwrap();
        let out = w.finish();
        assert_eq!(data_lines(&out), vec![format!("#1={k}();").as_str()]);
    }
}

#[test]
fn error_inside_a_nested_list_is_reported() {
    let nested = |v: Value| Value::List(vec![Value::Integer(1), Value::List(vec![v])]);

    assert!(matches!(
        render(&[nested(Value::Real(f64::NAN))]),
        Err(StepError::NonFiniteReal { .. })
    ));
    assert!(matches!(
        render(&[nested(Value::Real(f64::INFINITY))]),
        Err(StepError::NonFiniteReal { .. })
    ));
    assert_eq!(
        render(&[nested(Value::Enumeration("t".to_string()))]),
        Err(StepError::InvalidEnumeration {
            name: "t".to_string()
        })
    );
    assert_eq!(
        render(&[nested(Value::typed("bad", Value::Integer(1)))]),
        Err(StepError::InvalidKeyword {
            keyword: "bad".to_string()
        })
    );
    assert_eq!(
        render(&[nested(Value::string("a".repeat(32768)))]),
        Err(StepError::StringTooLong { encoded_len: 32770 })
    );
}

#[test]
fn error_inside_a_typed_value_is_reported() {
    assert!(matches!(
        render(&[Value::typed("A", Value::typed("B", Value::Real(f64::NAN)))]),
        Err(StepError::NonFiniteReal { .. })
    ));
}

#[test]
fn dangling_reference_inside_a_nested_list_is_reported() {
    // An id from a writer holding five instances is not assigned in this one.
    let far = id_from_other_writer(5);
    assert_eq!(far.get(), 5);
    let r = render(&[Value::List(vec![Value::List(vec![Value::Reference(far)])])]);
    assert_eq!(r, Err(StepError::DanglingReference { id: 5 }));
}

#[test]
fn dangling_reference_inside_a_typed_value_is_reported() {
    let far = id_from_other_writer(2);
    let r = render(&[Value::typed("A", Value::Reference(far))]);
    assert_eq!(r, Err(StepError::DanglingReference { id: 2 }));
}

#[test]
fn value_equality_and_clone() {
    let v = Value::typed("A", Value::List(vec![Value::Integer(1), Value::Unset]));
    assert_eq!(v.clone(), v);
    assert_ne!(Value::Integer(1), Value::Real(1.0));
    assert_ne!(Value::Unset, Value::Derived);
}

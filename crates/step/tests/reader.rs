//! The Part 21 reader: structure, every value kind, comments, positions and
//! limits.

use step::{ReadErrorKind, ReadLimits, Value, read, read_with_limits};

/// A minimal valid file whose DATA section holds `body`, which starts at
/// line 6, column 1.
fn file(body: &str) -> String {
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('X'));\nENDSEC;\nDATA;\n{body}\nENDSEC;\nEND-ISO-10303-21;\n"
    )
}

fn params(body: &str) -> Vec<Value> {
    let f = read(file(body).as_bytes()).unwrap();
    f.instances[0].parts[0].params.clone()
}

fn one(param: &str) -> Value {
    let mut p = params(&format!("#1=A({param});"));
    assert_eq!(p.len(), 1);
    p.remove(0)
}

fn err_of(input: &str) -> step::ReadError {
    read(input.as_bytes()).unwrap_err()
}

fn data_err(body: &str) -> step::ReadError {
    err_of(&file(body))
}

#[test]
fn golden_context_only() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/context_only.stp"
    ))
    .unwrap();
    let f = read(text.as_bytes()).unwrap();
    let names: Vec<&str> = f.header.iter().map(|e| e.keyword.as_str()).collect();
    assert_eq!(names, ["FILE_DESCRIPTION", "FILE_NAME", "FILE_SCHEMA"]);
    assert_eq!(
        f.header[0].params,
        vec![
            Value::List(vec![Value::string("rcad golden")]),
            Value::string("2;1")
        ]
    );
    assert_eq!(f.header[1].params[1], Value::string("2026-01-02T03:04:05"));
    assert_eq!(f.instances.len(), 14);
    for (i, inst) in f.instances.iter().enumerate() {
        assert_eq!(inst.id.get() as usize, i + 1);
        assert_eq!(inst.line, 8 + i);
        assert_eq!(inst.column, 1);
    }
    let p2 = &f.instance(2).unwrap().parts[0];
    assert_eq!(p2.keyword, "APPLICATION_PROTOCOL_DEFINITION");
    assert_eq!(p2.params[2], Value::Integer(2014));
    assert!(matches!(p2.params[3], Value::Reference(id) if id.get() == 1));
    let p13 = &f.instance(13).unwrap().parts[0];
    assert_eq!(
        p13.params[0],
        Value::typed("LENGTH_MEASURE", Value::Real(1e-5))
    );
    let c10 = f.instance(10).unwrap();
    assert!(c10.complex);
    let kw: Vec<&str> = c10.parts.iter().map(|e| e.keyword.as_str()).collect();
    assert_eq!(kw, ["LENGTH_UNIT", "NAMED_UNIT", "SI_UNIT"]);
    assert_eq!(c10.parts[1].params, vec![Value::Derived]);
    assert_eq!(
        c10.parts[2].params,
        vec![
            Value::Enumeration("MILLI".into()),
            Value::Enumeration("METRE".into())
        ]
    );
    assert_eq!(f.instance(11).unwrap().parts[2].params[0], Value::Unset);
    assert!(!f.instance(1).unwrap().complex);
    assert!(f.instance(15).is_none());
    assert!(f.instance(0).is_none());
    assert_eq!(f.header_entity("FILE_NAME").unwrap().params.len(), 7);
    assert!(f.header_entity("NOPE").is_none());
}

#[test]
fn every_value_kind() {
    assert_eq!(one("42"), Value::Integer(42));
    assert_eq!(one("-7"), Value::Integer(-7));
    assert_eq!(one("+7"), Value::Integer(7));
    assert_eq!(one("007"), Value::Integer(7));
    assert_eq!(one("-0"), Value::Integer(0));
    assert_eq!(one("1.5"), Value::Real(1.5));
    assert_eq!(one("'hi'"), Value::string("hi"));
    assert_eq!(one(".T."), Value::bool(true));
    assert_eq!(
        one(".NOT_KNOWN_2."),
        Value::Enumeration("NOT_KNOWN_2".into())
    );
    assert_eq!(one("$"), Value::Unset);
    assert_eq!(one("*"), Value::Derived);
    assert_eq!(one("()"), Value::List(vec![]));
    assert_eq!(
        one("(1,(2,$),*)"),
        Value::List(vec![
            Value::Integer(1),
            Value::List(vec![Value::Integer(2), Value::Unset]),
            Value::Derived
        ])
    );
    assert_eq!(one("L(1)"), Value::typed("L", Value::Integer(1)));
    assert_eq!(
        one("!USER_1(1)"),
        Value::typed("!USER_1", Value::Integer(1))
    );
    assert_eq!(
        one("A(B(.X.))"),
        Value::typed("A", Value::typed("B", Value::Enumeration("X".into())))
    );
    assert_eq!(
        one("A((1,2))"),
        Value::typed("A", Value::List(vec![Value::Integer(1), Value::Integer(2)]))
    );
    let f = read(file("#1=A(#9);\n#9=B();").as_bytes()).unwrap();
    assert!(matches!(f.instances[0].parts[0].params[0], Value::Reference(id) if id.get() == 9));
    assert_eq!(params("#1=EMPTY();"), vec![]);
}

#[test]
fn references_may_point_forward_and_to_self() {
    let f = read(file("#1=A(#2,#1);\n#2=B();").as_bytes()).unwrap();
    assert_eq!(f.instances.len(), 2);
    let f = read(file("#7=A();\n#3=B(#7);").as_bytes()).unwrap();
    assert_eq!(f.instances[0].id.get(), 7);
    assert_eq!(f.instances[1].id.get(), 3);
    assert_eq!(f.instance(3).unwrap().parts[0].keyword, "B");
}

#[test]
fn instance_number_range() {
    assert!(read(file("#4294967295=A();").as_bytes()).is_ok());
    let e = data_err("#4294967296=A();");
    assert!(matches!(e.kind, ReadErrorKind::InstanceNumberOverflow));
    assert_eq!((e.line, e.column), (6, 1));
    let e = data_err("#1=A(#4294967296);");
    assert!(matches!(e.kind, ReadErrorKind::InstanceNumberOverflow));
    assert_eq!((e.line, e.column), (6, 6));
}

#[test]
fn complex_instances() {
    let f = read(file("#1=(A() B(1,'x') C(*));\n#2=(Z());").as_bytes()).unwrap();
    let c = &f.instances[0];
    assert!(c.complex);
    assert_eq!(c.parts.len(), 3);
    assert_eq!(
        c.parts[1].params,
        vec![Value::Integer(1), Value::string("x")]
    );
    // A complex instance of one part is still complex.
    assert!(f.instances[1].complex);
    assert_eq!(f.instances[1].parts.len(), 1);
}

#[test]
fn whitespace_between_tokens() {
    let f = read(
        file("#1 =\tA ( 1 ,\r\n 'x' , ( 2 ) , B ( 3 ) ) ;\r\n#2=(\nA ( )\nB ( ) ) ;").as_bytes(),
    )
    .unwrap();
    assert_eq!(f.instances[0].parts[0].params.len(), 4);
    assert_eq!(f.instances[1].parts.len(), 2);
}

#[test]
fn comments_between_any_tokens() {
    let text = "/* a */ISO-10303-21/**/;/* b */HEADER;/*c*/FILE_SCHEMA/*d*/(/*e*/(/*f*/'X'/*g*/)/*h*/)/*i*/;\
        ENDSEC/*j*/;DATA;/*k*/#1/*l*/=/*m*/A/*n*/(/*o*/1/*p*/,/*q*/(/*r*/)/*s*/,/*t*/B/*u*/(/*v*/$/*w*/)/*x*/)/*y*/;\
        #2=/*z*/(/*1*/C()/*2*/D()/*3*/);ENDSEC;END-ISO-10303-21;/* end */\n/* more */";
    let f = read(text.as_bytes()).unwrap();
    assert_eq!(f.header.len(), 1);
    assert_eq!(f.instances.len(), 2);
    assert_eq!(
        f.instances[0].parts[0].params,
        vec![
            Value::Integer(1),
            Value::List(vec![]),
            Value::typed("B", Value::Unset)
        ]
    );
}

#[test]
fn comment_oddities() {
    // Stars and slashes inside a comment, and a quote that is not a string.
    let f = read(file("/***/#1=/* ' ** / // */A('/* not a comment */');").as_bytes()).unwrap();
    assert_eq!(
        f.instances[0].parts[0].params,
        vec![Value::string("/* not a comment */")]
    );
    // Comments do not nest: the first `*/` ends it, so the rest is content.
    let e = data_err("/* /* */ */ #1=A();");
    assert_eq!((e.line, e.column), (6, 10));
    // A comment spanning lines moves the line count.
    let e = data_err("/* one\ntwo\nthree */ #1=A(,);");
    assert_eq!((e.line, e.column), (8, 15));
}

#[test]
fn error_display_has_line_and_column() {
    let e = data_err("#1=A(1,,2);");
    let s = e.to_string();
    assert!(s.contains("line 6"), "{s}");
    assert!(s.contains("column 8"), "{s}");
    assert_eq!((e.line, e.column), (6, 8));
    assert_eq!(e.offset, file("").find("DATA;").unwrap() + 6 + 7);
}

#[test]
fn positions_count_lf_and_crlf_alike() {
    let lf = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=A(1,,2);\nENDSEC;\nEND-ISO-10303-21;\n";
    let crlf = lf.replace('\n', "\r\n");
    let a = err_of(lf);
    let b = err_of(&crlf);
    assert_eq!((a.line, a.column), (5, 8));
    assert_eq!((b.line, b.column), (5, 8));
}

#[test]
fn instance_positions() {
    let f = read(file("#1=A();\n  #2=B(); #3=C();").as_bytes()).unwrap();
    let at: Vec<(usize, usize)> = f.instances.iter().map(|i| (i.line, i.column)).collect();
    assert_eq!(at, [(6, 1), (7, 3), (7, 11)]);
}

#[test]
fn integers_at_the_i64_boundary() {
    assert_eq!(one("9223372036854775807"), Value::Integer(i64::MAX));
    assert_eq!(one("-9223372036854775808"), Value::Integer(i64::MIN));
    let e = data_err("#1=A(9223372036854775808);");
    assert!(matches!(e.kind, ReadErrorKind::IntegerOverflow));
    assert_eq!((e.line, e.column), (6, 6));
    let e = data_err("#1=A(-9223372036854775809);");
    assert!(matches!(e.kind, ReadErrorKind::IntegerOverflow));
    assert_eq!((e.line, e.column), (6, 6));
    let e = data_err(&format!("#1=A(1,{});", "9".repeat(400)));
    assert!(matches!(e.kind, ReadErrorKind::IntegerOverflow));
    assert_eq!((e.line, e.column), (6, 8));
}

#[test]
fn reals_read_exactly() {
    let bits = |s: &str| match one(s) {
        Value::Real(x) => x.to_bits(),
        other => panic!("{other:?}"),
    };
    assert_eq!(bits("-0.0"), (-0.0f64).to_bits());
    assert_eq!(bits("0.0"), 0.0f64.to_bits());
    assert_eq!(bits("1."), 1.0f64.to_bits());
    assert_eq!(bits("1.E3"), 1000.0f64.to_bits());
    assert_eq!(bits("1.5E+3"), 1500.0f64.to_bits());
    assert_eq!(bits("-2.5E-7"), (-2.5e-7f64).to_bits());
    assert_eq!(bits("1.7976931348623157E308"), f64::MAX.to_bits());
    assert_eq!(bits("5.E-324"), 5e-324f64.to_bits());
    assert_eq!(bits("0.1"), 0.1f64.to_bits());
    assert_eq!(
        bits("123456789012345678901234567890.0"),
        1.2345678901234568e29f64.to_bits()
    );
    let long = format!("0.{}1", "0".repeat(5000));
    assert_eq!(bits(&long), 0.0f64.to_bits());
    assert_eq!(
        bits(&format!("0.{}1E5001", "0".repeat(5000))),
        1.0f64.to_bits()
    );
    // Underflow rounds to zero; it is not an error.
    assert_eq!(bits("1.E-999"), 0.0f64.to_bits());
}

#[test]
fn reals_out_of_range() {
    for s in [
        "1.E309",
        "1.8E308",
        "1.E99999999999999999999999999",
        &format!("{}.0", "1".repeat(400)),
    ] {
        let e = data_err(&format!("#1=A(0,{s});"));
        assert!(matches!(e.kind, ReadErrorKind::RealOutOfRange), "{s}");
        assert_eq!((e.line, e.column), (6, 8), "{s}");
    }
    assert!(read(file("#1=A(1.7976931348623157E308);").as_bytes()).is_ok());
}

#[test]
fn bad_real_syntax() {
    for s in ["1E5", "1.E", "1.E+", "1.5E-"] {
        let e = data_err(&format!("#1=A({s});"));
        assert!(
            matches!(e.kind, ReadErrorKind::InvalidReal),
            "{s}: {:?}",
            e.kind
        );
        assert_eq!((e.line, e.column), (6, 6), "{s}");
    }
    for s in [
        ".5", "-.5", "+.5", "1.5e3", "1.5.2", "0x10", "1_000", "--1", "Infinity", "NaN",
    ] {
        assert!(
            read(file(&format!("#1=A({s});")).as_bytes()).is_err(),
            "{s}"
        );
    }
}

#[test]
fn string_escapes_decode() {
    let s = |lit: &str| match one(lit) {
        Value::String(s) => s,
        other => panic!("{other:?}"),
    };
    assert_eq!(s("''"), "");
    assert_eq!(s("''''"), "'");
    assert_eq!(s("'a''b'"), "a'b");
    assert_eq!(s("'a\\\\b'"), "a\\b");
    assert_eq!(s("'\\X\\E9'"), "\u{e9}");
    assert_eq!(s("'\\X\\0A\\X\\7f'"), "\n\u{7f}");
    assert_eq!(s("'\\X\\00'"), "\0");
    assert_eq!(s("'\\X2\\00E900DF\\X0\\'"), "\u{e9}\u{df}");
    assert_eq!(s("'\\X2\\\\X0\\'"), "");
    assert_eq!(s("'a\\X2\\03C0\\X0\\b'"), "a\u{3c0}b");
    assert_eq!(s("'\\X4\\0001F600\\X0\\'"), "\u{1F600}");
    assert_eq!(s("'\\X4\\0010FFFF\\X0\\'"), "\u{10FFFF}");
    assert_eq!(s("'\\X4\\00000041\\X0\\'"), "A");
    assert_eq!(
        s("'\\X2\\03C0\\X0\\\\X4\\0001F600\\X0\\'"),
        "\u{3c0}\u{1F600}"
    );
    // A surrogate pair in an \X2\ run is one UTF-16 character.
    assert_eq!(s("'\\X2\\D83DDE00\\X0\\'"), "\u{1F600}");
    // \S\ shifts the next character into the upper half of ISO 8859-1.
    assert_eq!(s("'\\S\\i'"), "\u{e9}");
    assert_eq!(s("'\\S\\ '"), "\u{a0}");
    assert_eq!(s("'\\S\\~'"), "\u{fe}");
    // \PA\ selects the default page, which changes nothing.
    assert_eq!(s("'a\\PA\\b'"), "ab");
    // Raw UTF-8 is accepted.
    assert_eq!(s("'caf\u{e9} \u{1F600}'"), "caf\u{e9} \u{1F600}");
    // A backslash pair then quote text.
    assert_eq!(s("'\\\\''x'"), "\\'x");
}

#[test]
fn string_escape_errors() {
    let bad = |lit: &str| {
        let e = data_err(&format!("#1=A({lit});"));
        assert!(
            matches!(
                e.kind,
                ReadErrorKind::BadEscape { .. } | ReadErrorKind::UnsupportedDirective { .. }
            ),
            "{lit}: {:?}",
            e.kind
        );
        e
    };
    for lit in [
        "'\\'",
        "'\\q'",
        "'\\X'",
        "'\\X\\'",
        "'\\X\\4'",
        "'\\X\\4G'",
        "'\\X2\\00E\\X0\\'",
        "'\\X2\\00E9'",
        "'\\X2\\00E9\\X'",
        "'\\X2\\00E9\\X0'",
        "'\\X2\\00E9\\X4\\'",
        "'\\X2\\00G9\\X0\\'",
        "'\\X2\\D800\\X0\\'",
        "'\\X2\\DC00\\X0\\'",
        "'\\X2\\D83D0041\\X0\\'",
        "'\\X4\\0001F60\\X0\\'",
        "'\\X4\\00110000\\X0\\'",
        "'\\X4\\0000D800\\X0\\'",
        "'\\X4\\FFFFFFFF\\X0\\'",
        "'\\X0\\'",
        "'\\S\\\u{1}'",
        "'\\S\\\u{e9}'",
        "'\\P'",
        "'\\PAx'",
        "'\\N\\'",
    ] {
        bad(lit);
    }
    // The error points at the backslash that starts the bad directive.
    let e = bad("'ab\\X\\4G'");
    assert_eq!((e.line, e.column), (6, 9));
    let e = bad("'\\X2\\00E9\\X0\\\\X2\\D800\\X0\\'");
    assert_eq!((e.line, e.column), (6, 23));
    // Other code pages are named, not guessed.
    let e = data_err("#1=A('\\PB\\x');");
    assert!(
        matches!(&e.kind, ReadErrorKind::UnsupportedDirective { directive } if directive == "\\PB\\")
    );
    assert_eq!((e.line, e.column), (6, 7));
}

#[test]
fn string_content_errors() {
    // A line end or the end of input inside a string leaves it unterminated,
    // and the error points at the opening quote.
    for lit in ["'a\nb'", "'a\rb'", "'ab"] {
        let e = data_err(&format!("#1=A({lit});"));
        assert!(matches!(e.kind, ReadErrorKind::UnterminatedString), "{lit}");
        assert_eq!((e.line, e.column), (6, 6), "{lit}");
    }
    let e = err_of("ISO-10303-21;HEADER;ENDSEC;DATA;#1=A('ab");
    assert!(matches!(e.kind, ReadErrorKind::UnterminatedString));
    assert_eq!((e.line, e.column), (1, 38));
    for lit in ["'a\tb'", "'a\u{7f}b'", "'a\u{0}b'", "'a\u{1f}b'"] {
        let e = data_err(&format!("#1=A({lit});"));
        assert!(
            matches!(e.kind, ReadErrorKind::ControlCharacterInString { .. }),
            "{lit}"
        );
    }
    let e = data_err("#1=A('ab\tc');");
    assert_eq!((e.line, e.column), (6, 9));
    // Invalid UTF-8 bytes in a string.
    for bytes in [
        &b"\xff"[..],
        b"\xc3",
        b"\xc3(",
        b"\xe2\x82",
        b"\xf0\x9f\x98",
        b"\xed\xa0\x80",
        b"\xc0\x80",
    ] {
        let mut v = b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=A('x".to_vec();
        v.extend_from_slice(bytes);
        v.extend_from_slice(b"');\nENDSEC;\nEND-ISO-10303-21;\n");
        let e = read(&v).unwrap_err();
        assert!(
            matches!(e.kind, ReadErrorKind::InvalidUtf8),
            "{bytes:?} {:?}",
            e.kind
        );
        assert_eq!((e.line, e.column), (5, 8), "{bytes:?}");
    }
}

#[test]
fn nesting_depth_bound() {
    let nested = |n: usize| format!("{}1{}", "(".repeat(n), ")".repeat(n));
    let at = |limits: ReadLimits, n: usize| {
        read_with_limits(file(&format!("#1=A({});", nested(n))).as_bytes(), &limits)
    };
    let lim = |d: usize| ReadLimits {
        max_nesting_depth: d,
        ..ReadLimits::default()
    };
    // Exactly at the bound is accepted, one more is not.
    assert!(at(lim(5), 4).is_ok());
    assert!(at(lim(5), 5).is_ok());
    let e = at(lim(5), 6).unwrap_err();
    assert!(matches!(e.kind, ReadErrorKind::NestingTooDeep { limit: 5 }));
    assert_eq!((e.line, e.column), (6, 11));
    // Typed values nest like lists.
    let typed = |n: usize| format!("{}1{}", "T(".repeat(n), ")".repeat(n));
    let at_typed = |d: usize, n: usize| {
        read_with_limits(file(&format!("#1=A({});", typed(n))).as_bytes(), &lim(d))
    };
    assert!(at_typed(3, 3).is_ok());
    let e = at_typed(3, 4).unwrap_err();
    assert!(matches!(e.kind, ReadErrorKind::NestingTooDeep { limit: 3 }));
    assert_eq!((e.line, e.column), (6, 12));
    // A bound of zero allows no list or typed value at all.
    let bare = |p: &str| {
        let text = format!("ISO-10303-21;HEADER;ENDSEC;DATA;#1=A({p});ENDSEC;END-ISO-10303-21;");
        read_with_limits(text.as_bytes(), &lim(0))
    };
    assert!(bare("1").is_ok());
    assert!(matches!(
        bare("(1)").unwrap_err().kind,
        ReadErrorKind::NestingTooDeep { limit: 0 }
    ));
    assert!(bare("T(1)").is_err());
    // The default is generous for real files and finite for hostile ones.
    let d = ReadLimits::default().max_nesting_depth;
    assert!(d >= 16);
    assert!(at(ReadLimits::default(), d).is_ok());
    assert!(at(ReadLimits::default(), d + 1).is_err());
}

#[test]
fn hostile_nesting_does_not_overflow_the_stack() {
    let n = 1_000_000;
    let body = format!("#1=A({}", "(".repeat(n));
    let e = data_err(&body);
    assert!(matches!(e.kind, ReadErrorKind::NestingTooDeep { .. }));
    let body = format!("#1=A({}", "T(".repeat(n));
    assert!(matches!(
        data_err(&body).kind,
        ReadErrorKind::NestingTooDeep { .. }
    ));
    // Even a caller who asks for no bound is held to a hard one.
    let lim = ReadLimits {
        max_nesting_depth: usize::MAX,
        ..ReadLimits::default()
    };
    let text = file(&format!("#1=A({}1{});", "(".repeat(n), ")".repeat(n)));
    let e = read_with_limits(text.as_bytes(), &lim).unwrap_err();
    assert!(matches!(e.kind, ReadErrorKind::NestingTooDeep { .. }));
}

#[test]
fn input_size_bound() {
    let text = file("#1=A();");
    let n = text.len();
    let lim = |m: usize| ReadLimits {
        max_input_bytes: m,
        ..ReadLimits::default()
    };
    assert!(read_with_limits(text.as_bytes(), &lim(n)).is_ok());
    let e = read_with_limits(text.as_bytes(), &lim(n - 1)).unwrap_err();
    assert!(
        matches!(e.kind, ReadErrorKind::InputTooLarge { len, limit } if len == n && limit == n - 1)
    );
    assert_eq!((e.line, e.column, e.offset), (1, 1, 0));
    assert!(ReadLimits::default().max_input_bytes >= 1 << 20);
}

#[test]
fn keywords_are_upper_case() {
    assert!(read(file("#1=_A_1();").as_bytes()).is_ok());
    assert!(read(file("#1=!x();").as_bytes()).is_err());
    assert!(read(file("#1=a();").as_bytes()).is_err());
    assert!(read(file("#1=A_b();").as_bytes()).is_err());
    assert!(read(file("#1=1A();").as_bytes()).is_err());
    assert!(read(file("#1=!();").as_bytes()).is_err());
    assert!(read(file("#1=A(.t.);").as_bytes()).is_err());
    assert!(read(file("#1=A(.1.);").as_bytes()).is_err());
    assert!(read(file("#1=A(..);").as_bytes()).is_err());
}

#[test]
fn section_structure() {
    // An empty data section and an empty header are fine.
    let f = read(b"ISO-10303-21;HEADER;ENDSEC;DATA;ENDSEC;END-ISO-10303-21;").unwrap();
    assert!(f.header.is_empty() && f.instances.is_empty());
    // Header entities are kept untyped, whatever their keyword.
    let f = read(b"ISO-10303-21;HEADER;MY_THING(1,(2));FILE_SCHEMA(('S'));ENDSEC;DATA;ENDSEC;END-ISO-10303-21;")
        .unwrap();
    assert_eq!(f.header[0].keyword, "MY_THING");
    assert_eq!(f.header.len(), 2);
}

#[test]
fn unsupported_sections_are_named() {
    for (text, name) in [
        (
            "ISO-10303-21;HEADER;ENDSEC;DATA('a',('S'));ENDSEC;END-ISO-10303-21;",
            "DATA",
        ),
        (
            "ISO-10303-21;HEADER;ENDSEC;ANCHOR;ENDSEC;END-ISO-10303-21;",
            "ANCHOR",
        ),
        (
            "ISO-10303-21;HEADER;ENDSEC;REFERENCE;ENDSEC;END-ISO-10303-21;",
            "REFERENCE",
        ),
        (
            "ISO-10303-21;HEADER;ENDSEC;DATA;ENDSEC;SIGNATURE;ENDSEC;END-ISO-10303-21;",
            "SIGNATURE",
        ),
        (
            "ISO-10303-21;HEADER;ENDSEC;DATA;ENDSEC;DATA;ENDSEC;END-ISO-10303-21;",
            "DATA",
        ),
    ] {
        let e = err_of(text);
        assert!(
            matches!(&e.kind, ReadErrorKind::UnsupportedSection { name: n } if n == name),
            "{text}: {:?}",
            e.kind
        );
    }
}

#[test]
fn references_in_the_header_are_rejected() {
    let e = err_of(
        "ISO-10303-21;\nHEADER;\nFILE_NAME(#1);\nENDSEC;\nDATA;\n#1=A();\nENDSEC;\nEND-ISO-10303-21;\n",
    );
    assert!(matches!(e.kind, ReadErrorKind::ReferenceInHeader));
    assert_eq!((e.line, e.column), (3, 11));
}

#[test]
fn trailing_content_after_the_end() {
    let ok = format!("{}  \r\n\n/* x */  ", file("#1=A();"));
    assert!(read(ok.as_bytes()).is_ok());
    let text = format!("{}X", file("#1=A();"));
    let e = err_of(&text);
    assert!(matches!(e.kind, ReadErrorKind::TrailingContent));
    assert_eq!((e.line, e.column), (9, 1));
}

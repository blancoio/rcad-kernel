//! Malformed input: every case must be an error with a usable position and
//! never a panic.

use step::{ReadError, ReadErrorKind, read};

fn file(body: &str) -> String {
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('X'));\nENDSEC;\nDATA;\n{body}\nENDSEC;\nEND-ISO-10303-21;\n"
    )
}

/// The position an error reports must agree with its offset and the input.
fn check_position(input: &[u8], e: &ReadError) {
    assert!(e.offset <= input.len(), "{e}");
    let before = &input[..e.offset];
    let line = 1 + before.iter().filter(|&&b| b == b'\n').count();
    let line_start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    assert_eq!(e.line, line, "{e}");
    assert_eq!(e.column, e.offset - line_start + 1, "{e}");
    assert!(e.line >= 1 && e.column >= 1);
    assert!(!e.to_string().is_empty());
}

fn fails(input: &str) -> ReadError {
    let e = read(input.as_bytes()).unwrap_err();
    check_position(input.as_bytes(), &e);
    e
}

#[test]
fn positions_of_structural_errors() {
    let cases: Vec<(&str, String, usize, usize)> = vec![
        ("empty", String::new(), 1, 1),
        ("blank", "  \n\n ".to_string(), 3, 2),
        ("no magic", "HEADER;".to_string(), 1, 1),
        ("wrong magic", "ISO-10303-22;".to_string(), 1, 1),
        (
            "magic without semicolon",
            "ISO-10303-21\nHEADER;".to_string(),
            2,
            1,
        ),
        ("unbalanced open", file("#1=A((1);"), 6, 9),
        ("unbalanced close", file("#1=A(1));"), 6, 8),
        ("param list not closed", file("#1=A(1;"), 6, 7),
        ("missing semicolon", file("#1=A()\n#2=B();"), 7, 1),
        ("missing equals", file("#1 A();"), 6, 4),
        ("no number", file("#=A();"), 6, 2),
        ("no entity", file("#1=;"), 6, 4),
        ("empty complex", file("#1=();"), 6, 5),
        ("complex not closed", file("#1=(A();"), 6, 8),
        ("no instance number", file("A();"), 6, 1),
        ("keyword without parens", file("#1=A;"), 6, 5),
        ("double comma", file("#1=A(1,,2);"), 6, 8),
        ("trailing comma", file("#1=A(1,);"), 6, 8),
        ("leading comma", file("#1=A(,1);"), 6, 6),
        ("typed value empty", file("#1=A(B());"), 6, 8),
        ("typed value two args", file("#1=A(B(1,2));"), 6, 9),
        ("bare keyword value", file("#1=A(B);"), 6, 7),
        ("enumeration not closed", file("#1=A(.T);"), 6, 8),
        ("garbage byte", file("#1=A(\u{0});"), 6, 6),
        ("stray comment end", file("#1=A(1 */);"), 6, 8),
        (
            "header not closed",
            "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('X'));\nDATA;\nENDSEC;\nEND-ISO-10303-21;"
                .to_string(),
            4,
            5,
        ),
        (
            "no end marker",
            "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\n".to_string(),
            6,
            1,
        ),
        (
            "wrong end marker",
            "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-22;".to_string(),
            6,
            1,
        ),
        (
            "end without semicolon",
            "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21".to_string(),
            6,
            17,
        ),
        (
            "endsec without semicolon",
            "ISO-10303-21;\nHEADER;\nENDSEC\nDATA;\nENDSEC;\nEND-ISO-10303-21;".to_string(),
            4,
            1,
        ),
    ];
    for (name, text, line, col) in cases {
        let e = fails(&text);
        assert_eq!((e.line, e.column), (line, col), "{name}: {e}");
    }
}

#[test]
fn truncation_at_every_byte() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/context_only.stp"
    ))
    .unwrap();
    let bytes = text.as_bytes();
    // The file is complete once the final `;` is in.
    let complete = text.rfind(';').unwrap() + 1;
    for n in 0..complete {
        let e = read(&bytes[..n]).unwrap_err();
        check_position(&bytes[..n], &e);
    }
    for n in complete..=bytes.len() {
        assert!(read(&bytes[..n]).is_ok(), "prefix of {n} bytes");
    }
}

#[test]
fn truncation_inside_tokens_names_the_token() {
    let e = fails("ISO-10303-21;HEADER;ENDSEC;DATA;/* never closed");
    assert!(matches!(e.kind, ReadErrorKind::UnterminatedComment));
    assert_eq!((e.line, e.column), (1, 33));
    let e = fails("ISO-10303-21;HEADER;ENDSEC;DATA;#1=");
    assert!(matches!(e.kind, ReadErrorKind::UnexpectedEof { .. }));
    assert_eq!((e.line, e.column), (1, 36));
    let e = fails("ISO-10303-21;HEADER;ENDSEC;DATA;#1=A('x\\X2\\00E9");
    assert!(matches!(e.kind, ReadErrorKind::UnterminatedString));
    assert_eq!((e.line, e.column), (1, 38));
    let e = fails("ISO-10303-21;HEADER;ENDSEC;DATA;#1=A(1.");
    assert!(matches!(e.kind, ReadErrorKind::UnexpectedEof { .. }));
}

#[test]
fn dangling_references() {
    let e = fails(&file("#1=A(#2);"));
    assert!(matches!(e.kind, ReadErrorKind::DanglingReference { id: 2 }));
    assert_eq!((e.line, e.column), (6, 6));
    // The first one in the file is the one reported.
    let e = fails(&file("#1=A(#3,#2);\n#2=B();"));
    assert!(matches!(e.kind, ReadErrorKind::DanglingReference { id: 3 }));
    assert_eq!((e.line, e.column), (6, 6));
    let e = fails(&file("#1=A((B(#9)));"));
    assert!(matches!(e.kind, ReadErrorKind::DanglingReference { id: 9 }));
    assert_eq!((e.line, e.column), (6, 9));
    let e = fails(&file("#1=(A(#9) B());"));
    assert!(matches!(e.kind, ReadErrorKind::DanglingReference { id: 9 }));
    assert_eq!((e.line, e.column), (6, 7));
    // A reference to a later instance is not dangling.
    assert!(read(file("#1=A(#2);\n#2=B();").as_bytes()).is_ok());
    // A syntax error later in the file wins over an earlier dangling reference.
    let e = fails(&file("#1=A(#9);\n#2=A(,);"));
    assert!(matches!(e.kind, ReadErrorKind::Unexpected { .. }));
    assert_eq!(e.line, 7);
}

#[test]
fn duplicate_instances() {
    let e = fails(&file("#1=A();\n#1=B();"));
    assert!(matches!(
        e.kind,
        ReadErrorKind::DuplicateInstance {
            id: 1,
            first_line: 6
        }
    ));
    assert_eq!((e.line, e.column), (7, 1));
    let e = fails(&file("#5=A();\n#6=A();\n\n  #5=(B());"));
    assert!(matches!(
        e.kind,
        ReadErrorKind::DuplicateInstance {
            id: 5,
            first_line: 6
        }
    ));
    assert_eq!((e.line, e.column), (9, 3));
    // Equal numbers with different spelling are the same instance.
    let e = fails(&file("#1=A();\n#001=B();"));
    assert!(matches!(
        e.kind,
        ReadErrorKind::DuplicateInstance { id: 1, .. }
    ));
}

#[test]
fn huge_numbers() {
    for digits in [19usize, 20, 400, 100_000] {
        let big = "9".repeat(digits);
        let r = read(file(&format!("#1=A({big});")).as_bytes());
        match r {
            Ok(_) => panic!("{digits} digits should overflow"),
            Err(e) => {
                assert!(matches!(e.kind, ReadErrorKind::IntegerOverflow), "{digits}");
                assert_eq!((e.line, e.column), (6, 6));
            }
        }
    }
    let e = fails(&file(&format!("#1=A(-{});", "9".repeat(400))));
    assert!(matches!(e.kind, ReadErrorKind::IntegerOverflow));
    let e = fails(&file(&format!("#1=A({}.0);", "9".repeat(100_000))));
    assert!(matches!(e.kind, ReadErrorKind::RealOutOfRange));
    let e = fails(&file(&format!("#1=A(1.E{});", "9".repeat(10_000))));
    assert!(matches!(e.kind, ReadErrorKind::RealOutOfRange));
    let e = fails(&file(&format!("#1=A(#{});", "9".repeat(50))));
    assert!(matches!(e.kind, ReadErrorKind::InstanceNumberOverflow));
    // A huge negative exponent is an underflow, which reads as zero.
    assert!(read(file(&format!("#1=A(1.E-{});", "9".repeat(10_000))).as_bytes()).is_ok());
}

#[test]
fn stray_bytes_outside_strings() {
    for b in [0u8, 1, 0x1f, 0x7f, 0x80, 0xc3, 0xff] {
        let mut v = b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=A(".to_vec();
        v.push(b);
        v.extend_from_slice(b");\nENDSEC;\nEND-ISO-10303-21;\n");
        let e = read(&v).unwrap_err();
        check_position(&v, &e);
        assert_eq!((e.line, e.column), (5, 6), "byte {b:#x}");
    }
    // A byte-order mark is not part of Part 21.
    let mut v = vec![0xEF, 0xBB, 0xBF];
    v.extend_from_slice(file("#1=A();").as_bytes());
    let e = read(&v).unwrap_err();
    assert_eq!((e.line, e.column), (1, 1));
}

#[test]
fn many_small_errors_never_panic() {
    // Every one-byte deletion and every one-byte replacement of a small
    // valid file by a hostile byte is either read or rejected cleanly.
    let text = file("#1=A(1,2.5E3,'a''b\\X2\\00E9\\X0\\',(#2,$,*),.T.,L(3));\n#2=(B() C(1));");
    let bytes = text.as_bytes();
    for i in 0..bytes.len() {
        let mut deleted = bytes.to_vec();
        deleted.remove(i);
        if let Err(e) = read(&deleted) {
            check_position(&deleted, &e);
        }
        for r in [
            b'\'', b'\\', b'(', b')', b',', b';', b'#', b'/', b'*', b'.', 0u8, 0xff, b'9',
        ] {
            let mut m = bytes.to_vec();
            m[i] = r;
            if let Err(e) = read(&m) {
                check_position(&m, &e);
            }
        }
    }
}

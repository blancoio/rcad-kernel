//! Header validation and layout.

use step::{AP242_FILE_SCHEMA, Header, Part21Writer, StepError};

const STAMP: &str = "2026-01-02T03:04:05";

fn base() -> Header {
    Header::ap242("desc", "f.stp", STAMP)
}

fn with_stamp(stamp: &str) -> Result<Part21Writer, StepError> {
    Part21Writer::new(Header::ap242("d", "f.stp", stamp))
}

fn header_section(file: &str) -> &str {
    let end = file.find("ENDSEC;\n").unwrap() + "ENDSEC;\n".len();
    &file[..end]
}

#[test]
fn ap242_defaults() {
    let h = Header::ap242("a description", "part.stp", STAMP);
    assert_eq!(h.description, vec!["a description".to_string()]);
    assert_eq!(h.implementation_level, "2;1");
    assert_eq!(h.file_name, "part.stp");
    assert_eq!(h.time_stamp, STAMP);
    assert_eq!(h.author, vec![String::new()]);
    assert_eq!(h.organization, vec![String::new()]);
    assert_eq!(h.preprocessor_version, "");
    assert_eq!(h.originating_system, "");
    assert_eq!(h.authorization, "");
    assert_eq!(h.schemas, vec![AP242_FILE_SCHEMA.to_string()]);
}

#[test]
fn custom_header_layout() {
    let h = Header {
        description: vec!["a".to_string(), "b".to_string()],
        implementation_level: "2;1".to_string(),
        file_name: "f.stp".to_string(),
        time_stamp: STAMP.to_string(),
        author: vec!["Ann".to_string(), "Bob".to_string()],
        organization: vec!["Org".to_string()],
        preprocessor_version: "pp".to_string(),
        originating_system: "sys".to_string(),
        authorization: "auth".to_string(),
        schemas: vec!["S1".to_string(), "S2".to_string()],
    };
    let out = Part21Writer::new(h).unwrap().finish();
    let expected = "ISO-10303-21;\n\
HEADER;\n\
FILE_DESCRIPTION(('a','b'),'2;1');\n\
FILE_NAME('f.stp','2026-01-02T03:04:05',('Ann','Bob'),('Org'),'pp','sys','auth');\n\
FILE_SCHEMA(('S1','S2'));\n\
ENDSEC;\n\
DATA;\n\
ENDSEC;\n\
END-ISO-10303-21;\n";
    assert_eq!(out, expected);
}

#[test]
fn entities_come_in_the_standard_order() {
    let out = Part21Writer::new(base()).unwrap().finish();
    let d = out.find("FILE_DESCRIPTION(").unwrap();
    let n = out.find("FILE_NAME(").unwrap();
    let s = out.find("FILE_SCHEMA(").unwrap();
    assert!(d < n && n < s);
    let lines: Vec<&str> = header_section(&out).lines().collect();
    assert_eq!(lines.len(), 6);
    assert_eq!(lines[0], "ISO-10303-21;");
    assert_eq!(lines[1], "HEADER;");
    assert!(lines[2].starts_with("FILE_DESCRIPTION("));
    assert!(lines[3].starts_with("FILE_NAME("));
    assert!(lines[4].starts_with("FILE_SCHEMA("));
    assert_eq!(lines[5], "ENDSEC;");
}

#[test]
fn empty_lists_are_refused() {
    let mut h = base();
    h.description = vec![];
    assert_eq!(
        Part21Writer::new(h).unwrap_err(),
        StepError::EmptyHeaderList {
            field: "description"
        }
    );

    let mut h = base();
    h.author = vec![];
    assert_eq!(
        Part21Writer::new(h).unwrap_err(),
        StepError::EmptyHeaderList { field: "author" }
    );

    let mut h = base();
    h.organization = vec![];
    assert_eq!(
        Part21Writer::new(h).unwrap_err(),
        StepError::EmptyHeaderList {
            field: "organization"
        }
    );

    let mut h = base();
    h.schemas = vec![];
    assert_eq!(
        Part21Writer::new(h).unwrap_err(),
        StepError::EmptyHeaderList { field: "schemas" }
    );
}

#[test]
fn file_name_length_boundary() {
    let mut h = base();
    h.file_name = "n".repeat(256);
    assert!(Part21Writer::new(h).is_ok());

    let mut h = base();
    h.file_name = "n".repeat(257);
    assert_eq!(
        Part21Writer::new(h).unwrap_err(),
        StepError::HeaderStringTooLong {
            field: "file_name",
            len: 257
        }
    );

    let mut h = base();
    h.file_name = "n".repeat(255);
    assert!(Part21Writer::new(h).is_ok());
}

#[test]
fn lengths_count_characters_not_bytes_or_escapes() {
    let mut h = base();
    h.file_name = "é".repeat(256);
    let out = Part21Writer::new(h).unwrap().finish();
    assert!(out.is_ascii());
    // One run of 256 characters is a single escape.
    assert!(out.contains(&format!(r"FILE_NAME('\X2\{}\X0\'", "00E9".repeat(256))));

    let mut h = base();
    h.file_name = "é".repeat(257);
    assert_eq!(
        Part21Writer::new(h).unwrap_err(),
        StepError::HeaderStringTooLong {
            field: "file_name",
            len: 257
        }
    );

    // Supplementary characters are one character each, too.
    let mut h = base();
    h.file_name = "😀".repeat(256);
    assert!(Part21Writer::new(h).is_ok());
    let mut h = base();
    h.file_name = "😀".repeat(257);
    assert!(matches!(
        Part21Writer::new(h),
        Err(StepError::HeaderStringTooLong { len: 257, .. })
    ));
}

/// Sets one header string field.
type SetField = Box<dyn Fn(&mut Header, String)>;

#[test]
fn every_header_string_is_limited_to_256_characters() {
    let ok = "x".repeat(256);
    let long = "x".repeat(257);
    let cases: Vec<SetField> = vec![
        Box::new(|h, s| h.description = vec![s]),
        Box::new(|h, s| h.implementation_level = s),
        Box::new(|h, s| h.author = vec![s]),
        Box::new(|h, s| h.organization = vec![s]),
        Box::new(|h, s| h.preprocessor_version = s),
        Box::new(|h, s| h.originating_system = s),
        Box::new(|h, s| h.authorization = s),
    ];
    for (i, set) in cases.iter().enumerate() {
        let mut h = base();
        set(&mut h, ok.clone());
        assert!(Part21Writer::new(h).is_ok(), "case {i} at the limit");

        let mut h = base();
        set(&mut h, long.clone());
        assert!(
            matches!(
                Part21Writer::new(h),
                Err(StepError::HeaderStringTooLong { len: 257, .. })
            ),
            "case {i} over the limit"
        );
    }
}

#[test]
fn later_list_entries_are_checked_too() {
    let mut h = base();
    h.description = vec!["short".to_string(), "x".repeat(257)];
    assert!(matches!(
        Part21Writer::new(h),
        Err(StepError::HeaderStringTooLong { len: 257, .. })
    ));
}

#[test]
fn schema_string_length_boundary() {
    let mut h = base();
    h.schemas = vec!["S".repeat(1024)];
    assert!(Part21Writer::new(h).is_ok());

    let mut h = base();
    h.schemas = vec!["S".repeat(1025)];
    assert_eq!(
        Part21Writer::new(h).unwrap_err(),
        StepError::HeaderStringTooLong {
            field: "schemas",
            len: 1025
        }
    );

    let mut h = base();
    h.schemas = vec!["S".repeat(1023)];
    assert!(Part21Writer::new(h).is_ok());
}

#[test]
fn a_schema_string_may_exceed_the_256_character_limit_of_other_strings() {
    let mut h = base();
    h.schemas = vec!["S".repeat(257)];
    assert!(Part21Writer::new(h).is_ok());
}

#[test]
fn schema_length_counts_characters() {
    let mut h = base();
    h.schemas = vec!["é".repeat(1024)];
    assert!(Part21Writer::new(h).is_ok());
    let mut h = base();
    h.schemas = vec!["é".repeat(1025)];
    assert!(matches!(
        Part21Writer::new(h),
        Err(StepError::HeaderStringTooLong { len: 1025, .. })
    ));
}

#[test]
fn valid_timestamps() {
    for s in [
        "2026-01-02T03:04:05",
        "2026-01-02T03:04:05Z",
        "2026-01-02T03:04:05+01:00",
        "2026-01-02T03:04:05-05:00",
        "0000-01-01T00:00:00",
        "9999-12-31T23:59:59",
    ] {
        assert!(with_stamp(s).is_ok(), "{s}");
    }
}

#[test]
fn timestamp_is_written_as_given() {
    let out = with_stamp("2026-01-02T03:04:05-05:00").unwrap().finish();
    assert!(
        out.contains("FILE_NAME('f.stp','2026-01-02T03:04:05-05:00',"),
        "{out}"
    );
}

#[test]
fn invalid_timestamps() {
    for s in [
        "2026-01-02 03:04:05",
        "2026-01-02",
        "",
        "2026-13-02T03:04:05",
        "2026-01-02T03:04",
        "26-01-02T03:04:05",
        "2026-1-2T3:4:5",
        "20x6-01-02T03:04:05",
        "2026-01-02T03:04:05z",
        "2026-01-02T03:04:05ZZ",
        "2026-01-02T03:04:05x",
        "2026-01-02T03:04:05.5",
        "2026-01-02T03:04:05 ",
        " 2026-01-02T03:04:05",
        "2026-01-02T03:04:05+0100",
        "2026-01-02T03:04:05+1:00",
        "2026-01-02T03:04:05+01:0",
        "2026-01-02T03:04:05+",
        "2026-01-02T03:04:05+aa:bb",
        "2026/01/02T03:04:05",
        "２０２６-01-02T03:04:05",
    ] {
        assert_eq!(
            with_stamp(s).unwrap_err(),
            StepError::InvalidTimestamp {
                timestamp: s.to_string()
            },
            "{s:?}"
        );
    }
}

#[test]
fn timestamp_range_boundaries() {
    // (stamp, valid)
    let cases = [
        ("2026-00-15T00:00:00", false),
        ("2026-01-15T00:00:00", true),
        ("2026-12-15T00:00:00", true),
        ("2026-13-15T00:00:00", false),
        ("2026-06-00T00:00:00", false),
        ("2026-06-01T00:00:00", true),
        ("2026-06-31T00:00:00", true),
        ("2026-06-32T00:00:00", false),
        ("2026-06-15T23:00:00", true),
        ("2026-06-15T24:00:00", false),
        ("2026-06-15T00:59:00", true),
        ("2026-06-15T00:60:00", false),
        ("2026-06-15T00:00:59", true),
        ("2026-06-15T00:00:60", true),
        ("2026-06-15T00:00:61", false),
        // Only the stated ranges are checked, not the calendar.
        ("2026-02-31T00:00:00", true),
    ];
    for (s, valid) in cases {
        assert_eq!(with_stamp(s).is_ok(), valid, "{s}");
    }
}

#[test]
fn header_strings_are_escaped() {
    let mut h = base();
    h.description = vec!["it's".to_string()];
    h.author = vec!["é".to_string()];
    h.organization = vec![r"a\b".to_string()];
    h.file_name = "n\u{7F}.stp".to_string();
    let out = Part21Writer::new(h).unwrap().finish();
    assert!(
        out.contains("FILE_DESCRIPTION(('it''s'),'2;1');\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "FILE_NAME('n\\X\\7F.stp','2026-01-02T03:04:05',('\\X2\\00E9\\X0\\'),('a\\\\b'),'','','');\n"
        ),
        "{out}"
    );
}

#[test]
fn schema_strings_are_escaped() {
    let mut h = base();
    h.schemas = vec!["A'B".to_string()];
    let out = Part21Writer::new(h).unwrap().finish();
    assert!(out.contains("FILE_SCHEMA(('A''B'));\n"), "{out}");
}

#[test]
fn ap242_header_names_the_schema() {
    let out = Part21Writer::new(base()).unwrap().finish();
    assert!(
        out.contains(
            "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 7 1 4 }'));\n"
        ),
        "{out}"
    );
}

#[test]
fn header_is_cloneable_and_comparable() {
    let h = base();
    assert_eq!(h.clone(), h);
    let mut other = h.clone();
    other.file_name = "other.stp".to_string();
    assert_ne!(other, h);
}

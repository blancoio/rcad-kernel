use crate::StepError;
use crate::context::AP242_FILE_SCHEMA;
use crate::text::{check_enumeration, check_keyword, encode_real, encode_string};
use crate::value::{InstanceId, Value};
use std::fmt::Write;

/// The most characters a header string may have.
const MAX_HEADER_STRING_CHARS: usize = 256;

/// The most characters a schema name string may have.
const MAX_SCHEMA_CHARS: usize = 1024;

/// The content of the HEADER section.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub description: Vec<String>,
    pub implementation_level: String,
    pub file_name: String,
    /// `YYYY-MM-DDThh:mm:ss`, optionally followed by `Z` or `+hh:mm`/`-hh:mm`.
    pub time_stamp: String,
    pub author: Vec<String>,
    pub organization: Vec<String>,
    pub preprocessor_version: String,
    pub originating_system: String,
    pub authorization: String,
    pub schemas: Vec<String>,
}

impl Header {
    /// A header for an AP242 file. The caller picks only what varies; the
    /// rest takes the values a plain writer has no reason to change.
    pub fn ap242(description: &str, file_name: &str, time_stamp: &str) -> Header {
        Header {
            description: vec![description.to_string()],
            implementation_level: "2;1".to_string(),
            file_name: file_name.to_string(),
            time_stamp: time_stamp.to_string(),
            author: vec![String::new()],
            organization: vec![String::new()],
            preprocessor_version: String::new(),
            originating_system: String::new(),
            authorization: String::new(),
            schemas: vec![AP242_FILE_SCHEMA.to_string()],
        }
    }
}

fn check_len(field: &'static str, s: &str, max: usize) -> Result<(), StepError> {
    let len = s.chars().count();
    if len > max {
        Err(StepError::HeaderStringTooLong { field, len })
    } else {
        Ok(())
    }
}

fn encode_list(field: &'static str, items: &[String], max: usize) -> Result<String, StepError> {
    if items.is_empty() {
        return Err(StepError::EmptyHeaderList { field });
    }
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        check_len(field, item, max)?;
        parts.push(encode_string(item)?);
    }
    Ok(format!("({})", parts.join(",")))
}

fn encode_field(field: &'static str, s: &str) -> Result<String, StepError> {
    check_len(field, s, MAX_HEADER_STRING_CHARS)?;
    encode_string(s)
}

fn two_digits(b: &[u8], lo: u32, hi: u32) -> bool {
    match b {
        [a @ b'0'..=b'9', c @ b'0'..=b'9'] => {
            let n = u32::from(a - b'0') * 10 + u32::from(c - b'0');
            (lo..=hi).contains(&n)
        }
        _ => false,
    }
}

fn valid_timestamp(t: &str) -> bool {
    let b = t.as_bytes();
    if b.len() < 19 || !t.is_ascii() {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    let fixed = digits(0..4)
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':';
    let fields = fixed
        && two_digits(&b[5..7], 1, 12)
        && two_digits(&b[8..10], 1, 31)
        && two_digits(&b[11..13], 0, 23)
        && two_digits(&b[14..16], 0, 59)
        && two_digits(&b[17..19], 0, 60);
    if !fields {
        return false;
    }
    match &b[19..] {
        [] | [b'Z'] => true,
        [b'+' | b'-', h1, h2, b':', m1, m2] => {
            two_digits(&[*h1, *h2], 0, 23) && two_digits(&[*m1, *m2], 0, 59)
        }
        _ => false,
    }
}

/// Renders the header, checking every field on the way.
fn render_header(h: &Header) -> Result<String, StepError> {
    if !valid_timestamp(&h.time_stamp) {
        return Err(StepError::InvalidTimestamp {
            timestamp: h.time_stamp.clone(),
        });
    }
    let description = encode_list("description", &h.description, MAX_HEADER_STRING_CHARS)?;
    let level = encode_field("implementation_level", &h.implementation_level)?;
    let name = encode_field("file_name", &h.file_name)?;
    let stamp = encode_field("time_stamp", &h.time_stamp)?;
    let author = encode_list("author", &h.author, MAX_HEADER_STRING_CHARS)?;
    let org = encode_list("organization", &h.organization, MAX_HEADER_STRING_CHARS)?;
    let pre = encode_field("preprocessor_version", &h.preprocessor_version)?;
    let orig = encode_field("originating_system", &h.originating_system)?;
    let auth = encode_field("authorization", &h.authorization)?;
    let schemas = encode_list("schemas", &h.schemas, MAX_SCHEMA_CHARS)?;
    Ok(format!(
        "FILE_DESCRIPTION({description},{level});\n\
         FILE_NAME({name},{stamp},{author},{org},{pre},{orig},{auth});\n\
         FILE_SCHEMA({schemas});\n"
    ))
}

/// Builds a Part 21 file in memory, one instance at a time.
///
/// Everything is validated as it goes in, so [`Part21Writer::finish`] cannot
/// fail. References may only point backward, which keeps every file free of
/// forward references even though Part 21 would allow them.
#[derive(Debug)]
pub struct Part21Writer {
    header: String,
    data: String,
    next: u32,
}

impl Part21Writer {
    /// Starts a file. The header is validated here.
    pub fn new(header: Header) -> Result<Part21Writer, StepError> {
        Ok(Part21Writer {
            header: render_header(&header)?,
            data: String::new(),
            next: 1,
        })
    }

    /// The id the next instance will get.
    pub fn next_id(&self) -> InstanceId {
        InstanceId::new(self.next)
    }

    /// Adds `#n=KEYWORD(params);`. On error nothing is added and no id is used.
    pub fn add(&mut self, keyword: &str, params: &[Value]) -> Result<InstanceId, StepError> {
        let mut line = String::new();
        self.write_entity(&mut line, keyword, params)?;
        self.commit(line)
    }

    /// Adds a complex instance, `#n=(A() B(1));`, with parts in the order
    /// given. On error nothing is added and no id is used.
    pub fn add_complex(&mut self, parts: &[(&str, &[Value])]) -> Result<InstanceId, StepError> {
        if parts.is_empty() {
            return Err(StepError::EmptyComplexInstance);
        }
        let mut line = String::from("(");
        for (i, (keyword, params)) in parts.iter().enumerate() {
            if i > 0 {
                line.push(' ');
            }
            self.write_entity(&mut line, keyword, params)?;
        }
        line.push(')');
        self.commit(line)
    }

    /// The whole file as text.
    pub fn finish(self) -> String {
        format!(
            "ISO-10303-21;\nHEADER;\n{}ENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
            self.header, self.data
        )
    }

    fn commit(&mut self, body: String) -> Result<InstanceId, StepError> {
        let id = self.next;
        let next = id.checked_add(1).ok_or(StepError::TooManyInstances)?;
        // Writing to a String cannot fail.
        let _ = writeln!(self.data, "#{id}={body};");
        self.next = next;
        Ok(InstanceId::new(id))
    }

    fn write_entity(
        &self,
        out: &mut String,
        keyword: &str,
        params: &[Value],
    ) -> Result<(), StepError> {
        check_keyword(keyword)?;
        out.push_str(keyword);
        out.push('(');
        for (i, p) in params.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            self.write_value(out, p)?;
        }
        out.push(')');
        Ok(())
    }

    fn write_value(&self, out: &mut String, v: &Value) -> Result<(), StepError> {
        match v {
            Value::Integer(n) => {
                let _ = write!(out, "{n}");
            }
            Value::Real(x) => out.push_str(&encode_real(*x)?),
            Value::String(s) => out.push_str(&encode_string(s)?),
            Value::Enumeration(name) => {
                check_enumeration(name)?;
                let _ = write!(out, ".{name}.");
            }
            Value::Reference(id) => {
                let n = id.get();
                if n == 0 || n >= self.next {
                    return Err(StepError::DanglingReference { id: n });
                }
                let _ = write!(out, "#{n}");
            }
            Value::List(items) => {
                out.push('(');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    self.write_value(out, item)?;
                }
                out.push(')');
            }
            Value::Unset => out.push('$'),
            Value::Derived => out.push('*'),
            Value::Typed { keyword, value } => {
                check_keyword(keyword)?;
                out.push_str(keyword);
                out.push('(');
                self.write_value(out, value)?;
                out.push(')');
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn writer() -> Part21Writer {
        Part21Writer::new(Header::ap242("d", "f.stp", "2026-01-02T03:04:05Z")).unwrap()
    }

    #[test]
    fn failed_add_leaves_nothing() {
        let mut w = writer();
        let before = w.data.clone();
        assert!(
            w.add("X", &[Value::Real(1.0), Value::Real(f64::NAN)])
                .is_err()
        );
        assert_eq!(w.data, before);
        assert_eq!(w.next_id().get(), 1);
    }

    #[test]
    fn timestamps() {
        assert!(valid_timestamp("2026-01-02T03:04:05"));
        assert!(valid_timestamp("2026-01-02T03:04:60-05:00"));
        assert!(!valid_timestamp("2026-13-02T03:04:05"));
        assert!(!valid_timestamp("2026-01-02 03:04:05"));
        assert!(!valid_timestamp("2026-01-02"));
    }
}

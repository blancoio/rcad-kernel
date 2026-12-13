//! The recursive-descent parser behind [`read`](super::read).

use super::error::{Fail, ReadErrorKind};
use super::string::read_string;
use super::{Part21File, RawEntity, RawInstance};
use crate::value::{InstanceId, Value};
use std::collections::HashMap;

/// The deepest nesting any limit is allowed to ask for. Each level costs a
/// few stack frames, so this keeps the parser well inside a small thread
/// stack whatever the caller passes.
pub(super) const HARD_NESTING_CAP: usize = 128;

type Res<T> = Result<T, Fail>;

/// Tracks the line of offsets that only move forward, so the line and column
/// of every instance cost one pass over the file between them.
struct LineTracker {
    offset: usize,
    line: usize,
    line_start: usize,
}

impl LineTracker {
    fn at(&mut self, src: &[u8], to: usize) -> (usize, usize) {
        for (k, &b) in src[self.offset..to].iter().enumerate() {
            if b == b'\n' {
                self.line += 1;
                self.line_start = self.offset + k + 1;
            }
        }
        self.offset = to;
        (self.line, to - self.line_start + 1)
    }
}

pub(super) struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
    max_depth: usize,
    in_header: bool,
    /// Every reference with where it was, to check once the file is read.
    refs: Vec<(u32, usize)>,
    lines: LineTracker,
}

fn is_name_byte(b: u8) -> bool {
    matches!(b, b'A'..=b'Z' | b'0'..=b'9' | b'_')
}

impl<'a> Parser<'a> {
    pub fn new(src: &'a [u8], max_depth: usize) -> Parser<'a> {
        Parser {
            src,
            pos: 0,
            max_depth: max_depth.min(HARD_NESTING_CAP),
            in_header: true,
            refs: Vec::new(),
            lines: LineTracker {
                offset: 0,
                line: 1,
                line_start: 0,
            },
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn unexpected(&self, expected: &'static str) -> Fail {
        let kind = match self.peek() {
            None => ReadErrorKind::UnexpectedEof { expected },
            Some(b) => ReadErrorKind::Unexpected {
                expected,
                found: char::from(b),
            },
        };
        Fail::at(self.pos, kind)
    }

    /// Skips blanks and `/* */` comments, which may sit between any tokens.
    fn skip_ws(&mut self) -> Res<()> {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b'\r') => self.pos += 1,
                Some(b'/') if self.src.get(self.pos + 1) == Some(&b'*') => {
                    let body = self.pos + 2;
                    match self.src[body..].windows(2).position(|w| w == b"*/") {
                        Some(i) => self.pos = body + i + 2,
                        None => {
                            return Err(Fail::at(self.pos, ReadErrorKind::UnterminatedComment));
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn expect(&mut self, b: u8, expected: &'static str) -> Res<()> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.unexpected(expected))
        }
    }

    fn literal(&mut self, lit: &'static str) -> Res<()> {
        if self.src[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(self.unexpected(lit))
        }
    }

    /// The run of keyword characters at the cursor, without consuming it.
    fn word(&self) -> &'a [u8] {
        let rest = &self.src[self.pos..];
        let n = rest.iter().take_while(|&&b| is_name_byte(b)).count();
        &rest[..n]
    }

    fn keyword(&mut self) -> Res<String> {
        let mut out = String::new();
        if self.peek() == Some(b'!') {
            out.push('!');
            self.pos += 1;
        }
        match self.peek() {
            Some(b'A'..=b'Z' | b'_') => {}
            _ => return Err(self.unexpected("keyword")),
        }
        for &b in self.word() {
            out.push(char::from(b));
        }
        self.pos += out.len() - usize::from(out.starts_with('!'));
        Ok(out)
    }

    pub fn file(mut self) -> Res<Part21File> {
        self.skip_ws()?;
        self.literal("ISO-10303-21")?;
        self.skip_ws()?;
        self.expect(b';', "';'")?;
        self.skip_ws()?;
        self.literal("HEADER")?;
        self.skip_ws()?;
        self.expect(b';', "';'")?;
        let mut header = Vec::new();
        loop {
            self.skip_ws()?;
            let kw = self.keyword()?;
            self.skip_ws()?;
            if kw == "ENDSEC" {
                self.expect(b';', "';'")?;
                break;
            }
            header.push(self.entity_rest(kw)?);
            self.skip_ws()?;
            self.expect(b';', "';'")?;
        }
        self.in_header = false;
        self.skip_ws()?;
        self.data_start()?;
        let mut instances: Vec<RawInstance> = Vec::new();
        let mut index: HashMap<u32, usize> = HashMap::new();
        loop {
            self.skip_ws()?;
            if self.peek() == Some(b'#') {
                let inst = self.instance(&index, &instances)?;
                index.insert(inst.id.get(), instances.len());
                instances.push(inst);
            } else if self.word() == b"ENDSEC" {
                self.pos += "ENDSEC".len();
                self.skip_ws()?;
                self.expect(b';', "';'")?;
                break;
            } else {
                return Err(self.unexpected("an instance or ENDSEC"));
            }
        }
        self.skip_ws()?;
        self.end_marker()?;
        self.skip_ws()?;
        if self.pos < self.src.len() {
            return Err(Fail::at(self.pos, ReadErrorKind::TrailingContent));
        }
        if let Some(&(id, offset)) = self.refs.iter().find(|(id, _)| !index.contains_key(id)) {
            return Err(Fail::at(offset, ReadErrorKind::DanglingReference { id }));
        }
        Ok(Part21File {
            header,
            instances,
            index,
        })
    }

    fn unsupported(&self, name: &[u8]) -> Fail {
        Fail::at(
            self.pos,
            ReadErrorKind::UnsupportedSection {
                name: name.iter().map(|&b| char::from(b)).collect(),
            },
        )
    }

    fn is_other_section(word: &[u8]) -> bool {
        matches!(word, b"DATA" | b"ANCHOR" | b"REFERENCE" | b"SIGNATURE")
    }

    /// `DATA;` with no parameters, the only form read.
    fn data_start(&mut self) -> Res<()> {
        let w = self.word();
        if w == b"DATA" {
            let at = self.pos;
            self.pos += w.len();
            self.skip_ws()?;
            if self.peek() == Some(b'(') {
                self.pos = at;
                return Err(self.unsupported(w));
            }
            self.expect(b';', "';'")
        } else if Self::is_other_section(w) {
            Err(self.unsupported(w))
        } else {
            Err(self.unexpected("DATA"))
        }
    }

    fn end_marker(&mut self) -> Res<()> {
        let w = self.word();
        if Self::is_other_section(w) {
            return Err(self.unsupported(w));
        }
        self.literal("END-ISO-10303-21")?;
        self.skip_ws()?;
        self.expect(b';', "';'")
    }

    fn instance(
        &mut self,
        index: &HashMap<u32, usize>,
        instances: &[RawInstance],
    ) -> Res<RawInstance> {
        let start = self.pos;
        let id = self.number(start)?;
        if let Some(&first) = index.get(&id) {
            return Err(Fail::at(
                start,
                ReadErrorKind::DuplicateInstance {
                    id,
                    first_line: instances[first].line,
                },
            ));
        }
        let (line, column) = self.lines.at(self.src, start);
        self.skip_ws()?;
        self.expect(b'=', "'='")?;
        self.skip_ws()?;
        let mut parts = Vec::new();
        let complex = self.peek() == Some(b'(');
        if complex {
            self.pos += 1;
            loop {
                self.skip_ws()?;
                if self.peek() == Some(b')') && !parts.is_empty() {
                    self.pos += 1;
                    break;
                }
                parts.push(self.entity()?);
            }
        } else {
            parts.push(self.entity()?);
        }
        self.skip_ws()?;
        self.expect(b';', "';'")?;
        Ok(RawInstance {
            id: InstanceId::new(id),
            parts,
            complex,
            line,
            column,
        })
    }

    /// `#` and its digits, with the `#` at `start`.
    fn number(&mut self, start: usize) -> Res<u32> {
        self.pos += 1;
        let mut n: u32 = 0;
        let digits = self.pos;
        while let Some(d @ b'0'..=b'9') = self.peek() {
            let next = n
                .checked_mul(10)
                .and_then(|m| m.checked_add(u32::from(d - b'0')));
            n = next.ok_or_else(|| Fail::at(start, ReadErrorKind::InstanceNumberOverflow))?;
            self.pos += 1;
        }
        if self.pos == digits {
            return Err(self.unexpected("an instance number"));
        }
        Ok(n)
    }

    fn entity(&mut self) -> Res<RawEntity> {
        let keyword = self.keyword()?;
        self.skip_ws()?;
        self.entity_rest(keyword)
    }

    /// The parenthesised parameters after a keyword.
    fn entity_rest(&mut self, keyword: String) -> Res<RawEntity> {
        self.expect(b'(', "'('")?;
        let params = self.params(0)?;
        Ok(RawEntity { keyword, params })
    }

    /// Values up to and including the `)`; the `(` is already read. `depth`
    /// is how many lists and typed values enclose this one.
    fn params(&mut self, depth: usize) -> Res<Vec<Value>> {
        let mut items = Vec::new();
        self.skip_ws()?;
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.value(depth)?);
            self.skip_ws()?;
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws()?;
                }
                Some(b')') => {
                    self.pos += 1;
                    return Ok(items);
                }
                _ => return Err(self.unexpected("',' or ')'")),
            }
        }
    }

    fn too_deep(&self, at: usize) -> Fail {
        Fail::at(
            at,
            ReadErrorKind::NestingTooDeep {
                limit: self.max_depth,
            },
        )
    }

    fn value(&mut self, depth: usize) -> Res<Value> {
        match self.peek() {
            Some(b'$') => {
                self.pos += 1;
                Ok(Value::Unset)
            }
            Some(b'*') => {
                self.pos += 1;
                Ok(Value::Derived)
            }
            Some(b'\'') => {
                let (s, end) = read_string(self.src, self.pos)?;
                self.pos = end;
                Ok(Value::String(s))
            }
            Some(b'.') => self.enumeration(),
            Some(b'#') => {
                let at = self.pos;
                if self.in_header {
                    return Err(Fail::at(at, ReadErrorKind::ReferenceInHeader));
                }
                let id = self.number(at)?;
                self.refs.push((id, at));
                Ok(Value::Reference(InstanceId::new(id)))
            }
            Some(b'(') => {
                if depth + 1 > self.max_depth {
                    return Err(self.too_deep(self.pos));
                }
                self.pos += 1;
                Ok(Value::List(self.params(depth + 1)?))
            }
            Some(b'0'..=b'9' | b'+' | b'-') => self.number_value(),
            Some(b'A'..=b'Z' | b'_' | b'!') => {
                let at = self.pos;
                if depth + 1 > self.max_depth {
                    return Err(self.too_deep(at));
                }
                let keyword = self.keyword()?;
                self.skip_ws()?;
                self.expect(b'(', "'('")?;
                self.skip_ws()?;
                let inner = self.value(depth + 1)?;
                self.skip_ws()?;
                self.expect(b')', "')'")?;
                Ok(Value::Typed {
                    keyword,
                    value: Box::new(inner),
                })
            }
            _ => Err(self.unexpected("a value")),
        }
    }

    fn enumeration(&mut self) -> Res<Value> {
        self.pos += 1;
        match self.peek() {
            Some(b'A'..=b'Z' | b'_') => {}
            _ => return Err(self.unexpected("an enumeration name")),
        }
        let name: String = self.word().iter().map(|&b| char::from(b)).collect();
        self.pos += name.len();
        self.expect(b'.', "'.'")?;
        Ok(Value::Enumeration(name))
    }

    fn skip_digits(&mut self) -> usize {
        let from = self.pos;
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
            self.pos += 1;
        }
        self.pos - from
    }

    /// An integer or a real. Part 21 reals need a digit before the `.`, a
    /// `.`, and an upper-case `E` for the exponent; `1E5` and `.5` are not
    /// reals.
    fn number_value(&mut self) -> Res<Value> {
        let start = self.pos;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.pos += 1;
        }
        if self.skip_digits() == 0 {
            return Err(self.unexpected("a digit"));
        }
        let invalid = || Fail::at(start, ReadErrorKind::InvalidReal);
        let is_real = match self.peek() {
            Some(b'.') => {
                self.pos += 1;
                self.skip_digits();
                if self.peek() == Some(b'E') {
                    self.pos += 1;
                    if matches!(self.peek(), Some(b'+' | b'-')) {
                        self.pos += 1;
                    }
                    if self.skip_digits() == 0 {
                        return Err(invalid());
                    }
                }
                true
            }
            Some(b'E') => return Err(invalid()),
            _ => false,
        };
        // The token is ASCII digits and punctuation, so it is valid UTF-8.
        let text = std::str::from_utf8(&self.src[start..self.pos]).map_err(|_| invalid())?;
        if is_real {
            let x: f64 = text.parse().map_err(|_| invalid())?;
            if x.is_finite() {
                Ok(Value::Real(x))
            } else {
                Err(Fail::at(start, ReadErrorKind::RealOutOfRange))
            }
        } else {
            text.parse::<i64>()
                .map(Value::Integer)
                .map_err(|_| Fail::at(start, ReadErrorKind::IntegerOverflow))
        }
    }
}

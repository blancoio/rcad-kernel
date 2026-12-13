//! Decoding of Part 21 strings: the inverse of `encode_string`.

use super::error::{Fail, ReadErrorKind};

fn hex(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some(u32::from(b - b'0')),
        b'A'..=b'F' => Some(u32::from(b - b'A') + 10),
        b'a'..=b'f' => Some(u32::from(b - b'a') + 10),
        _ => None,
    }
}

fn bad(offset: usize, reason: &'static str) -> Fail {
    Fail::at(offset, ReadErrorKind::BadEscape { reason })
}

/// Reads `n` hex digits at `at`. `Ok(None)` means the input ended first.
fn hex_group(src: &[u8], at: usize, n: usize) -> Result<Option<u32>, Fail> {
    let mut v = 0u32;
    for k in 0..n {
        match src.get(at + k) {
            None => return Ok(None),
            Some(&b) => match hex(b) {
                Some(d) => v = (v << 4) | d,
                None => return Err(bad(at, "expected hexadecimal digits")),
            },
        }
    }
    Ok(Some(v))
}

/// Reads the string whose opening quote is at `start`. Returns it with the
/// offset just past the closing quote.
pub(super) fn read_string(src: &[u8], start: usize) -> Result<(String, usize), Fail> {
    let unterminated = || Fail::at(start, ReadErrorKind::UnterminatedString);
    let mut out = String::new();
    let mut i = start + 1;
    loop {
        let Some(&b) = src.get(i) else {
            return Err(unterminated());
        };
        match b {
            b'\'' => {
                if src.get(i + 1) == Some(&b'\'') {
                    out.push('\'');
                    i += 2;
                } else {
                    return Ok((out, i + 1));
                }
            }
            b'\n' | b'\r' => return Err(unterminated()),
            b'\\' => i = escape(src, i, start, &mut out)?,
            0..=0x1f | 0x7f => {
                return Err(Fail::at(
                    i,
                    ReadErrorKind::ControlCharacterInString { byte: b },
                ));
            }
            0x20..=0x7e => {
                out.push(char::from(b));
                i += 1;
            }
            _ => {
                let len = match b {
                    0xC2..=0xDF => 2,
                    0xE0..=0xEF => 3,
                    0xF0..=0xF4 => 4,
                    _ => return Err(Fail::at(i, ReadErrorKind::InvalidUtf8)),
                };
                let chunk = src
                    .get(i..i + len)
                    .and_then(|c| std::str::from_utf8(c).ok())
                    .ok_or_else(|| Fail::at(i, ReadErrorKind::InvalidUtf8))?;
                out.push_str(chunk);
                i += len;
            }
        }
    }
}

/// Reads the directive whose backslash is at `i`, appends what it stands
/// for, and returns the offset after it.
fn escape(src: &[u8], i: usize, start: usize, out: &mut String) -> Result<usize, Fail> {
    let at = |k: usize| src.get(i + k).copied();
    match at(1) {
        Some(b'\\') => {
            out.push('\\');
            Ok(i + 2)
        }
        // \S\c: the character c shifted into the upper half of ISO 8859-1.
        Some(b'S') if at(2) == Some(b'\\') => match at(3) {
            Some(c @ 0x20..=0x7e) => {
                out.push(char::from(c + 128));
                Ok(i + 4)
            }
            _ => Err(bad(i, "\\S\\ needs a printable ASCII character after it")),
        },
        // \PA\ selects ISO 8859-1, which is already the default. The other
        // pages are named rather than guessed.
        Some(b'P') if at(3) == Some(b'\\') => match at(2) {
            Some(b'A') => Ok(i + 4),
            Some(p @ b'B'..=b'I') => Err(Fail::at(
                i,
                ReadErrorKind::UnsupportedDirective {
                    directive: format!("\\P{}\\", char::from(p)),
                },
            )),
            _ => Err(bad(i, "\\P needs a page letter A to I")),
        },
        Some(b'X') => match (at(2), at(3)) {
            (Some(b'\\'), _) => match hex_group(src, i + 3, 2)
                .map_err(|_| bad(i, "\\X\\ needs two hexadecimal digits"))?
            {
                Some(v) => {
                    out.push(char::from_u32(v).unwrap_or('\u{fffd}'));
                    Ok(i + 5)
                }
                None => Err(Fail::at(start, ReadErrorKind::UnterminatedString)),
            },
            (Some(b'2'), Some(b'\\')) => wide(src, i + 4, start, 4, out),
            (Some(b'4'), Some(b'\\')) => wide(src, i + 4, start, 8, out),
            _ => Err(bad(i, "unknown \\X directive")),
        },
        _ => Err(bad(i, "unknown directive")),
    }
}

/// Reads groups of `digits` hex digits from `at` up to `\X0\`.
fn wide(
    src: &[u8],
    mut at: usize,
    start: usize,
    digits: usize,
    out: &mut String,
) -> Result<usize, Fail> {
    // The high half of a UTF-16 pair that is waiting for its low half.
    let mut high: Option<(u32, usize)> = None;
    loop {
        if src[at.min(src.len())..].starts_with(b"\\X0\\") {
            return match high {
                Some((_, g)) => Err(bad(g, "high surrogate without a low one")),
                None => Ok(at + 4),
            };
        }
        let v = match hex_group(src, at, digits)? {
            Some(v) => v,
            None => return Err(Fail::at(start, ReadErrorKind::UnterminatedString)),
        };
        if let Some((h, g)) = high.take() {
            if digits == 4 && (0xDC00..=0xDFFF).contains(&v) {
                let cp = 0x10000 + ((h - 0xD800) << 10) + (v - 0xDC00);
                out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                at += digits;
                continue;
            }
            return Err(bad(g, "high surrogate without a low one"));
        }
        if digits == 4 && (0xD800..=0xDBFF).contains(&v) {
            high = Some((v, at));
        } else {
            match char::from_u32(v) {
                Some(c) => out.push(c),
                None => return Err(bad(at, "not a Unicode scalar value")),
            }
        }
        at += digits;
    }
}

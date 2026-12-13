//! Text rules of Part 21: strings, reals, keywords and enumeration names.

use crate::StepError;
use std::fmt::Write;

/// The longest encoded string, quotes included, that Part 21 allows.
const MAX_ENCODED_STRING_LEN: usize = 32769;

/// Below this magnitude a real is written in exponent form, so small values
/// do not drown in leading zeros. Zero is the one exception.
const PLAIN_REAL_MIN: f64 = 1e-4;

/// From this magnitude up a real is written in exponent form, so large values
/// do not drown in trailing zeros.
const PLAIN_REAL_MAX: f64 = 1e16;

/// How a run of escaped characters is being written.
#[derive(Clone, Copy, PartialEq)]
enum Run {
    None,
    Wide2,
    Wide4,
}

fn close_run(out: &mut String, run: &mut Run) {
    if *run != Run::None {
        out.push_str("\\X0\\");
        *run = Run::None;
    }
}

/// Encodes `s` as a Part 21 string, quotes included.
///
/// The result is ASCII only, so the file needs no character set agreement:
/// anything outside printable ASCII is written with `\X\`, `\X2\` or `\X4\`
/// escapes. The `\S\` form is never used because it depends on a code page.
pub fn encode_string(s: &str) -> Result<String, StepError> {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    let mut run = Run::None;
    for c in s.chars() {
        let cp = u32::from(c);
        let wanted = match cp {
            0x80..=0xFFFF => Run::Wide2,
            0x10000.. => Run::Wide4,
            _ => Run::None,
        };
        if wanted != run {
            close_run(&mut out, &mut run);
            match wanted {
                Run::Wide2 => out.push_str("\\X2\\"),
                Run::Wide4 => out.push_str("\\X4\\"),
                Run::None => {}
            }
            run = wanted;
        }
        // Writing to a String cannot fail, so the results are dropped.
        match wanted {
            Run::Wide2 => {
                let _ = write!(out, "{cp:04X}");
            }
            Run::Wide4 => {
                let _ = write!(out, "{cp:08X}");
            }
            Run::None => match c {
                '\'' => out.push_str("''"),
                '\\' => out.push_str("\\\\"),
                ' '..='~' => out.push(c),
                _ => {
                    let _ = write!(out, "\\X\\{cp:02X}");
                }
            },
        }
    }
    close_run(&mut out, &mut run);
    out.push('\'');
    if out.len() > MAX_ENCODED_STRING_LEN {
        return Err(StepError::StringTooLong {
            encoded_len: out.len(),
        });
    }
    Ok(out)
}

/// Encodes `x` as a Part 21 real.
///
/// The text always has a `.`, as the grammar needs, and reads back to the
/// same bits: Rust prints the shortest digits that round-trip.
pub fn encode_real(x: f64) -> Result<String, StepError> {
    if !x.is_finite() {
        return Err(StepError::NonFiniteReal { value: x });
    }
    let mag = x.abs();
    if x == 0.0 || (PLAIN_REAL_MIN..PLAIN_REAL_MAX).contains(&mag) {
        let mut s = format!("{x}");
        if !s.contains('.') {
            s.push_str(".0");
        }
        Ok(s)
    } else {
        let s = format!("{x:e}");
        let (mantissa, exponent) = s.split_once('e').unwrap_or((s.as_str(), "0"));
        let dot = if mantissa.contains('.') { "" } else { "." };
        Ok(format!("{mantissa}{dot}E{exponent}"))
    }
}

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('A'..='Z' | '_'))
        && chars.all(|c| matches!(c, 'A'..='Z' | '0'..='9' | '_'))
}

/// Checks a keyword. A user-defined keyword starts with `!`.
pub(crate) fn check_keyword(keyword: &str) -> Result<(), StepError> {
    if is_name(keyword.strip_prefix('!').unwrap_or(keyword)) {
        Ok(())
    } else {
        Err(StepError::InvalidKeyword {
            keyword: keyword.to_string(),
        })
    }
}

/// Checks an enumeration name, given without its dots.
pub(crate) fn check_enumeration(name: &str) -> Result<(), StepError> {
    if is_name(name) {
        Ok(())
    } else {
        Err(StepError::InvalidEnumeration {
            name: name.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings() {
        assert_eq!(encode_string("a'b\\c").unwrap(), "'a''b\\\\c'");
        assert_eq!(encode_string("\n\u{7f}").unwrap(), "'\\X\\0A\\X\\7F'");
        assert_eq!(encode_string("aöß").unwrap(), "'a\\X2\\00F600DF\\X0\\'");
        assert_eq!(
            encode_string("π😀").unwrap(),
            "'\\X2\\03C0\\X0\\\\X4\\0001F600\\X0\\'"
        );
    }

    #[test]
    fn string_length_limit() {
        assert!(encode_string(&"a".repeat(32767)).is_ok());
        assert_eq!(
            encode_string(&"a".repeat(32768)),
            Err(StepError::StringTooLong { encoded_len: 32770 })
        );
    }

    #[test]
    fn reals() {
        assert_eq!(encode_real(-0.0).unwrap(), "-0.0");
        assert_eq!(encode_real(1e15).unwrap(), "1000000000000000.0");
        assert_eq!(encode_real(1e16).unwrap(), "1.E16");
        assert_eq!(encode_real(1e-4).unwrap(), "0.0001");
        assert_eq!(encode_real(1e-300).unwrap(), "1.E-300");
        assert_eq!(encode_real(5e-324).unwrap(), "5.E-324");
        assert_eq!(encode_real(f64::MAX).unwrap(), "1.7976931348623157E308");
        assert_eq!(encode_real(-2.5e-7).unwrap(), "-2.5E-7");
        assert!(encode_real(f64::NAN).is_err());
    }

    #[test]
    fn names() {
        assert!(check_keyword("!X").is_ok());
        assert!(check_keyword("").is_err());
        assert!(check_keyword("!").is_err());
        assert!(check_enumeration(".T.").is_err());
        assert!(check_enumeration("NOT_KNOWN").is_ok());
    }
}

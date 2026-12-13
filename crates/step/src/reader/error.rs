use std::fmt;

/// What went wrong while reading a Part 21 file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The input is longer than [`ReadLimits::max_input_bytes`](crate::ReadLimits).
    InputTooLarge { len: usize, limit: usize },
    /// The input ended where `expected` should have been.
    UnexpectedEof { expected: &'static str },
    /// The byte `found` was where `expected` should have been.
    Unexpected { expected: &'static str, found: char },
    /// A `/*` with no `*/`. The position is the `/*`.
    UnterminatedComment,
    /// A string with no closing quote before the end of its line or of the
    /// input. The position is the opening quote.
    UnterminatedString,
    /// A string holds bytes that are not UTF-8.
    InvalidUtf8,
    /// A string holds a control character other than a line end.
    ControlCharacterInString { byte: u8 },
    /// A backslash directive in a string that is not one Part 21 defines, or
    /// is one with the wrong digits.
    BadEscape { reason: &'static str },
    /// A directive Part 21 defines but this reader does not, such as the
    /// code pages `\PB\` to `\PI\`.
    UnsupportedDirective { directive: String },
    /// An integer outside `i64`.
    IntegerOverflow,
    /// A real that breaks the grammar: an exponent with no `.`, or no digits
    /// after the `E`.
    InvalidReal,
    /// A real too large for `f64`. A real too small is read as zero.
    RealOutOfRange,
    /// An instance number above `u32::MAX`.
    InstanceNumberOverflow,
    /// A second `#n=` for an instance number already defined.
    DuplicateInstance { id: u32, first_line: usize },
    /// A reference to an instance the file never defines.
    DanglingReference { id: u32 },
    /// A `#n` in the header, where there are no instances to point at.
    ReferenceInHeader,
    /// Lists and typed values nested deeper than the limit.
    NestingTooDeep { limit: usize },
    /// A section Part 21 has but this reader does not read: `DATA` with
    /// parameters, a second `DATA`, `ANCHOR`, `REFERENCE`, `SIGNATURE`.
    UnsupportedSection { name: String },
    /// Something other than blanks and comments after `END-ISO-10303-21;`.
    TrailingContent,
}

/// A failure to read a Part 21 file, with where it happened.
///
/// `line` and `column` count from 1. A line ends at `\n`, so `\r\n` and `\n`
/// files give the same numbers, and the column counts bytes, so a column
/// after a multi-byte character is larger than the character count. `offset`
/// is the zero-based byte offset of the same place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    pub kind: ReadErrorKind,
    pub line: usize,
    pub column: usize,
    pub offset: usize,
}

impl fmt::Display for ReadErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge { len, limit } => {
                write!(f, "input of {len} bytes is over the limit of {limit}")
            }
            Self::UnexpectedEof { expected } => {
                write!(f, "unexpected end of input, expected {expected}")
            }
            Self::Unexpected { expected, found } => {
                write!(f, "expected {expected}, found {found:?}")
            }
            Self::UnterminatedComment => write!(f, "comment is never closed"),
            Self::UnterminatedString => write!(f, "string is never closed"),
            Self::InvalidUtf8 => write!(f, "string holds bytes that are not UTF-8"),
            Self::ControlCharacterInString { byte } => {
                write!(f, "control character {byte:#04x} in a string")
            }
            Self::BadEscape { reason } => write!(f, "bad escape in a string: {reason}"),
            Self::UnsupportedDirective { directive } => {
                write!(f, "string directive {directive} is not supported")
            }
            Self::IntegerOverflow => write!(f, "integer does not fit in 64 bits"),
            Self::InvalidReal => write!(f, "malformed real number"),
            Self::RealOutOfRange => write!(f, "real number is too large"),
            Self::InstanceNumberOverflow => write!(f, "instance number is too large"),
            Self::DuplicateInstance { id, first_line } => {
                write!(f, "instance #{id} is already defined on line {first_line}")
            }
            Self::DanglingReference { id } => write!(f, "reference to undefined instance #{id}"),
            Self::ReferenceInHeader => write!(f, "a reference in the header"),
            Self::NestingTooDeep { limit } => {
                write!(f, "values are nested deeper than the limit of {limit}")
            }
            Self::UnsupportedSection { name } => {
                write!(f, "section {name} is not supported")
            }
            Self::TrailingContent => write!(f, "content after END-ISO-10303-21;"),
        }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.kind
        )
    }
}

impl std::error::Error for ReadError {}

/// A failure before its line and column are known.
#[derive(Debug)]
pub(super) struct Fail {
    pub kind: ReadErrorKind,
    pub offset: usize,
}

impl Fail {
    pub fn at(offset: usize, kind: ReadErrorKind) -> Fail {
        Fail { kind, offset }
    }

    /// Turns the byte offset into a line and column by counting from the
    /// start of `src`. Done once, on the failure path.
    pub fn locate(self, src: &[u8]) -> ReadError {
        let offset = self.offset.min(src.len());
        let before = &src[..offset];
        let line = 1 + before.iter().filter(|&&b| b == b'\n').count();
        let line_start = before
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |i| i + 1);
        ReadError {
            kind: self.kind,
            line,
            column: offset - line_start + 1,
            offset,
        }
    }
}

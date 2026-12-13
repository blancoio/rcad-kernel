use std::fmt;

/// Error returned by fallible operations in the `step` crate.
#[derive(Debug, Clone, PartialEq)]
pub enum StepError {
    /// A real was NaN or infinite, which Part 21 cannot express.
    NonFiniteReal { value: f64 },
    /// An entity or typed-value keyword broke the keyword grammar.
    InvalidKeyword { keyword: String },
    /// An enumeration name broke the enumeration grammar.
    InvalidEnumeration { name: String },
    /// An encoded string, quotes included, was over 32769 octets.
    StringTooLong { encoded_len: usize },
    /// A reference named an instance that has not been assigned yet.
    DanglingReference { id: u32 },
    /// A complex instance had no parts.
    EmptyComplexInstance,
    /// A header list that must have an entry was empty.
    EmptyHeaderList { field: &'static str },
    /// A header string had too many characters.
    HeaderStringTooLong { field: &'static str, len: usize },
    /// A time stamp was not an ISO 8601 date and time.
    InvalidTimestamp { timestamp: String },
    /// A length uncertainty was not finite and above zero.
    InvalidUncertainty { value: f64 },
    /// No tolerances were given to pick an uncertainty from.
    NoTolerances,
    /// The file ran out of instance ids.
    TooManyInstances,
}

impl fmt::Display for StepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteReal { value } => write!(f, "real {value} is not finite"),
            Self::InvalidKeyword { keyword } => write!(f, "invalid keyword {keyword:?}"),
            Self::InvalidEnumeration { name } => write!(f, "invalid enumeration name {name:?}"),
            Self::StringTooLong { encoded_len } => {
                write!(f, "encoded string of {encoded_len} octets is too long")
            }
            Self::DanglingReference { id } => write!(f, "reference to unassigned instance #{id}"),
            Self::EmptyComplexInstance => write!(f, "a complex instance needs at least one part"),
            Self::EmptyHeaderList { field } => write!(f, "header list {field} must not be empty"),
            Self::HeaderStringTooLong { field, len } => {
                write!(f, "header field {field} has {len} characters, too many")
            }
            Self::InvalidTimestamp { timestamp } => {
                write!(f, "invalid time stamp {timestamp:?}")
            }
            Self::InvalidUncertainty { value } => {
                write!(f, "uncertainty {value} must be finite and above zero")
            }
            Self::NoTolerances => write!(f, "no tolerances were given"),
            Self::TooManyInstances => write!(f, "too many instances for a Part 21 file"),
        }
    }
}

impl std::error::Error for StepError {}

use std::fmt;
use topology::{StableId, TopologyError};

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

/// What kind of shape [`ExportError::NoRecord`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    /// An edge's 3D curve.
    Curve,
    /// A face's surface.
    Surface,
}

/// Error returned by [`export_body`](crate::export_body).
#[derive(Debug, Clone, PartialEq)]
pub enum ExportError {
    /// The file could not be written: a bad option, or a value Part 21
    /// cannot hold.
    Step(StepError),
    /// The body has no shell, so there is nothing to write.
    NoShell,
    /// The body has more than one shell. A body with voids has no mapping
    /// yet.
    MultipleShells { count: usize },
    /// The body's shell has no faces.
    EmptyShell,
    /// A shape has no record, so it is not a line, circle, plane or cylinder
    /// and the file has no entity for it. `id` is that of the edge (for a
    /// curve) or face (for a surface) that holds it.
    NoRecord { kind: ShapeKind, id: StableId },
    /// A loop's halfedges do not make a cycle, so the body is malformed.
    /// `id` is the loop's. [`Body::validate`](topology::Body::validate) says
    /// more.
    BrokenLoop { id: StableId },
    /// A handle in the body does not refer to a live entity. Likewise a
    /// malformed body.
    Topology(TopologyError),
}

impl From<StepError> for ExportError {
    fn from(e: StepError) -> Self {
        Self::Step(e)
    }
}

impl From<TopologyError> for ExportError {
    fn from(e: TopologyError) -> Self {
        Self::Topology(e)
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Step(e) => write!(f, "cannot write the file: {e}"),
            Self::NoShell => write!(f, "the body has no shell"),
            Self::MultipleShells { count } => {
                write!(
                    f,
                    "the body has {count} shells, and only one can be written"
                )
            }
            Self::EmptyShell => write!(f, "the body's shell has no faces"),
            Self::NoRecord { kind, id } => {
                let (what, holder) = match kind {
                    ShapeKind::Curve => ("curve", "edge"),
                    ShapeKind::Surface => ("surface", "face"),
                };
                write!(
                    f,
                    "the {what} of {holder} {} has no record, so it is not a shape the file can hold",
                    id.get()
                )
            }
            Self::BrokenLoop { id } => write!(f, "loop {} is not a cycle of halfedges", id.get()),
            Self::Topology(e) => write!(f, "malformed body: {e}"),
        }
    }
}

impl std::error::Error for ExportError {}

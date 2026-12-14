use geometry::GeometryError;
use std::fmt;
use topology::{Fault, StableId, TopologyError};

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

/// What kind of shape [`ExportError::NoRecord`] or [`ExportError::Unsupported`]
/// is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    /// An edge's 3D curve.
    Curve,
    /// A face's surface.
    Surface,
}

/// Error returned by [`export_body`](crate::export_body).
///
/// Non-exhaustive, so that a new error is not a breaking change.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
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
    /// A shape has no record, so export cannot tell what it is. `id` is that
    /// of the edge (for a curve) or face (for a surface) that holds it.
    NoRecord { kind: ShapeKind, id: StableId },
    /// A shape that can be saved but that export has no entity for yet.
    /// `shape` is the name of its type, such as `NurbsCurve`, and `id` is that
    /// of the edge (for a curve) or face (for a surface) that holds it.
    Unsupported {
        kind: ShapeKind,
        shape: &'static str,
        id: StableId,
    },
    /// A loop's halfedges do not make a cycle, so the body is malformed.
    /// `id` is the loop's. [`Body::validate`](topology::Body::validate) says
    /// more.
    BrokenLoop { id: StableId },
    /// A handle in the body does not refer to a live entity. Likewise a
    /// malformed body.
    Topology(TopologyError),
    /// The uncertainty asked for, `requested` (in millimetres), is under
    /// `largest`, the largest tolerance stored on a vertex or an edge of the
    /// body. The file would claim to be tighter than its geometry.
    UncertaintyBelowTolerance { requested: f64, largest: f64 },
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

/// What a shape of this kind is called, and what holds it.
fn names(kind: ShapeKind) -> (&'static str, &'static str) {
    match kind {
        ShapeKind::Curve => ("curve", "edge"),
        ShapeKind::Surface => ("surface", "face"),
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
                let (what, holder) = names(*kind);
                write!(
                    f,
                    "the {what} of {holder} {} has no record, so it is not a shape the file can hold",
                    id.get()
                )
            }
            Self::Unsupported { kind, shape, id } => {
                let (what, holder) = names(*kind);
                write!(
                    f,
                    "the {what} of {holder} {} is of type {shape}, which export cannot write yet",
                    id.get()
                )
            }
            Self::BrokenLoop { id } => write!(f, "loop {} is not a cycle of halfedges", id.get()),
            Self::Topology(e) => write!(f, "malformed body: {e}"),
            Self::UncertaintyBelowTolerance { requested, largest } => write!(
                f,
                "the uncertainty {requested} mm is under {largest} mm, the largest tolerance \
                 stored on the body"
            ),
        }
    }
}

impl std::error::Error for ExportError {}

/// Error returned by [`import_body`](crate::import_body).
///
/// Every error about one entity of the file names it by keyword and instance
/// number, as in `#21`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ImportError {
    /// The file has no `MANIFOLD_SOLID_BREP` or `SHELL_BASED_SURFACE_MODEL`.
    NoBody,
    /// The file has more than one body, at these instances. One import makes
    /// one body.
    MultipleBodies { instances: Vec<u32> },
    /// The surface model at `instance` has more than one shell. A body is
    /// imported with one shell, as it is exported.
    MultipleShells { instance: u32 },
    /// An entity the kernel cannot represent. A complex instance is named by
    /// all its parts, separated by spaces.
    Unsupported { keyword: String, instance: u32 },
    /// An entity whose parameters are not what its type requires, or that
    /// does not fit with the entities it refers to.
    Malformed {
        keyword: String,
        instance: u32,
        detail: String,
    },
    /// The `EDGE_CURVE` at `instance` is not used exactly once each way, so
    /// its two sides cannot be paired.
    EdgeNotPaired { instance: u32 },
    /// The vertex at `vertex` is not within the import tolerance of the
    /// curve of the edge at `edge`, which it bounds.
    VertexOffCurve { vertex: u32, edge: u32 },
    /// The edge curve at `edge` is not within the import tolerance of the
    /// surface of the face at `face`, or cannot lie on it at all.
    CurveOffSurface { edge: u32, face: u32 },
    /// A curve or surface built from the entity at `instance` was refused by
    /// its constructor.
    Geometry {
        keyword: String,
        instance: u32,
        error: GeometryError,
    },
    /// The body fails [`Body::validate`](topology::Body::validate) at the
    /// import tolerance. The fault was noticed at the entity at `instance`.
    Invalid {
        fault: Fault,
        keyword: String,
        instance: u32,
    },
    /// The body could not be built: it ran out of IDs or slots.
    Topology(TopologyError),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoBody => write!(f, "the file has no solid or surface model"),
            Self::MultipleBodies { instances } => {
                let list: Vec<String> = instances.iter().map(|n| format!("#{n}")).collect();
                write!(f, "the file has several bodies: {}", list.join(", "))
            }
            Self::MultipleShells { instance } => {
                write!(f, "#{instance} has several shells, and a body has one")
            }
            Self::Unsupported { keyword, instance } => {
                write!(
                    f,
                    "#{instance} is an {keyword}, which the kernel cannot represent"
                )
            }
            Self::Malformed {
                keyword,
                instance,
                detail,
            } => write!(f, "#{instance} ({keyword}) is malformed: {detail}"),
            Self::EdgeNotPaired { instance } => write!(
                f,
                "#{instance} (EDGE_CURVE) is not used exactly once each way"
            ),
            Self::VertexOffCurve { vertex, edge } => write!(
                f,
                "#{vertex} (VERTEX_POINT) is off the curve of #{edge} (EDGE_CURVE)"
            ),
            Self::CurveOffSurface { edge, face } => write!(
                f,
                "the curve of #{edge} (EDGE_CURVE) is off the surface of #{face} (ADVANCED_FACE)"
            ),
            Self::Geometry {
                keyword,
                instance,
                error,
            } => write!(f, "#{instance} ({keyword}): {error}"),
            Self::Invalid {
                fault,
                keyword,
                instance,
            } => write!(f, "#{instance} ({keyword}) fails validation: {fault:?}"),
            Self::Topology(e) => write!(f, "cannot build the body: {e}"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<TopologyError> for ImportError {
    fn from(e: TopologyError) -> Self {
        Self::Topology(e)
    }
}

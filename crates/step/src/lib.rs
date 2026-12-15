//! STEP Part 21 (ISO 10303-21) exchange files: writing, reading, and AP242
//! export and import of bodies.
//!
//! [`export_body`] writes a [`topology::Body`] as an AP242 file, and
//! [`import_body`] builds one from the entities it writes, which [`read`]
//! reads from a file:
//!
//! ```
//! use step::{IdOrigin, ImportOptions, import_body, read};
//! use topology::IdSource;
//!
//! let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/box.stp");
//! let file = read(&std::fs::read(path)?)?;
//! let imported = import_body(&file, &ImportOptions::default(), IdSource::new())?;
//! assert_eq!(imported.body.faces().len(), 6);
//! assert_eq!(imported.ids, IdOrigin::Restored);
//! assert_eq!(imported.tolerance.linear(), 1e-4);
//! assert!(imported.body.validate(imported.tolerance).is_ok());
//! // A file we wrote comes back with nothing stored on its vertices.
//! assert!(imported.body.vertices().iter().all(|(_, v)| v.tolerance().is_none()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! An `OPEN_SHELL` may use an edge once: it is a boundary edge, and its other
//! side is a free halfedge with no loop. A surface model is a sheet:
//!
//! ```
//! use step::{ImportOptions, import_body, read};
//! use topology::{BodyKind, IdSource};
//!
//! let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/two_sided_square.stp");
//! // Keep one of the two faces: its four edges are now used once.
//! let text = std::fs::read_to_string(path)?.replace("(#54,#66)", "(#54)");
//! let file = read(text.as_bytes())?;
//! let imported = import_body(&file, &ImportOptions::default(), IdSource::new())?;
//! let body = &imported.body;
//! assert_eq!(body.kind(), BodyKind::Sheet);
//! assert_eq!(body.faces().len(), 1);
//! let free = body.halfedges().iter().filter(|(_, h)| h.parent_loop().is_none());
//! assert_eq!(free.count(), 4);
//! assert!(body.validate(imported.tolerance).is_ok());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The rest is a writer for the Part 21 text a file is made of.
//!
//! The writer checks every value as it is added, so building a file can fail
//! but turning it into text cannot.
//!
//! [`write_ap242_header_and_context`] starts an AP242 file: the header, the
//! product structure, and millimetre, radian and steradian units with a 3D
//! representation context. It returns the [`Part21Writer`] and the ids that
//! shape instances will refer to. [`export_body`] uses it to write a whole
//! body.
//!
//! ```
//! use step::{Header, ProductSpec, write_ap242_header_and_context};
//!
//! let header = Header::ap242("a part", "part.stp", "2026-01-02T03:04:05");
//! let product = ProductSpec {
//!     id: "P1".to_string(),
//!     name: "Part".to_string(),
//!     description: String::new(),
//! };
//! // The uncertainty is the loosest tolerance in the file, in millimetres.
//! let (writer, _ids) = write_ap242_header_and_context(header, &product, 1e-5)?;
//! let file = writer.finish();
//! assert!(file.starts_with("ISO-10303-21;\n"));
//! assert!(file.contains("LENGTH_MEASURE(1.E-5)"));
//! # Ok::<(), step::StepError>(())
//! ```

mod context;
mod error;
mod export;
mod import;
mod reader;
mod shapes;
mod text;
mod value;
mod writer;

pub use context::{
    AP242_APPLICATION_PROTOCOL_YEAR, AP242_ED4_OBJECT_ID, AP242_FILE_SCHEMA, AP242_SCHEMA_NAME,
    ContextIds, ProductSpec, context_uncertainty, write_ap242_header_and_context,
};
pub use error::{ExportError, ImportError, ShapeKind, StepError};
pub use export::{ExportOptions, export_body};
pub use import::{IMPORT_LINEAR_TOLERANCE_MM, IdOrigin, ImportOptions, ImportedBody, import_body};
pub use reader::{
    Part21File, RawEntity, RawInstance, ReadError, ReadErrorKind, ReadLimits, read,
    read_with_limits,
};
pub use text::{encode_real, encode_string};
pub use value::{InstanceId, Value};
pub use writer::{Header, Part21Writer};

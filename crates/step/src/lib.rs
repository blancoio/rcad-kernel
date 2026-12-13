//! A writer for STEP Part 21 (ISO 10303-21) exchange files.
//!
//! [`export_body`] writes a [`topology::Body`] as an AP242 file. The rest is
//! a writer for the Part 21 text it is made of.
//!
//! The writer checks every value as it is added, so building a file can fail
//! but turning it into text cannot.

mod context;
mod error;
mod export;
mod shapes;
mod text;
mod value;
mod writer;

pub use context::{
    AP242_APPLICATION_PROTOCOL_YEAR, AP242_ED4_OBJECT_ID, AP242_FILE_SCHEMA, AP242_SCHEMA_NAME,
    ContextIds, ProductSpec, context_uncertainty, write_ap242_header_and_context,
};
pub use error::{ExportError, ShapeKind, StepError};
pub use export::{ExportOptions, export_body};
pub use text::{encode_real, encode_string};
pub use value::{InstanceId, Value};
pub use writer::{Header, Part21Writer};

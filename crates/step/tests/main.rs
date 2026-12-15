//! The integration tests of `step`, built as one test binary.
//!
//! Each module below was its own test binary; one binary per crate builds and
//! links far faster. A new file under `tests/` must be declared here, or it
//! does not run: CI checks that every file is.

// Helpers shared by several test modules, included once.
#[path = "../../topology/examples/shared/bodies.rs"]
pub mod bodies;
#[path = "../examples/shared/corpus.rs"]
pub mod corpus;

mod context;
mod export;
mod export_by_kind;
mod export_flat_solid;
mod export_spline_entities;
mod export_splines;
mod export_unsupported;
mod export_unsupported_torus;
mod header;
mod import;
mod import_gaps;
mod import_holes;
mod import_moved_refusals;
mod import_open;
mod import_open_boundaries;
mod import_placement;
mod import_refused_shapes;
mod import_seam;
mod import_spline_curves;
mod import_tolerance;
mod import_tolerance_boundaries;
mod import_tolerance_fit;
mod import_units;
mod import_validate_geometry;
mod instances;
mod nurbs;
mod reader;
mod reader_malformed;
mod reader_roundtrip;
mod reals;
mod several_pieces;
mod strings;
mod usage;
mod values;

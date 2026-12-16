//! The integration tests of `intersect`, built as one test binary.
//!
//! A new file under `tests/` must be declared here, or it does not run: CI
//! checks that every file is.

// The checker for results, and the cases the tests build for it.
pub mod fixtures;
pub mod support;

mod accepted;
mod boundaries;
mod damaged;
mod damaged_parts;
mod result_types;
mod types;

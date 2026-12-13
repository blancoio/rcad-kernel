//! How the corpus bodies are exported, shared by the `to_step` example and
//! `tests/export.rs`, so that the golden files in `tests/golden/` are exactly
//! what the example writes.

use step::{ExportOptions, ProductSpec};

/// The time stamp in every corpus file. Fixed, so that the files are the same
/// each time they are written; a caller exporting its own bodies passes the
/// time it wants.
pub const TIME_STAMP: &str = "2026-01-02T03:04:05";

/// The length uncertainty in every corpus file, in millimetres: the kernel's
/// default linear tolerance.
pub const UNCERTAINTY_MM: f64 = 1e-5;

/// The options for the corpus body called `name`.
pub fn options(name: &str) -> ExportOptions {
    ExportOptions {
        product: ProductSpec {
            id: name.to_string(),
            name: name.to_string(),
            description: String::new(),
        },
        description: format!("rcad corpus: {name}"),
        file_name: format!("{name}.stp"),
        time_stamp: TIME_STAMP.to_string(),
        length_uncertainty_mm: UNCERTAINTY_MM,
    }
}

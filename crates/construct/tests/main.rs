//! The integration tests of `construct`, built as one test binary.
//!
//! Each module below was its own test binary; one binary per crate builds and
//! links far faster. A new file under `tests/` must be declared here, or it
//! does not run: CI checks that every file is.

// Helpers shared by several test modules, included once.
pub mod common;
#[path = "ends_common/mod.rs"]
pub mod ends_common;
#[path = "profile_support/mod.rs"]
pub mod profile_support;

mod circle;
mod compatible;
mod compatible_errors;
mod errors;
mod frames_pointwise;
mod frames_pointwise_boundaries;
mod frames_pointwise_thresholds;
mod knot_limit;
mod knot_merge;
mod line;
mod loft;
mod loft_boundaries;
mod loft_ends;
mod loft_ends_boundaries;
mod loft_errors;
mod loft_joints;
mod loft_neighbour;
mod loft_neighbour_boundaries;
mod loft_properties;
mod loft_segments;
mod path_frames;
mod path_frames_boundaries;
mod profile;
mod profile_area;
mod profile_full_turn_reversal;
mod profile_full_turn_reversed_domain;
mod profile_limits;
mod profile_orientation;
mod revolve_boundaries;
mod revolve_circle;
mod revolve_line;
mod revolve_line_boundaries;
mod revolve_spline;
mod ruled;
mod spline;

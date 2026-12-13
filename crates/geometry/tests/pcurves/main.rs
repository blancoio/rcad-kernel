//! Behavioural and boundary tests for `geometry::closed_form_pcurve` (task
//! G4), against the public API only. One test target with a file per module,
//! in `crates/geometry/tests/pcurves/`.
//!
//! Every closed form is checked three ways: by the values it must have,
//! worked out by hand (in exact rational arithmetic where the answer is
//! rational) and quoted in the comments; by the plan's oracle, the surface at
//! the p-curve equalling the curve at 33 parameters, each side by its own
//! `evaluate` through the traits; and by a second oracle in plain `f64`
//! (`fixtures.rs`) that shares no code with the crate.
//!
//! The comments number the rows of the function's table:
//! - rows 1 to 3: a line, circle and ellipse on a plane (`plane.rs`,
//!   `plane_bounds.rs`); any pair outside the table, and the order of the
//!   errors (`errors.rs`).

mod errors;
mod fixtures;
mod plane;
mod plane_bounds;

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
//!   errors (`errors.rs`);
//! - rows 4 to 6: a line, circle and ellipse on a cylinder, and the angle
//!   grid (`cylinder.rs`, `cylinder_bounds.rs`, `grid.rs`); the properties
//!   of orientation, rotation, translation and scale (`properties.rs`);
//! - rows 7 to 9: a line (a ruling), circle and ellipse on a cone
//!   (`cone.rs`, `cone_bounds.rs`).

mod cone;
mod cone_bounds;
mod cylinder;
mod cylinder_bounds;
mod errors;
mod fixtures;
mod grid;
mod plane;
mod plane_bounds;
mod properties;

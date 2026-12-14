//! Knot removal. The oracles are control points and bounds worked out by hand,
//! the change measured densely with the Cox-de Boor definition (not the
//! crate's evaluation), and knots that insertion has just added, which must
//! come out again.

mod equal_weights;
mod extremes;
pub mod fixtures;
mod rational;
mod rules;

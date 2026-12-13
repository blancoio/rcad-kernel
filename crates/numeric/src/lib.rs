//! Numeric primitives for the rcad kernel.
//!
//! Phase 1 backs comparisons with plain `f64`; phase 2 swaps the internals
//! for exact predicates without changing call sites (see docs/design.md).

mod orientation;
mod tolerance;

pub use orientation::{Sign, orient2d, orient3d};
pub use tolerance::{Tolerance, ToleranceError};

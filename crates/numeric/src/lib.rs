//! Numeric primitives for the rcad kernel.
//!
//! Phase 1 backs comparisons with plain `f64`; phase 2 swaps the internals
//! for exact predicates without changing call sites (see docs/design.md).

mod tolerance;

pub use tolerance::{Tolerance, ToleranceError};

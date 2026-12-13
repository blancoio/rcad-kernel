//! Numeric primitives for the rcad kernel.
//!
//! The orientation predicates and vertex coincidence are exact. Tolerance comparisons stay plain
//! `f64`, by design (see docs/design.md).

mod coincidence;
mod exact;
mod expansion;
mod orientation;
mod tolerance;

pub use coincidence::coincident;
pub use orientation::{Sign, orient2d, orient3d};
pub use tolerance::{Tolerance, ToleranceError};

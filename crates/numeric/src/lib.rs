//! Numeric primitives for the rcad kernel.
//!
//! The orientation predicates ([`orient2d`], [`orient3d`]) and vertex coincidence
//! ([`coincident`]) are exact: they give the answer for the `f64` values passed in, with no
//! rounding. Coincidence is strict: points exactly a tolerance apart are apart. The comparisons
//! on [`Tolerance`] stay plain `f64`, by design (see docs/design.md).

mod coincidence;
mod exact;
mod expansion;
mod orientation;
mod tolerance;

pub use coincidence::coincident;
pub use orientation::{Sign, orient2d, orient3d};
pub use tolerance::{Tolerance, ToleranceError};

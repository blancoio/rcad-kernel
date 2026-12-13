//! Operations that build and change whole bodies.
//!
//! Empty for now. Construction from profiles (extrude, revolve, loft, sweep)
//! comes first, then booleans and the feature tree. Every operation will
//! return its body with one shared kind of change report, defined here.
//!
//! The crate is above [`topology`], which stores and checks a body and has the
//! Euler operators that these operations are made of. Mathematics on bare
//! curves and surfaces belongs in the crates below, so that it can be tested
//! without a body.

// Nothing uses it yet. Goes when the first operation does.
use topology as _;

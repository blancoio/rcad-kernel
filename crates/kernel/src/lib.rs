//! Operations that build and change whole bodies.
//!
//! Construction from profiles (extrude, revolve, loft, sweep) comes first,
//! then booleans and the feature tree. Every operation returns its body with
//! one shared kind of change report, a [`Report`]: what became of each entity
//! of the operands, and where each entity of the result came from.
//! [`Report::check`] proves one complete, and [`Report::join`] makes one report
//! of two steps.
//!
//! The crate is above [`topology`], which stores and checks a body and has the
//! Euler operators that these operations are made of. Mathematics on bare
//! curves and surfaces belongs in the crates below, so that it can be tested
//! without a body.

mod check;
mod join;
mod report;

pub use check::{Inventory, ReportError};
pub use join::JoinError;
pub use report::{EntityRef, Entry, Fate, Kind, Report};

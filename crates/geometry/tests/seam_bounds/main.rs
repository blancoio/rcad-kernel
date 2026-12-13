//! Boundary tests for `geometry::place_loops` (task G8), against the public
//! API only. One test target with a file per area, in
//! `crates/geometry/tests/seam_bounds/`. The behaviour tests are in
//! `crates/geometry/tests/seams/`.
//!
//! Every case sits exactly at a threshold, one step under it and one step
//! over it, and says which of `<` and `<=` the function uses there. Values
//! are chosen to be exact in `f64` (powers of two, and multiples of
//! `ANGLE_GRID`, of which `TAU` is a whole number), so the expected numbers
//! are exact sums worked out by hand and no oracle shares code with the
//! function.
//!
//! - `full_turn.rs`: a face of one turn, just under and just over, on the
//!   cylinder and on the cone; the fit-back of a p-curve that ends past the
//!   turn.
//! - `snap.rs`: the gap between one p-curve's end and the next's start.
//! - `turns.rs`: the whole turns the first p-curve, the holes and the lone
//!   points are moved by.
//! - `errors.rs`: the order of the errors, and that an error changes nothing.
//!
//! Where the sphere (G6) and the torus (G7) slot in: each needs its own
//! `Kind` in `fixtures.rs` and a row in the threshold tests of `full_turn.rs`
//! and `snap.rs`, with its slack (`linear / max(R cos v)`; for the torus's `u`
//! `linear / max(R + r cos v)`, and for its `v` `linear / r`).

mod errors;
mod fixtures;
mod full_turn;
mod snap;
mod turns;

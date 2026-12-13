//! Behavioural tests for `geometry::place_loops` (task G8), against the public
//! API only. One test target with a file per topic, in
//! `crates/geometry/tests/seams/`. The private core `place`, which the torus's
//! `v` direction needs and which has no public surface until G7, is tested
//! inline in `crates/geometry/src/seam/tests.rs`.
//!
//! The loops are built the way an importer builds them: 3D lines and circles
//! (`fixtures::Edge`) are turned into [`geometry::LoopPcurve`]s with
//! `closed_form_pcurve` on a cylinder or a cone whose domains are
//! placeholders. Five oracles, each on both surfaces:
//!
//! 1. Model space: after placement every p-curve still draws its 3D edge, and
//!    still draws what it drew before, at 17 or more parameters (to rounding
//!    where whole turns moved it, within the linear tolerance where a snap
//!    did). Both sides evaluate from the definition of the surface in plain
//!    `f64` (`fixtures::plain`), which accepts any `u`.
//! 2. The plan's oracle: a patch across the seam, and the same patch with the
//!    frame turned by hand so that it is not (`cylinder.rs`, `cone.rs`).
//! 3. Each loop is continuous and inside the range returned.
//! 4. A hole given whole turns extra comes back in `[L, L + TAU)`.
//! 5. A full-turn lateral face gets exactly `(start, start + TAU)`.
//!
//! The properties (idempotence, turns of the input, translation along the
//! axis, agreement of cone and cylinder, dynamic range, lone points) are in
//! `properties.rs`.
//!
//! Where sphere (G6) and torus (G7) slot in: each is one more `Geo` kind in
//! `fixtures.rs` (an `arc` and a `ruling` of its own) and one more call of the
//! shared scenarios in `cylinder.rs`/`cone.rs`; the scenarios take a `Geo`.
//! They are not here because neither surface is on this branch.

mod cone;
mod cylinder;
mod fixtures;
mod properties;

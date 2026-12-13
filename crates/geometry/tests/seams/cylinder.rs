//! Cylinders: the five oracles, mirroring `step/tests/import_holes.rs` for
//! the holes.

use crate::fixtures::*;

#[test]
fn a_full_turn_face_gets_exactly_a_turn_from_the_grid_over_65_frame_turns() {
    full_turn(cylinder(1.0));
    full_turn(cylinder(37.5));
}

#[test]
fn a_full_turn_face_on_a_tilted_frame() {
    full_turn(cylinder(2.0).with_frame(tilted()));
}

#[test]
fn a_patch_across_the_seam_matches_the_same_patch_turned_off_it() {
    // 3.2: the patch is at -0.4..0.4. The others: across, past and below.
    across_the_seam(cylinder(1.0), &[3.2, 2.9, 0.3, -2.0, 7.0, -7.0, 3.0]);
    across_the_seam(cylinder(1.0).with_frame(tilted()), &[3.2, -1.0]);
}

#[test]
fn a_hole_given_whole_turns_comes_back_within_a_turn_of_the_outer_loop() {
    // Windows at 4.0 (past the outer start by under a turn) and -2.0 (below
    // it, so a turn up), and 0.5 (below the start 1.0 by half).
    holes(cylinder(1.0), &[4.0, -2.0, 0.5]);
}

#[test]
fn a_hole_across_the_seam_on_the_golden_cylinder() {
    // As in import_holes.rs: radius 1, angles near the seam at pi.
    holes(cylinder(1.0), &[3.0, -3.0, 3.1]);
}

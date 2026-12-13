//! Cones: the same five oracles as `cylinder.rs`. The holes are what the
//! task adds on the cone.

use crate::fixtures::*;

#[test]
fn a_full_turn_face_gets_exactly_a_turn_from_the_grid_over_65_frame_turns() {
    full_turn(cone(2.0, 0.75));
    full_turn(cone(0.5, 0.3));
}

#[test]
fn a_full_turn_face_on_a_tilted_frame() {
    full_turn(cone(2.0, 0.75).with_frame(tilted()));
}

#[test]
fn a_patch_across_the_seam_matches_the_same_patch_turned_off_it() {
    across_the_seam(cone(2.0, 0.75), &[3.2, 2.9, 0.3, -2.0, 7.0, -7.0, 3.0]);
    across_the_seam(cone(1.0, 0.4).with_frame(tilted()), &[3.2, -1.0]);
}

#[test]
fn a_hole_given_whole_turns_comes_back_within_a_turn_of_the_outer_loop() {
    holes(cone(2.0, 0.75), &[4.0, -2.0, 0.5]);
}

#[test]
fn a_hole_across_the_seam() {
    holes(cone(2.0, 0.75), &[3.0, -3.0, 3.1]);
    holes(cone(1.0, 0.4).with_frame(tilted()), &[3.0, -2.0]);
}

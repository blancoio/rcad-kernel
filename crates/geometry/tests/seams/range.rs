//! The stated dynamic range (docs/design.md, Dynamic range): a model is at
//! most `1e11` times the linear tolerance across. The slack, `linear / rmax`,
//! is then from just under one radian (a face whose largest distance from the
//! axis is barely above the tolerance) down to `1e-11` rad. The rules run
//! on it as they do at a radius of a few millimetres, in every direction.

use super::fixtures::*;
use std::f64::consts::TAU;

const LINEAR: f64 = 1e-5;

/// The largest distance from the axis, as a multiple of the linear tolerance:
/// just above the least that is not refused, a few, a few millimetres, and a
/// quarter of the largest model.
const REACH: [f64; 5] = [1.25, 4.0, 2.0e5, 1.0e8, 2.5e10];

fn lows() -> impl Iterator<Item = (f64, f64)> {
    REACH.iter().map(|m| (*m, m * LINEAR))
}

#[test]
fn a_seam_patch_is_placed_across_the_range() {
    let (a0, a1, c0, c1) = (2.8, 3.6, -0.25, 0.0);
    for case in CASES {
        for (multiple, rmax) in lows() {
            let what = format!("{case:?}, {multiple:e} times the tolerance");
            let base = case.wrapped(&[case.patch(a0, a1, c0, c1)]);
            let mut loops = base.clone();
            let r = case.place_reaching(rmax, &mut loops, &mut [], tol(LINEAR));
            let extent = r.unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(case.along(extent), (a0, a1), "{what}");
            assert_continuous_and_inside(case, &loops, case.along(extent), &what);
        }
    }
}

#[test]
fn a_face_of_a_turn_is_a_turn_and_the_gap_to_join_is_the_slack_across_the_range() {
    for case in CASES {
        for (multiple, rmax) in lows() {
            let slack = LINEAR / rmax;
            let what = format!("{case:?}, {multiple:e} times the tolerance (slack {slack:e})");
            for (span, turn) in [
                (TAU, true),
                (TAU - slack * 0.5, true),
                (TAU - slack * 2.0, false),
                (TAU + slack * 2.0, false),
            ] {
                let mut loops = vec![case.patch(0.0, span, -0.25, 0.0)];
                let r = case.place_reaching(rmax, &mut loops, &mut [], tol(LINEAR));
                let along = case.along(r.unwrap());
                let want = if turn { (0.0, TAU) } else { (0.0, span) };
                assert_eq!(along, want, "{what}: span {span}");
            }
            for (gap, joined) in [(slack * 0.5, true), (slack * 2.0, false)] {
                let mut loops = vec![vec![
                    case.line((-1.0, 0.0), (1.0, 0.0), 1.0, true),
                    case.line((gap, -0.25), (0.0, 1.0), 0.25, true),
                ]];
                case.place_reaching(rmax, &mut loops, &mut [], tol(LINEAR))
                    .unwrap();
                let got = case.origin(&loops[0][1]);
                assert_eq!(got, if joined { 0.0 } else { gap }, "{what}: gap {gap:e}");
            }
        }
    }
}

#[test]
fn a_face_whose_reach_is_the_tolerance_is_refused_and_just_above_it_is_placed() {
    for case in CASES {
        if case.shape == Shape::Cylinder || case.dir == Dir::V {
            continue;
        }
        let mut loops = vec![case.patch(0.0, 1.0, -0.25, 0.0)];
        let given = loops.clone();
        let refused = case.place_reaching(LINEAR, &mut loops, &mut [], tol(LINEAR));
        assert!(refused.is_err(), "{case:?}: reach equal to the tolerance");
        assert_eq!(loops, given, "{case:?}: nothing moved");
        let just_over = case.place_reaching(above(LINEAR), &mut loops, &mut [], tol(LINEAR));
        assert!(just_over.is_ok(), "{case:?}: {just_over:?}");
    }
}

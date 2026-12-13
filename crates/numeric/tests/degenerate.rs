//! Task 14b: the near-collinear and near-coplanar corpus, phase 2's
//! regression target.
//!
//! Each case keeps two answers. `exact` is the true sign, worked out by hand
//! from how the points were built, never from the code under test. `phase1`
//! is what the plain `f64` predicates of task 14a answer now, wrong or not,
//! and is what these tests assert. Where the two differ, phase 1 is wrong.
//! Phase 2 should make `phase1` equal `exact` everywhere; updating these
//! values then is a test change to record in docs/test-changes.md.
//!
//! The points are one or a few units in the last place off a line or plane
//! through points much farther away. Every coordinate is exactly
//! representable, so the inputs themselves carry no rounding: only the
//! arithmetic inside the predicate rounds.

use numeric::{Sign, orient2d, orient3d};

/// 2^-53: one unit in the last place of numbers in `[0.5, 1)`.
const U: f64 = f64::EPSILON / 2.0;

fn sign_of(value: i64) -> Sign {
    match value.signum() {
        -1 => Sign::Negative,
        0 => Sign::Zero,
        _ => Sign::Positive,
    }
}

fn index(sign: Sign) -> usize {
    match sign {
        Sign::Negative => 0,
        Sign::Zero => 1,
        Sign::Positive => 2,
    }
}

/// How many cases of a sweep fall in each pair of answers:
/// `table[exact][phase1]`, in the order negative, zero, positive. Only the
/// diagonal is right.
type Table = [[usize; 3]; 3];

fn tabulate(cases: impl Iterator<Item = (Sign, Sign)>) -> Table {
    let mut table = [[0; 3]; 3];
    for (exact, phase1) in cases {
        table[index(exact)][index(phase1)] += 1;
    }
    table
}

// Near-collinear.
//
// `q` and `r` lie on the line y = x, and `p` near its point (0.5, 0.5),
// moved `i` and `j` units in the last place along x and y. All three
// coordinates of `p` are exact, since 0.5 + 255 * 2^-53 is still below 1.
// Going from `q` to `r` is going up the line, so `p` is to its left, and
// `q`, `r`, `p` turn anticlockwise, exactly when y > x, which is when
// j > i. Every rotation of the three points has that same exact answer.

const Q: [f64; 2] = [12.0, 12.0];
const R: [f64; 2] = [24.0, 24.0];

fn near_line(i: u32, j: u32) -> [f64; 2] {
    [0.5 + f64::from(i) * U, 0.5 + f64::from(j) * U]
}

fn line_exact(i: u32, j: u32) -> Sign {
    sign_of(i64::from(j) - i64::from(i))
}

// The exact answers above agree with the predicate where it cannot be
// wrong: points far off the line, and on it at the corner of the sweep.
#[test]
fn the_line_sweep_has_the_signs_it_claims() {
    assert_eq!(orient2d(Q, R, [0.0, 1.0]), Some(Sign::Positive));
    assert_eq!(orient2d(Q, R, [1.0, 0.0]), Some(Sign::Negative));
    assert_eq!(line_exact(0, 0), Sign::Zero);
    assert_eq!(orient2d(near_line(0, 0), Q, R), Some(Sign::Zero));
}

/// One unit in the last place above the line, `orient2d` says it is on it.
#[test]
fn just_off_a_line_reads_as_on_it() {
    let p = near_line(0, 1);
    let (exact, phase1) = (Sign::Positive, Sign::Zero);
    assert_eq!(line_exact(0, 1), exact);
    assert_eq!(orient2d(p, Q, R), Some(phase1));
}

/// One point, three rotations of the same triangle, three answers. Exactly,
/// all are positive. Rotating the points is meant to change nothing, which
/// task 14a tests on exact inputs.
#[test]
fn rotating_the_points_changes_the_answer() {
    let p = near_line(41, 48);
    assert_eq!(line_exact(41, 48), Sign::Positive);
    assert_eq!(orient2d(p, Q, R), Some(Sign::Positive));
    assert_eq!(orient2d(Q, R, p), Some(Sign::Negative));
    assert_eq!(orient2d(R, p, Q), Some(Sign::Zero));
}

/// Every `p` with `i` and `j` below 256, under each rotation. None of the
/// three is right everywhere, and the middle one gives the wrong sign, not
/// just a false zero, 672 times.
#[test]
fn near_collinear_sweep() {
    type Rotation = fn([f64; 2]) -> Option<Sign>;
    let rotations: [(Rotation, Table); 3] = [
        (
            |p| orient2d(p, Q, R),
            [[26894, 5746, 0], [0, 256, 0], [0, 5746, 26894]],
        ),
        (
            |p| orient2d(Q, R, p),
            [[26654, 5650, 336], [0, 256, 0], [336, 5650, 26654]],
        ),
        (
            |p| orient2d(R, p, Q),
            [[29764, 2876, 0], [0, 256, 0], [0, 2876, 29764]],
        ),
    ];
    for (n, (rotation, recorded)) in rotations.into_iter().enumerate() {
        let cases = (0..256).flat_map(|i| (0..256).map(move |j| (i, j)));
        let table = tabulate(cases.map(|(i, j)| {
            let phase1 = rotation(near_line(i, j)).unwrap();
            (line_exact(i, j), phase1)
        }));
        assert_eq!(table, recorded, "rotation {n}");
    }
}

// Near-coplanar.
//
// `A`, `B` and `C` lie on the plane z = x + y, and `d` near its point
// (0.5, 0.5, 1), moved `i` units in the last place along x and `j` units in
// the last place of 1 (2^-52, two of ours) along z. All coordinates are
// exact: 1 + 127 * 2^-52 is below 2. (B - A) × (C - A) = (432, 432, -432),
// so the positive side is where x + y - z > 0, which for `d` is
// (i - 2j) * 2^-53: positive when i > 2j.

const A: [f64; 3] = [12.0, 0.0, 12.0];
const B: [f64; 3] = [0.0, 24.0, 24.0];
const C: [f64; 3] = [24.0, 12.0, 36.0];

fn near_plane(i: u32, j: u32) -> [f64; 3] {
    [0.5 + f64::from(i) * U, 0.5, 1.0 + f64::from(j) * 2.0 * U]
}

fn plane_exact(i: u32, j: u32) -> Sign {
    sign_of(i64::from(i) - 2 * i64::from(j))
}

#[test]
fn the_plane_sweep_has_the_signs_it_claims() {
    assert_eq!(orient3d(A, B, C, [1.0, 1.0, 0.0]), Some(Sign::Positive));
    assert_eq!(orient3d(A, B, C, [0.0, 0.0, 1.0]), Some(Sign::Negative));
    assert_eq!(plane_exact(0, 0), Sign::Zero);
    assert_eq!(orient3d(A, B, C, near_plane(0, 0)), Some(Sign::Zero));
}

/// Above the plane by 7 units in the last place, `orient3d` says below.
#[test]
fn just_above_a_plane_reads_as_below() {
    let (exact, phase1) = (Sign::Positive, Sign::Negative);
    assert_eq!(plane_exact(17, 5), exact);
    assert_eq!(orient3d(A, B, C, near_plane(17, 5)), Some(phase1));
}

/// Below the plane, `orient3d` says on it.
#[test]
fn just_below_a_plane_reads_as_on_it() {
    let (exact, phase1) = (Sign::Negative, Sign::Zero);
    assert_eq!(plane_exact(0, 1), exact);
    assert_eq!(orient3d(A, B, C, near_plane(0, 1)), Some(phase1));
}

/// Exactly on the plane, `orient3d` says below.
#[test]
fn on_a_plane_reads_as_off_it() {
    let (exact, phase1) = (Sign::Zero, Sign::Negative);
    assert_eq!(plane_exact(18, 9), exact);
    assert_eq!(orient3d(A, B, C, near_plane(18, 9)), Some(phase1));
}

/// Every `d` with `i` below 256 and `j` below 128. Unlike the line, this
/// goes wrong in every way: wrong signs, false zeros, and points on the plane
/// read as off it.
#[test]
fn near_coplanar_sweep() {
    let cases = (0..256).flat_map(|i| (0..128).map(move |j| (i, j)));
    let table = tabulate(cases.map(|(i, j)| {
        let phase1 = orient3d(A, B, C, near_plane(i, j)).unwrap();
        (plane_exact(i, j), phase1)
    }));
    let recorded = [[14144, 1324, 788], [53, 35, 40], [717, 1293, 14374]];
    assert_eq!(table, recorded);
}

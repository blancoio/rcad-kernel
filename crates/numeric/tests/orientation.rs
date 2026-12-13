//! Behavioural tests for the orientation predicates.
//!
//! These test what the phase 1 `f64` predicates promise: the right sign
//! whenever the determinant is computed without rounding, including inputs
//! one unit in the last place off degenerate. Inputs where rounding gives the
//! wrong sign are task 14b's corpus, not these tests.

use numeric::{Sign, orient2d, orient3d};

/// 2^-53: one unit in the last place of numbers in `[0.5, 1)`.
const ULP_HALF: f64 = f64::EPSILON / 2.0;

fn flip(sign: Sign) -> Sign {
    match sign {
        Sign::Negative => Sign::Positive,
        Sign::Zero => Sign::Zero,
        Sign::Positive => Sign::Negative,
    }
}

// orient2d

#[test]
fn anticlockwise_is_positive_and_clockwise_negative() {
    let (a, b, c) = ([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]);
    assert_eq!(orient2d(a, b, c), Some(Sign::Positive));
    assert_eq!(orient2d(a, c, b), Some(Sign::Negative));
}

#[test]
fn collinear_and_repeated_points_are_zero() {
    let (a, b, c) = ([0.0, 0.0], [1.0, 1.0], [2.0, 2.0]);
    assert_eq!(orient2d(a, b, c), Some(Sign::Zero));
    assert_eq!(orient2d(c, a, b), Some(Sign::Zero));
    assert_eq!(orient2d(a, a, b), Some(Sign::Zero));
    assert_eq!(orient2d(a, a, a), Some(Sign::Zero));
}

// Swapping two points reverses the turn; rotating all three keeps it.
#[test]
fn orient2d_is_antisymmetric_and_cyclic() {
    let triples = [
        ([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]),
        ([3.0, -2.0], [-1.0, 5.0], [0.5, 0.25]),
        ([0.0, 0.0], [1.0, 1.0], [2.0, 2.0]),
        ([-7.0, 1.0], [2.0, 3.0], [4.0, -6.0]),
    ];
    for (a, b, c) in triples {
        let sign = orient2d(a, b, c).unwrap();
        assert_eq!(orient2d(b, c, a), Some(sign));
        assert_eq!(orient2d(c, a, b), Some(sign));
        assert_eq!(orient2d(b, a, c), Some(flip(sign)));
        assert_eq!(orient2d(a, c, b), Some(flip(sign)));
        assert_eq!(orient2d(c, b, a), Some(flip(sign)));
    }
}

// Moving every point by the same amount changes nothing, here where the
// moved coordinates are exact.
#[test]
fn orient2d_ignores_an_exact_translation() {
    let (a, b, c) = ([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]);
    for shift in [1024.0, -1.0e6, 2.0f64.powi(40)] {
        let moved = |p: [f64; 2]| [p[0] + shift, p[1] - shift];
        assert_eq!(orient2d(moved(a), moved(b), moved(c)), Some(Sign::Positive));
    }
}

// The line y = x through (0, 0) and (1, 1), and points on it and one unit in
// the last place off it either way. Every step of these is exact, so the
// sign is right: zero exactly on the line, and not zero one ulp off.
#[test]
fn one_ulp_off_a_line_is_not_on_it() {
    let (a, b) = ([0.0, 0.0], [1.0, 1.0]);
    assert_eq!(orient2d(a, b, [0.5, 0.5]), Some(Sign::Zero));
    assert_eq!(orient2d(a, b, [0.5, 0.5 + ULP_HALF]), Some(Sign::Positive));
    assert_eq!(orient2d(a, b, [0.5 + ULP_HALF, 0.5]), Some(Sign::Negative));
}

#[test]
fn orient2d_has_no_answer_for_non_finite_input() {
    let (a, b) = ([0.0, 0.0], [1.0, 0.0]);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(orient2d(a, b, [bad, 1.0]), None);
        assert_eq!(orient2d([0.0, bad], b, [0.0, 1.0]), None);
    }
}

// Finite input whose determinant overflows has no answer either, rather
// than the sign of an infinity. Just under, the largest coordinates whose
// products stay finite still answer.
#[test]
fn orient2d_has_no_answer_when_the_determinant_overflows() {
    let big = 1.0e200;
    assert_eq!(orient2d([0.0, 0.0], [big, 0.0], [0.0, big]), None);
    let fits = 1.0e150;
    let answer = orient2d([0.0, 0.0], [fits, 0.0], [0.0, fits]);
    assert_eq!(answer, Some(Sign::Positive));
}

// orient3d

// Positive when `d` is on the side of the plane of `a`, `b` and `c` from
// which they turn anticlockwise: the side (b - a) × (c - a) points to.
#[test]
fn above_is_positive_and_below_negative() {
    let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert_eq!(orient3d(a, b, c, [0.0, 0.0, 1.0]), Some(Sign::Positive));
    assert_eq!(orient3d(a, b, c, [0.3, 0.2, -1.0]), Some(Sign::Negative));
    assert_eq!(orient3d(a, c, b, [0.0, 0.0, 1.0]), Some(Sign::Negative));
}

#[test]
fn coplanar_and_repeated_points_are_zero() {
    let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]);
    assert_eq!(orient3d(a, b, c, [2.0, 3.0, 5.0]), Some(Sign::Zero));
    assert_eq!(orient3d(a, b, c, a), Some(Sign::Zero));
    // Three collinear points span no plane.
    let on_a_line = [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [2.0, 2.0, 2.0]];
    let [p, q, r] = on_a_line;
    assert_eq!(orient3d(p, q, r, [5.0, -1.0, 0.0]), Some(Sign::Zero));
}

// Swapping any two of the four points flips the sign.
#[test]
fn orient3d_flips_with_every_swap() {
    let quads = [
        [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ],
        [
            [3.0, -2.0, 1.0],
            [-1.0, 5.0, 2.0],
            [0.5, 0.25, -4.0],
            [7.0, 7.0, 7.0],
        ],
        [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [2.0, 3.0, 5.0],
        ],
    ];
    for points in quads {
        let sign = orient3d(points[0], points[1], points[2], points[3]).unwrap();
        for i in 0..4 {
            for j in i + 1..4 {
                let mut swapped = points;
                swapped.swap(i, j);
                let [a, b, c, d] = swapped;
                assert_eq!(orient3d(a, b, c, d), Some(flip(sign)), "swap {i} {j}");
            }
        }
    }
}

#[test]
fn orient3d_ignores_an_exact_translation() {
    let points = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    for shift in [1024.0, -1.0e6, 2.0f64.powi(40)] {
        let [a, b, c, d] = points.map(|p| [p[0] + shift, p[1] - shift, p[2] + shift]);
        assert_eq!(orient3d(a, b, c, d), Some(Sign::Positive));
    }
}

// The tilted plane z = x + y, and points on it and one unit in the last
// place above and below it. Every step of these is exact.
#[test]
fn one_ulp_off_a_plane_is_not_on_it() {
    let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]);
    let point = |z| [0.5, 0.25, z];
    assert_eq!(orient3d(a, b, c, point(0.75)), Some(Sign::Zero));
    assert_eq!(
        orient3d(a, b, c, point(0.75 + ULP_HALF)),
        Some(Sign::Positive)
    );
    assert_eq!(
        orient3d(a, b, c, point(0.75 - ULP_HALF)),
        Some(Sign::Negative)
    );
}

#[test]
fn orient3d_has_no_answer_for_non_finite_input() {
    let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(orient3d(a, b, c, [0.0, 0.0, bad]), None);
        assert_eq!(orient3d([bad, 0.0, 0.0], b, c, [0.0, 0.0, 1.0]), None);
    }
}

// Products of three coordinates: 1e110 cubed overflows, 1e100 cubed does
// not.
#[test]
fn orient3d_has_no_answer_when_the_determinant_overflows() {
    let corner = |s: f64| ([0.0, 0.0, 0.0], [s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, s]);
    let (a, b, c, d) = corner(1.0e110);
    assert_eq!(orient3d(a, b, c, d), None);
    let (a, b, c, d) = corner(1.0e100);
    assert_eq!(orient3d(a, b, c, d), Some(Sign::Positive));
}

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

// The answer does not depend on the size of the triangle: the same right
// triangle from the largest scale to the smallest subnormal, where the
// determinant itself would overflow or underflow. Scaling every point by a
// power of two never changes the true sign.
#[test]
fn orient2d_answers_at_every_scale() {
    for scale in [1e300, 1e200, 1e150, 1.0, 1e-150, 1e-200, 1e-300, 5e-324] {
        let (a, b, c) = ([0.0, 0.0], [scale, 0.0], [0.0, scale]);
        assert_eq!(orient2d(a, b, c), Some(Sign::Positive), "{scale}");
        assert_eq!(orient2d(a, c, b), Some(Sign::Negative), "{scale}");
        assert_eq!(
            orient2d(a, b, [2.0 * scale, 0.0]),
            Some(Sign::Zero),
            "{scale}"
        );
    }
}

// No answer only when a coordinate differs from the last point's by more
// than an f64 holds. Just under, the largest such difference still answers.
#[test]
fn orient2d_has_no_answer_when_a_difference_overflows() {
    let (half, max) = (f64::MAX / 2.0, f64::MAX);
    let top = [0.0, half];
    // a - c is -MAX: clockwise.
    assert_eq!(
        orient2d([-half, 0.0], top, [half, 0.0]),
        Some(Sign::Negative)
    );
    assert_eq!(orient2d([-max, 0.0], top, [max, 0.0]), None);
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

#[test]
fn orient3d_answers_at_every_scale() {
    for scale in [1e300, 1e110, 1.0, 1e-110, 1e-200, 1e-300, 5e-324] {
        let z = [0.0, 0.0, 0.0];
        let (a, b, c) = ([scale, 0.0, 0.0], [0.0, scale, 0.0], [0.0, 0.0, scale]);
        assert_eq!(orient3d(z, a, b, c), Some(Sign::Positive), "{scale}");
        assert_eq!(orient3d(z, b, a, c), Some(Sign::Negative), "{scale}");
        let level = [scale, scale, 0.0];
        assert_eq!(orient3d(z, a, b, level), Some(Sign::Zero), "{scale}");
    }
}

#[test]
fn orient3d_has_no_answer_when_a_difference_overflows() {
    let (half, max) = (f64::MAX / 2.0, f64::MAX);
    let (b, c) = ([0.0, half, 0.0], [0.0, 0.0, half]);
    // (b - a) × (c - a) has a positive x, and d - a is (MAX, 0, 0).
    let answer = orient3d([-half, 0.0, 0.0], b, c, [half, 0.0, 0.0]);
    assert_eq!(answer, Some(Sign::Positive));
    assert_eq!(orient3d([-max, 0.0, 0.0], b, c, [max, 0.0, 0.0]), None);
}

// The documented limit: differences spanning about 2^1023, from 1 to MAX,
// make the smaller products underflow once rescaled. This sliver is exactly
// positive and reads as flat.
#[test]
fn a_sliver_spanning_the_whole_range_can_read_as_flat() {
    let half = f64::MAX / 2.0;
    let (b, c) = ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let (exact, phase1) = (Sign::Positive, Sign::Zero);
    assert_ne!(exact, phase1);
    let answer = orient3d([-half, 0.0, 0.0], b, c, [half, 0.0, 0.0]);
    assert_eq!(answer, Some(phase1));
}

//! Boundary cases of `derivative_bounds` and `partial_bounds`: the orders
//! just above the degree, a weight one ulp away from the others, a C0 join,
//! and coordinates near the top of the range.
//!
//! Where a threshold appears, the case at it, the one just under and the one
//! just over are all here, made with `f64::next_down` and `f64::next_up`.
//! Expected values are worked by hand in exact integers (see each comment);
//! the hodograph control points of a Bezier curve of degree `p` are
//! `Q^(k)_i = (p - k + 1) (Q^(k-1)_{i+1} - Q^(k-1)_i)`, and for a polynomial
//! curve each entry of `derivative_bounds` is the largest of them.

use geometry::{Curve, Point3, Side};
use nurbs::{KnotVector, NurbsCurve, NurbsError, NurbsSurface};

/// The relative slack the bounds are valid to (spec: "to rounding").
const SLACK: f64 = 1e-12;

fn bezier_knots(degree: usize) -> KnotVector {
    let mut t = vec![0.0; degree + 1];
    t.extend(vec![1.0; degree + 1]);
    KnotVector::new(degree, t).unwrap()
}

fn pts(p: &[[f64; 3]]) -> Vec<Point3> {
    p.iter().map(|&[x, y, z]| Point3::new(x, y, z)).collect()
}

/// One Bezier span of the given degree, with a spatial control polygon of
/// `degree + 1` points.
fn bezier(degree: usize, weights: &[f64]) -> NurbsCurve {
    let polygon: [&[[f64; 3]]; 4] = [
        &[],
        &[[0.0, 0.0, 0.0], [3.0, 4.0, 12.0]],
        &[[0.0, 0.0, 0.0], [1.0, 2.0, 0.0], [2.0, 0.0, 1.0]],
        &[
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [3.0, -1.0, 2.0],
            [4.0, 1.0, 1.0],
        ],
    ];
    NurbsCurve::new(bezier_knots(degree), pts(polygon[degree]), weights.to_vec()).unwrap()
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= SLACK * expected.abs().max(1.0),
        "{what}: {actual} is not {expected}"
    );
}

// ---------------------------------------------------------------------
// Orders above the degree.
// ---------------------------------------------------------------------

/// Threshold: order `k` against the degree `p`. Order `k <= p` is positive
/// and order `k > p` is exactly 0 (`<=` is the side of the nonzero entries),
/// when all weights are equal. Weights that are equal but not 1 count too:
/// they are divided by the largest, which makes each exactly 1.
#[test]
fn equal_weights_make_the_orders_above_the_degree_exactly_zero() {
    for degree in 1..=3 {
        for w in [1.0, 2.5, 1e-3, 1e6] {
            let bounds = bezier(degree, &vec![w; degree + 1])
                .derivative_bounds()
                .unwrap();
            for (k, &bound) in bounds.iter().enumerate().take(degree + 1).skip(1) {
                assert!(bound > 0.0, "degree {degree}, weight {w}, order {k}");
            }
            for (k, &bound) in bounds.iter().enumerate().skip(degree + 1) {
                assert_eq!(bound, 0.0, "degree {degree}, weight {w}, order {k}");
            }
        }
    }
}

/// With one weight different, the quotient rule brings in the lower orders,
/// so the orders above the degree are positive, whichever weight it is and
/// whether it is larger or smaller than the rest.
#[test]
fn one_different_weight_makes_every_order_positive() {
    for degree in 1..=3 {
        for at in 0..=degree {
            for other in [2.0, 0.5] {
                let mut weights = vec![1.0; degree + 1];
                weights[at] = other;
                let bounds = bezier(degree, &weights).derivative_bounds().unwrap();
                for (k, &bound) in bounds.iter().enumerate().skip(1) {
                    assert!(
                        bound > 0.0,
                        "degree {degree}, weight {at} = {other}, order {k}"
                    );
                }
            }
        }
    }
}

/// Orders above the degree are not there for a polynomial and are there, if
/// small, one ulp away from it: the entries move continuously, with no jump
/// at the point where the curve stops being polynomial.
#[test]
fn a_weight_one_ulp_away_changes_the_bounds_continuously() {
    for degree in 1..=3 {
        let equal = bezier(degree, &vec![1.0; degree + 1])
            .derivative_bounds()
            .unwrap();
        for at in 0..=degree {
            for other in [1.0f64.next_up(), 1.0f64.next_down()] {
                let mut weights = vec![1.0; degree + 1];
                weights[at] = other;
                let near = bezier(degree, &weights).derivative_bounds().unwrap();
                for k in 0..=3 {
                    assert!(
                        (near[k] - equal[k]).abs() <= SLACK * (1.0 + equal[k]),
                        "degree {degree}, weight {at} = {other}, order {k}: {} against {}",
                        near[k],
                        equal[k]
                    );
                    if k > degree {
                        // The jump to a positive value is as small as the
                        // weight's own change.
                        assert!(near[k] > 0.0, "order {k} above degree {degree}");
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------
// Exact values.
// ---------------------------------------------------------------------

/// Degree 1: `(0,0,0)` to `(3,4,12)`; the one hodograph point is
/// `(3,4,12)`, of length 13 (9 + 16 + 144 = 169), and orders 2 and 3 are 0.
///
/// Degree 2: `(0,0,0), (1,2,0), (2,0,1)`: `Q' = 2 (1,2,0), 2 (1,-2,1)`, of
/// squared length 20 and 24; `Q'' = (0,-8,2)` after differencing
/// `(2,4,0)` and `(2,-4,2)`, of squared length 68; order 3 is 0.
///
/// Degree 3: `(0,0,0), (1,2,0), (3,-1,2), (4,1,1)`: `Q'` = `(3,6,0),
/// (6,-9,6), (3,6,-3)`, squared lengths 45, 153 and 54; `Q''` = `2 (3,-15,6)`
/// and `2 (-3,15,-9)`, squared lengths 1080 and 1260; `Q'''` = `(-12,60,-30)`,
/// squared length 4644. (Checked with Python `fractions`.)
#[test]
fn a_polynomial_curve_gets_its_largest_hodograph_point() {
    let want: [[f64; 3]; 3] = [
        [13.0, 0.0, 0.0],
        [24.0f64.sqrt(), 68.0f64.sqrt(), 0.0],
        [153.0f64.sqrt(), 1260.0f64.sqrt(), 4644.0f64.sqrt()],
    ];
    for degree in 1..=3 {
        let bounds = bezier(degree, &vec![1.0; degree + 1])
            .derivative_bounds()
            .unwrap();
        for k in 1..=3 {
            if k > degree {
                assert_eq!(bounds[k], 0.0);
            } else {
                assert_close(bounds[k], want[degree - 1][k - 1], "hodograph");
            }
        }
    }
}

// ---------------------------------------------------------------------
// A C0 join: both one-sided derivatives are under the bound.
// ---------------------------------------------------------------------

/// A curve with an interior knot of multiplicity equal to the degree, so it
/// is C0 there; the polynomial one and a rational one.
fn c0_curves() -> Vec<NurbsCurve> {
    let mut curves = Vec::new();
    for weights in [vec![1.0; 5], vec![1.0, 2.0, 0.7, 1.5, 1.0]] {
        // Degree 2, knot 1 twice: 5 control points.
        curves.push(
            NurbsCurve::new(
                KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0]).unwrap(),
                pts(&[
                    [0.0, 0.0, 0.0],
                    [1.0, 2.0, 0.0],
                    [2.0, -1.0, 1.0],
                    [3.0, 1.0, 2.0],
                    [4.0, 0.0, 0.0],
                ]),
                weights,
            )
            .unwrap(),
        );
    }
    for weights in [vec![1.0; 7], vec![1.0, 3.0, 0.5, 1.0, 2.0, 0.8, 1.0]] {
        // Degree 3, knot 1 three times: 7 control points.
        curves.push(
            NurbsCurve::new(
                KnotVector::new(
                    3,
                    vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0],
                )
                .unwrap(),
                pts(&[
                    [0.0, 0.0, 0.0],
                    [1.0, 2.0, 0.0],
                    [2.0, -1.0, 1.0],
                    [3.0, 1.0, 2.0],
                    [4.0, 0.0, 0.0],
                    [5.0, 3.0, -1.0],
                    [6.0, 1.0, 1.0],
                ]),
                weights,
            )
            .unwrap(),
        );
    }
    curves
}

/// The break is at 1. The value on each side is at most the bound
/// (`<=`, with the rounding slack), at the break from each side, one ulp under
/// it and one ulp over it.
#[test]
fn at_a_c0_join_both_one_sided_derivatives_are_under_the_bound() {
    for curve in c0_curves() {
        let bounds = curve.derivative_bounds().unwrap();
        let mut seen_a_jump = false;
        for side in [Side::Before, Side::After] {
            let d = curve.derivatives_from(1.0, 3, side).unwrap();
            for (k, &bound) in bounds.iter().enumerate().skip(1) {
                let len = d.get(k).unwrap().length();
                assert!(len <= bound * (1.0 + SLACK), "{side:?}, order {k}");
            }
        }
        // The two sides really differ (otherwise the test proves nothing).
        let before = curve.derivatives_from(1.0, 1, Side::Before).unwrap();
        let after = curve.derivatives_from(1.0, 1, Side::After).unwrap();
        let (b, a) = (before.get(1).unwrap(), after.get(1).unwrap());
        if (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() > 1e-9 {
            seen_a_jump = true;
        }
        assert!(
            seen_a_jump,
            "the first derivative does not jump at the knot"
        );
        for t in [1.0f64.next_down(), 1.0f64.next_up()] {
            let d = curve.derivatives(t, 3).unwrap();
            for (k, &bound) in bounds.iter().enumerate().skip(1) {
                let len = d.get(k).unwrap().length();
                assert!(len <= bound * (1.0 + SLACK), "t = {t}, order {k}");
            }
        }
    }
}

// ---------------------------------------------------------------------
// Large coordinates.
// ---------------------------------------------------------------------

fn finite_or_overflow(result: Result<[f64; 4], NurbsError>, what: &str) {
    match result {
        Ok(bounds) => {
            for (k, b) in bounds.iter().enumerate() {
                assert!(b.is_finite() && *b >= 0.0, "{what}: entry {k} is {b}");
            }
        }
        Err(NurbsError::Overflow) => {}
        Err(other) => panic!("{what}: {other:?}"),
    }
}

/// Coordinates of the size `f64::MAX / 4`, of both signs, with equal and
/// unequal weights, in each degree: the result is finite or `Overflow`, never
/// NaN, and never a panic.
#[test]
fn coordinates_near_a_quarter_of_the_largest_float() {
    let big = f64::MAX / 4.0;
    for degree in 1..=3usize {
        let n = degree + 1;
        for size in [big.next_down(), big, big.next_up()] {
            for weights in [vec![1.0; n], (0..n).map(|i| 1.0 + i as f64).collect()] {
                let points: Vec<Point3> = (0..n)
                    .map(|i| {
                        let s = if i % 2 == 0 { size } else { -size };
                        Point3::new(s, -s, if i == 1 { size } else { 0.0 })
                    })
                    .collect();
                let curve = NurbsCurve::new(bezier_knots(degree), points, weights).unwrap();
                finite_or_overflow(
                    curve.derivative_bounds(),
                    &format!("degree {degree}, size {size}"),
                );
            }
        }
    }
}

/// Threshold: the hodograph point of a line from `(-x, 0, 0)` to `(x, 0, 0)`
/// is `2x` long, which is finite while `2x <= f64::MAX`, that is `x <=
/// MAX / 2` (`<=`: the entry may equal `MAX`). Just over it, no `f64` is a
/// bound, so the answer is `Overflow`. At the threshold and just under, either
/// a finite bound (not under `2x`, to the slack) or `Overflow` is acceptable.
#[test]
fn the_bound_of_a_line_at_the_largest_float() {
    let line = |x: f64| {
        NurbsCurve::new(
            bezier_knots(1),
            pts(&[[-x, 0.0, 0.0], [x, 0.0, 0.0]]),
            vec![1.0, 1.0],
        )
        .unwrap()
    };
    let half = f64::MAX / 2.0;
    assert_eq!(
        line(half.next_up()).derivative_bounds(),
        Err(NurbsError::Overflow)
    );
    for x in [half, half.next_down()] {
        match line(x).derivative_bounds() {
            Ok(b) => assert!(b[1] >= 2.0 * x * (1.0 - SLACK) && b[1].is_finite()),
            Err(NurbsError::Overflow) => {}
            Err(other) => panic!("{other:?}"),
        }
    }
}

// ---------------------------------------------------------------------
// Surfaces.
// ---------------------------------------------------------------------

fn surface(
    u_degree: usize,
    v_degree: usize,
    points: Vec<[f64; 3]>,
    weights: Vec<f64>,
) -> NurbsSurface {
    NurbsSurface::new(
        bezier_knots(u_degree),
        bezier_knots(v_degree),
        pts(&points),
        weights,
    )
    .unwrap()
}

/// Bilinear, twisted: `z = u v`. Index `i * nv + j`.
fn bilinear(weights: Vec<f64>) -> NurbsSurface {
    surface(
        1,
        1,
        vec![
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
        weights,
    )
}

/// Degree 1 in `u` and 2 in `v`; the `v` direction bends in the `z` of the
/// second row.
fn mixed(weights: Vec<f64>) -> NurbsSurface {
    let mut points = Vec::new();
    for i in 0..2 {
        for j in 0..3 {
            let z = if i == 1 { [0.0, 1.0, 3.0][j] } else { 0.0 };
            points.push([2.0 * i as f64, j as f64, z]);
        }
    }
    surface(1, 2, points, weights)
}

/// Threshold per direction: entry `(i, j)` is exactly 0 when `i > u_degree`
/// or `j > v_degree` (`>`: the entry at the degree is positive), for equal
/// weights.
#[test]
fn a_polynomial_surface_has_exact_zeros_above_each_degree() {
    for (s, pu, pv) in [
        (bilinear(vec![1.0; 4]), 1, 1),
        (bilinear(vec![4.0; 4]), 1, 1),
        (mixed(vec![1.0; 6]), 1, 2),
    ] {
        let b = s.partial_bounds().unwrap();
        for (i, row) in b.iter().enumerate() {
            for (j, &entry) in row.iter().enumerate() {
                if i > pu || j > pv {
                    assert_eq!(entry, 0.0, "entry ({i}, {j})");
                } else {
                    assert!(entry > 0.0, "entry ({i}, {j})");
                }
            }
        }
    }
}

/// One weight different: all 16 entries are positive, for a larger and for a
/// smaller one, and one ulp away they are within the slack of the
/// polynomial's entries.
#[test]
fn a_surface_with_one_different_weight_has_no_zero_entry() {
    for other in [2.0, 0.5] {
        let mut w = vec![1.0; 4];
        w[3] = other;
        let b = bilinear(w).partial_bounds().unwrap();
        for row in b {
            for entry in row {
                assert!(entry > 0.0);
            }
        }
    }
    let mut w = vec![1.0; 6];
    w[4] = 0.5;
    for row in mixed(w).partial_bounds().unwrap() {
        for entry in row {
            assert!(entry > 0.0);
        }
    }
    let equal = bilinear(vec![1.0; 4]).partial_bounds().unwrap();
    for other in [1.0f64.next_up(), 1.0f64.next_down()] {
        let mut w = vec![1.0; 4];
        w[0] = other;
        let near = bilinear(w).partial_bounds().unwrap();
        for i in 0..4 {
            for j in 0..4 {
                assert!(
                    (near[i][j] - equal[i][j]).abs() <= SLACK * (1.0 + equal[i][j]),
                    "entry ({i}, {j}), weight {other}"
                );
            }
        }
    }
}

/// The entries `(1, 0)`, `(0, 1)` and `(1, 1)` of the bilinear surface are
/// its largest hodograph points: `S_u` has control points `(1, 0, 0)` and
/// `(1, 0, 1)` (norms 1 and sqrt 2), `S_v` has `(0, 1, 0)` and `(0, 1, 1)`
/// (1 and sqrt 2), and `S_uv` is `(0, 0, 1)`, of length 1.
#[test]
fn the_mixed_partial_of_a_bilinear_surface() {
    let b = bilinear(vec![1.0; 4]).partial_bounds().unwrap();
    assert_close(b[1][0], 2.0f64.sqrt(), "S_u");
    assert_close(b[0][1], 2.0f64.sqrt(), "S_v");
    assert_close(b[1][1], 1.0, "S_uv");
}

/// Coordinates near the top of the range on a surface: finite or `Overflow`.
#[test]
fn a_surface_with_coordinates_near_a_quarter_of_the_largest_float() {
    let big = f64::MAX / 4.0;
    for size in [big.next_down(), big, big.next_up()] {
        let s = surface(
            1,
            1,
            vec![
                [size, -size, size],
                [-size, size, 0.0],
                [-size, -size, size],
                [size, size, -size],
            ],
            vec![1.0, 2.0, 3.0, 1.0],
        );
        match s.partial_bounds() {
            Ok(b) => {
                for row in b {
                    for entry in row {
                        assert!(entry.is_finite() && entry >= 0.0, "size {size}");
                    }
                }
            }
            Err(NurbsError::Overflow) => {}
            Err(other) => panic!("{other:?}"),
        }
    }
}

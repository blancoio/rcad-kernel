//! Weights, coordinates and knots near the ends of the range of an `f64`.

use crate::fixtures::{NONE, Random, coords, curve, interior, random_curve};

const INF: f64 = f64::INFINITY;

#[test]
fn equal_weights_of_any_size_give_what_weights_of_1_give() {
    let mut r = Random(0xe0);
    let unit = random_curve(&mut r, 3, true, [1.0, 1.0]);
    let (u, _) = interior(&unit)[0];
    let (expected, got) = unit.remove_knot(u, 2, INF).unwrap();
    assert_eq!(got.removed, 2);
    for w in [5e-324, 0.1, 1e300, f64::MAX] {
        let weights = vec![w; unit.weights().len()];
        let weighted = curve(3, unit.knots().as_slice(), &coords(&unit), &weights);
        let (new, r) = weighted.remove_knot(u, 2, INF).unwrap();
        assert_eq!(r.removed, 2, "{w}");
        assert!((r.bound - got.bound).abs() < 1e-14, "{w}: {r:?} {got:?}");
        assert_eq!(coords(&new), coords(&expected), "{w}");
        assert!(new.weights().iter().all(|&x| x == w), "{w}");
    }
}

#[test]
fn a_power_of_two_on_every_weight_changes_nothing_else() {
    let mut r = Random(0x2a2a);
    let original = random_curve(&mut r, 3, true, [0.8, 1.25]);
    let (u, _) = interior(&original)[0];
    let (base, got) = original.remove_knot(u, 2, INF).unwrap();
    assert_eq!(got.removed, 2);
    for scale in [2f64.powi(-1000), 2f64.powi(-20), 2f64.powi(1000)] {
        let times = |w: &[f64]| w.iter().map(|w| w * scale).collect::<Vec<_>>();
        let knots = original.knots().as_slice();
        let scaled = curve(3, knots, &coords(&original), &times(original.weights()));
        let (new, r) = scaled.remove_knot(u, 2, INF).unwrap();
        assert_eq!(r, got, "{scale}");
        assert_eq!(coords(&new), coords(&base), "{scale}");
        assert_eq!(new.weights(), times(base.weights()), "{scale}");
    }
}

// Weighted points of 1e600 and 1e-600 are met on the way.
#[test]
fn large_and_small_points_and_weights_go_together() {
    let mut r = Random(0xb16);
    let original = random_curve(&mut r, 3, true, [0.8, 1.25]);
    let (u, _) = interior(&original)[0];
    let (base, got) = original.remove_knot(u, 2, INF).unwrap();
    for (size, weight) in [(1000, 1000), (-900, -1000), (1000, -1000)] {
        let (size, weight) = (2f64.powi(size), 2f64.powi(weight));
        let points: Vec<_> = coords(&original)
            .iter()
            .map(|p| p.map(|x| x * size))
            .collect();
        let weights: Vec<_> = original.weights().iter().map(|w| w * weight).collect();
        let scaled = curve(3, original.knots().as_slice(), &points, &weights);
        let (new, r) = scaled.remove_knot(u, 2, INF).unwrap();
        assert_eq!((r.removed, r.bound), (2, got.bound * size));
        let expected: Vec<_> = coords(&base).iter().map(|p| p.map(|x| x * size)).collect();
        assert_eq!(coords(&new), expected);
    }
}

// Knots that are whole multiples of the smallest number, so their ratios are
// those of whole numbers.
#[test]
fn a_tiny_domain_gives_the_same_points() {
    let knots = [0.0, 0.0, 0.0, 0.0, 3.0, 5.0, 5.0, 9.0, 9.0, 9.0, 9.0];
    let mut r = Random(0x717);
    let points: Vec<_> = (0..7)
        .map(|_| [(); 3].map(|()| r.between(-1.0, 1.0)))
        .collect();
    let weights = [1.0, 1.1, 0.9, 1.2, 1.0, 0.9, 1.1];
    let (base, got) = curve(3, &knots, &points, &weights)
        .remove_knot(5.0, 2, INF)
        .unwrap();
    assert_eq!(got.removed, 2);
    let tiny = knots.map(|k| k * 5e-324);
    let (new, r) = curve(3, &tiny, &points, &weights)
        .remove_knot(5.0 * 5e-324, 2, INF)
        .unwrap();
    assert_eq!(r, got);
    assert_eq!(
        (coords(&new), new.weights()),
        (coords(&base), base.weights())
    );
}

// One weight far from the others: where it is, the curve is all but at its
// point. A knot inserted there comes out again.
#[test]
fn weights_far_apart_come_back() {
    let points = [
        [0.0, 0.0, 0.0],
        [1.0, 2.0, 0.0],
        [3.0, -1.0, 1.0],
        [4.0, 0.0, 0.0],
    ];
    let knots = [0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0];
    for far in [1e-12, 1e12] {
        for at in 0..4 {
            let mut weights = [1.0; 4];
            weights[at] = far;
            let original = curve(2, &knots, &points, &weights);
            let inserted = original.insert_knot(0.5, 1).unwrap();
            let (new, r) = inserted.remove_knot(0.5, 1, INF).unwrap();
            assert_eq!(r.removed, 1, "{far} at {at}");
            assert_eq!(new.knots(), original.knots());
            let moved = crate::fixtures::change(&inserted, &new);
            assert!(moved <= r.bound, "{far} at {at}: {moved} {r:?}");
        }
    }
}

#[test]
fn a_change_too_large_for_an_f64_is_not_made() {
    let corner = |points: [[f64; 3]; 3]| curve(1, &[0.0, 0.0, 1.0, 2.0, 2.0], &points, &[1.0; 3]);
    // The corner is 1e308 from the middle of the others, which are 2e308
    // apart. Squares and that difference would overflow.
    let near = corner([[-1e308, 0.0, 0.0], [1e308, 0.0, 0.0], [1e308, 0.0, 0.0]]);
    let (new, r) = near.remove_knot(1.0, 1, INF).unwrap();
    assert_eq!(r.removed, 1);
    assert!((1e308..1.000_001e308).contains(&r.bound), "{}", r.bound);
    assert_eq!(coords(&new), [[-1e308, 0.0, 0.0], [1e308, 0.0, 0.0]]);
    // The corner is 2.4e308 from the middle of the others.
    let far = corner([[0.0; 3], [1.7e308, 1.7e308, 0.0], [0.0; 3]]);
    let (same, r) = far.remove_knot(1.0, 1, INF).unwrap();
    assert_eq!((same, r), (far, NONE));
}

// Rounding is not smaller than the smallest number, and the bound says so.
#[test]
fn a_limit_of_zero_removes_nothing_however_small_the_curve() {
    for x in [0.0, 5e-324, 1e-310] {
        let original = curve(
            1,
            &[0.0, 0.0, 1.0, 2.0, 2.0],
            &[[x, 0.0, 0.0]; 3],
            &[1.0; 3],
        );
        let (same, r) = original.remove_knot(1.0, 1, 0.0).unwrap();
        assert_eq!((same, r), (original.clone(), NONE), "{x}");
        let (_, r) = original.remove_knot(1.0, 1, 1e-300).unwrap();
        assert_eq!(r.removed, 1, "{x}");
        assert!(r.bound > 0.0);
    }
}

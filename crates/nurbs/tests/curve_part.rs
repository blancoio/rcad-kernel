//! `Curve::part` and `Curve2::part` on splines: the same curve at the same
//! parameters. A range equal to the domain inserts no knot, so it matches the
//! original bit for bit; inside, the oracle is the original at equal
//! parameters to within rounding.

use geometry::{Curve, Curve2, GeometryError, ParameterRange, Point2, Point3};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2};

/// The rounding allowed between two ways to the same point, for a curve of
/// unit size, as in `split_restrict`.
const POINT: f64 = 1e-13;

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

fn tol() -> Tolerance {
    Tolerance::default()
}

const KNOTS: [f64; 10] = [0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 4.0, 4.0, 4.0, 4.0];

fn curve() -> NurbsCurve {
    let points = [
        [0.0, 0.0, 0.0],
        [1.0, 2.0, 0.5],
        [2.0, -1.0, 1.0],
        [3.5, 1.0, -0.5],
        [4.0, 0.0, 2.0],
        [5.0, 2.0, 1.0],
    ];
    NurbsCurve::new(
        KnotVector::new(3, KNOTS.to_vec()).unwrap(),
        points
            .iter()
            .map(|&[x, y, z]| Point3::new(x, y, z))
            .collect(),
        vec![1.0, 2.0, 0.5, 1.5, 1.0, 3.0],
    )
    .unwrap()
}

fn curve2() -> NurbsCurve2 {
    let points = [
        [0.0, 0.0],
        [1.0, 2.0],
        [2.0, -1.0],
        [3.5, 1.0],
        [4.0, 0.0],
        [5.0, 2.0],
    ];
    NurbsCurve2::new(
        KnotVector::new(3, KNOTS.to_vec()).unwrap(),
        points.iter().map(|&[u, v]| Point2::new(u, v)).collect(),
        vec![1.0, 2.0, 0.5, 1.5, 1.0, 3.0],
    )
    .unwrap()
}

fn samples(r: ParameterRange) -> Vec<f64> {
    let mut u: Vec<f64> = (0..33)
        .map(|i| r.start() + r.length() * i as f64 / 32.0)
        .collect();
    u[0] = r.start();
    u[32] = r.end();
    u
}

fn assert_near(a: Point3, b: Point3, at: f64) {
    assert!((a - b).length() < POINT, "at {at}: {a:?} vs {b:?}");
}

#[test]
fn a_range_equal_to_the_domain_matches_bit_for_bit() {
    let c = curve();
    let part = c.part(c.domain(), tol()).unwrap();
    assert_eq!(part.domain(), c.domain());
    for u in samples(c.domain()) {
        assert_eq!(part.evaluate(u), c.evaluate(u), "at {u}");
        assert_eq!(part.derivatives(u, 2), c.derivatives(u, 2), "at {u}");
    }
    let c2 = curve2();
    let part2 = c2.part(c2.domain()).unwrap();
    for t in samples(c2.domain()) {
        assert_eq!(part2.evaluate(t), c2.evaluate(t), "at {t}");
    }
}

#[test]
fn parts_agree_with_the_original_across_and_between_knots() {
    let c = curve();
    for r in [
        range(0.0, 1.0),
        range(1.0, 2.5),
        range(0.5, 3.0),
        range(2.5, 4.0),
        range(1.25, 1.75),
    ] {
        let part = c.part(r, tol()).unwrap();
        assert_eq!(part.domain(), r);
        for u in samples(r) {
            assert_near(part.evaluate(u).unwrap(), c.evaluate(u).unwrap(), u);
        }
        assert_eq!(part.evaluate(r.start()), c.evaluate(r.start()));
    }
}

#[test]
fn a_pcurve_part_agrees_with_the_original() {
    let c = curve2();
    for r in [range(0.0, 1.0), range(0.5, 3.0), range(2.5, 4.0)] {
        let part = c.part(r).unwrap();
        assert_eq!(part.domain(), r);
        for t in samples(r) {
            let (a, b) = (part.evaluate(t).unwrap(), c.evaluate(t).unwrap());
            assert!(
                (a.u - b.u).abs() < POINT && (a.v - b.v).abs() < POINT,
                "at {t}"
            );
        }
    }
}

#[test]
fn an_end_one_ulp_outside_the_domain_is_an_error_naming_that_end() {
    let (c, c2) = (curve(), curve2());
    let d = c.domain();
    let below = d.start().next_down();
    let above = d.end().next_up();
    assert_eq!(
        c.part(range(below, 1.0), tol()).err(),
        Some(GeometryError::ParameterOutOfDomain {
            parameter: below,
            domain: d
        })
    );
    assert_eq!(
        c.part(range(1.0, above), tol()).err(),
        Some(GeometryError::ParameterOutOfDomain {
            parameter: above,
            domain: d
        })
    );
    assert_eq!(
        c2.part(range(below, 1.0)).err(),
        Some(GeometryError::ParameterOutOfDomain {
            parameter: below,
            domain: d
        })
    );
    assert_eq!(
        c2.part(range(1.0, above)).err(),
        Some(GeometryError::ParameterOutOfDomain {
            parameter: above,
            domain: d
        })
    );
}

// Lengths are measured in mm, so only the 3D curve has a tolerance to meet.
// A straight spline along x with unit speed has arc length equal to the
// parameter length.
#[test]
fn a_length_of_exactly_the_tolerance_is_accepted_and_just_under_is_not() {
    let t = tol().linear();
    let line = NurbsCurve::new(
        KnotVector::new(1, vec![0.0, 0.0, 10.0, 10.0]).unwrap(),
        vec![Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0)],
        vec![1.0, 1.0],
    )
    .unwrap();
    assert!(line.part(range(0.0, t), tol()).is_ok());
    assert!(line.part(range(0.0, t.next_up()), tol()).is_ok());
    let under = t.next_down();
    assert_eq!(
        line.part(range(0.0, under), tol()).err(),
        Some(GeometryError::ExtentBelowTolerance { extent: under })
    );
}

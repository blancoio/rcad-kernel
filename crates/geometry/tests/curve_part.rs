//! `Curve::part` and `Curve2::part`: the same curve over a smaller range, at
//! the same parameters. The oracle is the original curve at equal parameters,
//! bit for bit, since no analytic curve inserts a knot.

use geometry::{
    Circle, Circle2, Curve, Curve2, Ellipse, Ellipse2, Frame, GeometryError, Line, Line2,
    ParameterRange, Point2, Point3, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::f64::consts::{PI, TAU};

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

fn tol() -> Tolerance {
    Tolerance::default()
}

fn frame() -> Frame {
    Frame::new(
        Point3::new(10.0, -20.0, 30.0),
        Vector3::new(1.0, 2.0, 3.0),
        Vector3::new(1.0, 0.0, 0.0),
        tol(),
    )
    .unwrap()
}

fn line() -> Line {
    Line::new(
        Point3::new(1.0, 2.0, 3.0),
        Vector3::new(1.0, -2.0, 0.5),
        range(-3.0, 7.0),
        tol(),
    )
    .unwrap()
}

fn circle(domain: ParameterRange, radius: f64) -> Circle {
    Circle::new(frame(), radius, domain, tol()).unwrap()
}

fn ellipse(domain: ParameterRange, x: f64, y: f64) -> Ellipse {
    Ellipse::new(frame(), x, y, domain, tol()).unwrap()
}

fn line2() -> Line2 {
    Line2::new(
        Point2::new(1.0, 2.0),
        Vector2::new(0.5, -3.0),
        range(-3.0, 7.0),
    )
    .unwrap()
}

fn circle2(domain: ParameterRange) -> Circle2 {
    Circle2::new(
        Point2::new(1.0, 2.0),
        Vector2::new(3.0, 1.0),
        Winding::CounterClockwise,
        domain,
    )
    .unwrap()
}

fn ellipse2(domain: ParameterRange) -> Ellipse2 {
    Ellipse2::new(
        Point2::new(1.0, 2.0),
        Vector2::new(3.0, 0.0),
        Vector2::new(0.0, 1.5),
        domain,
        tol(),
    )
    .unwrap()
}

/// Thirty-three parameters from `start` to `end`, both ends exact.
fn samples(r: ParameterRange) -> Vec<f64> {
    let mut u: Vec<f64> = (0..33)
        .map(|i| r.start() + r.length() * i as f64 / 32.0)
        .collect();
    u[0] = r.start();
    u[32] = r.end();
    u
}

fn assert_same_curve(whole: &dyn Curve, r: ParameterRange) {
    let part = whole.part(r, tol()).unwrap();
    assert_eq!(part.domain(), r);
    for u in samples(r) {
        assert_eq!(part.evaluate(u), whole.evaluate(u), "at {u}");
        assert_eq!(part.derivatives(u, 2), whole.derivatives(u, 2), "at {u}");
    }
}

fn assert_same_curve2(whole: &dyn Curve2, r: ParameterRange) {
    let part = whole.part(r).unwrap();
    assert_eq!(part.domain(), r);
    for t in samples(r) {
        assert_eq!(part.evaluate(t), whole.evaluate(t), "at {t}");
        assert_eq!(part.derivatives(t, 2), whole.derivatives(t, 2), "at {t}");
    }
}

fn one_ulp_below(x: f64) -> f64 {
    x.next_down()
}

fn one_ulp_above(x: f64) -> f64 {
    x.next_up()
}

#[test]
fn a_range_inside_gives_the_same_points() {
    assert_same_curve(&line(), range(-1.5, 4.25));
    assert_same_curve(&circle(range(-1.0, 5.0), 2.5), range(0.25, 3.0));
    assert_same_curve(&ellipse(range(-1.0, 5.0), 3.0, 1.5), range(0.25, 3.0));
    assert_same_curve2(&line2(), range(-1.5, 4.25));
    assert_same_curve2(&circle2(range(-1.0, 5.0)), range(0.25, 3.0));
    assert_same_curve2(&ellipse2(range(-1.0, 5.0)), range(0.25, 3.0));
}

#[test]
fn a_range_equal_to_the_domain_is_the_whole_curve() {
    let (l, c, e) = (
        line(),
        circle(range(-1.0, 5.0), 2.5),
        ellipse(range(0.0, TAU), 3.0, 1.5),
    );
    assert_same_curve(&l, l.domain());
    assert_same_curve(&c, c.domain());
    assert_same_curve(&e, e.domain());
    let (l2, c2, e2) = (
        line2(),
        circle2(range(-1.0, 5.0)),
        ellipse2(range(0.0, TAU)),
    );
    assert_same_curve2(&l2, l2.domain());
    assert_same_curve2(&c2, c2.domain());
    assert_same_curve2(&e2, e2.domain());
}

#[test]
fn a_range_sharing_one_end_with_the_domain_is_accepted() {
    let c = circle(range(-1.0, 5.0), 2.5);
    assert_same_curve(&c, range(-1.0, 0.0));
    assert_same_curve(&c, range(0.0, 5.0));
    let l2 = line2();
    assert_same_curve2(&l2, range(-3.0, 0.0));
    assert_same_curve2(&l2, range(0.0, 7.0));
}

#[test]
fn an_end_one_ulp_outside_the_domain_is_an_error_naming_that_end() {
    let curves: Vec<Box<dyn Curve>> = vec![
        Box::new(line()),
        Box::new(circle(range(-1.0, 5.0), 2.5)),
        Box::new(ellipse(range(-1.0, 5.0), 3.0, 1.5)),
    ];
    for c in &curves {
        let d = c.domain();
        let below = one_ulp_below(d.start());
        assert_eq!(
            c.part(range(below, d.start() + 1.0), tol()).err(),
            Some(GeometryError::ParameterOutOfDomain {
                parameter: below,
                domain: d
            })
        );
        let above = one_ulp_above(d.end());
        assert_eq!(
            c.part(range(d.end() - 1.0, above), tol()).err(),
            Some(GeometryError::ParameterOutOfDomain {
                parameter: above,
                domain: d
            })
        );
    }
}

#[test]
fn an_end_one_ulp_outside_a_pcurve_domain_is_an_error_naming_that_end() {
    let curves: Vec<Box<dyn Curve2>> = vec![
        Box::new(line2()),
        Box::new(circle2(range(-1.0, 5.0))),
        Box::new(ellipse2(range(-1.0, 5.0))),
    ];
    for c in &curves {
        let d = c.domain();
        let below = one_ulp_below(d.start());
        assert_eq!(
            c.part(range(below, d.start() + 1.0)).err(),
            Some(GeometryError::ParameterOutOfDomain {
                parameter: below,
                domain: d
            })
        );
        let above = one_ulp_above(d.end());
        assert_eq!(
            c.part(range(d.end() - 1.0, above)).err(),
            Some(GeometryError::ParameterOutOfDomain {
                parameter: above,
                domain: d
            })
        );
    }
}

#[test]
fn a_range_far_outside_the_domain_is_an_error() {
    let c = circle(range(0.0, 1.0), 2.5);
    assert!(matches!(
        c.part(range(2.0, 3.0), tol()),
        Err(GeometryError::ParameterOutOfDomain { parameter, .. }) if parameter == 2.0
    ));
}

// A `ParameterRange` is never reversed or empty, so `part` cannot be handed
// one: the error comes earlier, when the range is built.
#[test]
fn a_reversed_or_empty_range_cannot_be_built() {
    for (start, end) in [(2.0, 1.0), (1.0, 1.0)] {
        assert_eq!(
            ParameterRange::new(start, end),
            Err(GeometryError::InvalidParameterRange { start, end })
        );
    }
}

// Line and unit circle: the arc length is the parameter length, exactly.
#[test]
fn a_length_of_exactly_the_tolerance_is_accepted_and_just_under_is_not() {
    let t = tol().linear();
    let l = Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(0.0, 10.0),
        tol(),
    )
    .unwrap();
    let c = circle(range(0.0, TAU), 1.0);
    let e = ellipse(range(0.0, TAU), 1.0, 1.0);
    let curves: [&dyn Curve; 3] = [&l, &c, &e];
    for curve in curves {
        let at = curve.part(range(0.0, t), tol()).unwrap();
        assert_eq!(at.domain(), range(0.0, t));
        let over = one_ulp_above(t);
        assert_eq!(
            curve.part(range(0.0, over), tol()).unwrap().domain(),
            range(0.0, over)
        );
        let under = one_ulp_below(t);
        assert_eq!(
            curve.part(range(0.0, under), tol()).err(),
            Some(GeometryError::ExtentBelowTolerance { extent: under })
        );
    }
}

#[test]
fn a_length_of_exactly_the_tolerance_in_the_middle_of_the_domain() {
    let t = tol().linear();
    let l = Line::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        range(0.0, 10.0),
        tol(),
    )
    .unwrap();
    assert!(l.part(range(2.0, 2.0 + t), tol()).is_ok());
    assert!(matches!(
        l.part(range(2.0, one_ulp_below(2.0 + t)), tol()),
        Err(GeometryError::ExtentBelowTolerance { .. })
    ));
}

// The seam of a full turn is where the parameter wraps, 0 and 2π.
#[test]
fn parts_of_a_full_circle_meet_at_the_seam_and_close() {
    let c = circle(range(0.0, TAU), 2.5);
    let first = c.part(range(0.0, PI), tol()).unwrap();
    let second = c.part(range(PI, TAU), tol()).unwrap();
    assert_eq!(first.evaluate(PI), second.evaluate(PI));
    assert_eq!(first.evaluate(0.0), c.evaluate(0.0));
    assert_eq!(second.evaluate(TAU), c.evaluate(TAU));
    let gap = first.evaluate(0.0).unwrap() - second.evaluate(TAU).unwrap();
    assert!(tol().is_zero(gap.length()));
    assert_same_curve(&c, range(TAU - 1.0, TAU));
    assert_same_curve(&c, range(0.0, 1.0));
    assert_same_curve(&c, c.domain());
}

#[test]
fn a_circle_whose_domain_straddles_the_seam_keeps_its_parameters() {
    let c = circle(range(-PI, PI), 2.5);
    assert_same_curve(&c, range(-1.0, 1.0));
    assert_same_curve(&c, range(-PI, 0.0));
    assert_same_curve(&c, range(0.0, PI));
    let part = c.part(range(-1.0, 1.0), tol()).unwrap();
    assert_eq!(part.evaluate(-1.0), c.evaluate(-1.0));
    assert_eq!(part.evaluate(0.0), c.evaluate(0.0));
    assert!(part.evaluate(1.0 + 1e-9).is_err());
    assert!(part.evaluate(-1.0 - 1e-9).is_err());
}

#[test]
fn a_part_is_evaluated_only_inside_its_own_range() {
    let l = line();
    let part = l.part(range(0.0, 2.0), tol()).unwrap();
    assert!(part.evaluate(0.0).is_ok() && part.evaluate(2.0).is_ok());
    assert_eq!(
        part.evaluate(one_ulp_above(2.0)),
        Err(GeometryError::ParameterOutOfDomain {
            parameter: one_ulp_above(2.0),
            domain: range(0.0, 2.0)
        })
    );
    assert!(part.evaluate(one_ulp_below(0.0)).is_err());
}

#[test]
fn a_part_of_a_part_is_a_part_of_the_original() {
    let c = ellipse(range(-1.0, 5.0), 3.0, 1.5);
    let twice = c
        .part(range(0.0, 4.0), tol())
        .unwrap()
        .part(range(1.0, 2.0), tol())
        .unwrap();
    assert_eq!(twice.domain(), range(1.0, 2.0));
    for u in samples(range(1.0, 2.0)) {
        assert_eq!(twice.evaluate(u), c.evaluate(u));
    }
}

#[test]
fn a_pcurve_part_of_a_full_circle_closes_across_the_seam() {
    let c = circle2(range(0.0, TAU));
    let first = c.part(range(0.0, PI)).unwrap();
    let second = c.part(range(PI, TAU)).unwrap();
    assert_eq!(first.evaluate(PI), second.evaluate(PI));
    assert_eq!(first.evaluate(0.0), c.evaluate(0.0));
    assert_eq!(second.evaluate(TAU), c.evaluate(TAU));
    assert_same_curve2(&c, range(TAU - 1.0, TAU));
}

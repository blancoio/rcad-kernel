//! Checks of the documented `Curve` and `Surface` contracts, run against
//! trait objects because that is how topology will hold them.

use geometry::{BoundingBox, Curve, GeometryError, ParameterRange, Point3, Surface, Vector3};
use std::fmt::Debug;

/// Finite-difference step, and an error bound above its `h^2` truncation and
/// `eps / h` rounding error for shapes up to ~1000 mm.
const H: f64 = 1e-5;
const FD_ERROR: f64 = 1e-6;

/// Slack for quantities that should agree up to rounding at that size.
pub const ROUNDING: f64 = 1e-12;

pub fn assert_near(actual: Vector3, expected: Vector3, error: f64, what: &str) {
    assert!(
        (actual - expected).length() <= error,
        "{what}: {actual:?} vs {expected:?}"
    );
}

pub fn assert_points_near(actual: Point3, expected: Point3, what: &str) {
    assert!(
        (actual - expected).length() <= ROUNDING,
        "{what}: {actual:?} vs {expected:?}"
    );
}

fn at(range: ParameterRange, fraction: f64) -> f64 {
    range.start() + (range.end() - range.start()) * fraction
}

/// Both ends exactly, their neighbouring floats, and points between.
fn samples(range: ParameterRange) -> Vec<f64> {
    let mut s: Vec<f64> = (0..32).map(|i| at(range, f64::from(i) / 32.0)).collect();
    s.extend([
        range.start().next_up(),
        range.end().next_down(),
        range.end(),
    ]);
    s
}

/// Just outside, and a whole domain length outside: where a periodic shape
/// that wrapped its parameter instead of rejecting it would succeed.
fn outside(range: ParameterRange) -> [f64; 7] {
    [
        range.start().next_down(),
        range.end().next_up(),
        range.start() - range.length(),
        range.end() + range.length(),
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NAN,
    ]
}

/// Second-order finite difference of `f` at `x`, one-sided where a central
/// one would leave `range`.
fn slope(f: impl Fn(f64) -> Vector3, range: ParameterRange, x: f64) -> Vector3 {
    let h = H.min(range.length() / 4.0);
    let one_sided = |h: f64| (f(x + h) * 4.0 - f(x) * 3.0 - f(x + h * 2.0)) * (0.5 / h);
    if x - h < range.start() {
        one_sided(h)
    } else if x + h > range.end() {
        one_sided(-h)
    } else {
        (f(x + h) - f(x - h)) * (0.5 / h)
    }
}

fn from_origin(p: Point3) -> Vector3 {
    p - Point3::new(0.0, 0.0, 0.0)
}

fn assert_out_of_domain<T: Debug>(
    result: Result<T, GeometryError>,
    outside: f64,
    expected_domain: ParameterRange,
) {
    match result {
        // Bits, so that NaN equals itself.
        Err(GeometryError::ParameterOutOfDomain { parameter, domain })
            if parameter.to_bits() == outside.to_bits() && domain == expected_domain => {}
        other => panic!("{outside} is outside {expected_domain:?}, got {other:?}"),
    }
}

/// An absurd order, such as a negative number cast by an FFI caller, must be
/// an error and not an attempt to allocate that many derivatives.
fn assert_rejects_absurd_order<T: Debug>(result: Result<T, GeometryError>) {
    match result {
        Err(GeometryError::UnsupportedDerivativeOrder {
            requested: usize::MAX,
            ..
        }) => {}
        other => panic!("order usize::MAX gave {other:?}"),
    }
}

/// The box must hold every sample, and each side must be reached to within
/// `looseness` by some sample. Samples can miss an extremum of a curved
/// shape, so those must also pin exact boxes in their own tests.
fn check_box(b: BoundingBox, points: &[Point3], looseness: f64) {
    let pad = Vector3::new(ROUNDING, ROUNDING, ROUNDING);
    let padded = BoundingBox::from_corners(b.min() - pad, b.max() + pad).unwrap();
    for p in points {
        assert!(padded.contains(*p), "{p:?} outside {b:?}");
    }
    for axis in [|p: Point3| p.x, |p: Point3| p.y, |p: Point3| p.z] {
        let lo = points.iter().map(|p| axis(*p)).fold(f64::MAX, f64::min);
        let hi = points.iter().map(|p| axis(*p)).fold(f64::MIN, f64::max);
        assert!(lo - axis(b.min()) <= looseness, "loose min: {b:?}");
        assert!(axis(b.max()) - hi <= looseness, "loose max: {b:?}");
    }
}

/// Checks `c` with derivatives up to `max_order`, each against a finite
/// difference of the order below.
pub fn check_curve(c: &dyn Curve, max_order: usize, box_looseness: f64) {
    assert!(max_order >= 2, "the contract requires order 2");
    let domain = c.domain();
    let value = |u: f64, k: usize| {
        let d = c.derivatives(u, max_order).unwrap();
        if k == 0 {
            from_origin(d.point())
        } else {
            d.get(k).unwrap()
        }
    };

    let mut points = Vec::new();
    for u in samples(domain) {
        let p = c.evaluate(u).unwrap();
        points.push(p);
        for order in 0..=max_order {
            let d = c.derivatives(u, order).unwrap();
            assert_eq!(d.point(), p, "order {order} at {u}");
            for k in 1..=order {
                let what = format!("C^({k}) of order {order} at {u}");
                let actual = d.get(k).expect(&what);
                let expected = slope(|u| value(u, k - 1), domain, u);
                assert_near(actual, expected, FD_ERROR, &what);
            }
        }
    }
    check_box(c.bounding_box().unwrap(), &points, box_looseness);

    assert_rejects_absurd_order(c.derivatives(domain.start(), usize::MAX));
    for u in outside(domain) {
        assert_out_of_domain(c.evaluate(u), u, domain);
        for order in 0..=max_order {
            assert_out_of_domain(c.derivatives(u, order), u, domain);
        }
    }
}

/// As [`check_curve`], also checking every mixed partial from both
/// directions and the normal against `S_u × S_v`.
pub fn check_surface(s: &dyn Surface, max_order: usize, box_looseness: f64) {
    assert!(max_order >= 2, "the contract requires order 2");
    let (u_domain, v_domain) = (s.u_domain(), s.v_domain());
    let value = |u: f64, v: f64, i: usize, j: usize| {
        let d = s.derivatives(u, v, max_order).unwrap();
        if i + j == 0 {
            from_origin(d.point())
        } else {
            d.get(i, j).unwrap()
        }
    };

    let mut points = Vec::new();
    for u in samples(u_domain) {
        for v in samples(v_domain) {
            let p = s.evaluate(u, v).unwrap();
            points.push(p);
            for order in 0..=max_order {
                let d = s.derivatives(u, v, order).unwrap();
                assert_eq!(d.point(), p, "order {order} at ({u}, {v})");
                for (i, j) in (0..=order).flat_map(|i| (0..=order - i).map(move |j| (i, j))) {
                    let what = format!("S^({i}, {j}) of order {order} at ({u}, {v})");
                    if i > 0 {
                        let expected = slope(|u| value(u, v, i - 1, j), u_domain, u);
                        assert_near(d.get(i, j).expect(&what), expected, FD_ERROR, &what);
                    }
                    if j > 0 {
                        let expected = slope(|v| value(u, v, i, j - 1), v_domain, v);
                        assert_near(d.get(i, j).expect(&what), expected, FD_ERROR, &what);
                    }
                }
            }
            check_normal(s, u, v);
        }
    }
    check_box(s.bounding_box().unwrap(), &points, box_looseness);

    assert_rejects_absurd_order(s.derivatives(u_domain.start(), v_domain.start(), usize::MAX));
    let check_outside = |u: f64, v: f64, bad: f64, domain: ParameterRange| {
        assert_out_of_domain(s.evaluate(u, v), bad, domain);
        assert_out_of_domain(s.normal(u, v), bad, domain);
        for order in 0..=max_order {
            assert_out_of_domain(s.derivatives(u, v, order), bad, domain);
        }
    };
    for fraction in [0.0, 0.5, 1.0] {
        for u in outside(u_domain) {
            check_outside(u, at(v_domain, fraction), u, u_domain);
        }
        for v in outside(v_domain) {
            check_outside(at(u_domain, fraction), v, v, v_domain);
        }
    }
}

/// The normal must be along `S_u × S_v`, and undefined where that is zero.
/// Where it is only within rounding of zero, either answer is accepted.
fn check_normal(s: &dyn Surface, u: f64, v: f64) {
    let d = s.derivatives(u, v, 1).unwrap();
    let cross = d.get(1, 0).unwrap().cross(d.get(0, 1).unwrap());
    let normal = s.normal(u, v);
    let undefined = Err(GeometryError::UndefinedNormal { u, v });
    if cross == Vector3::ZERO {
        assert_eq!(normal, undefined);
    } else if cross.length() <= ROUNDING {
        assert!(normal.is_ok() || normal == undefined, "{normal:?}");
    } else {
        let expected = cross * (1.0 / cross.length());
        let what = format!("normal at ({u}, {v})");
        assert_near(normal.expect(&what), expected, ROUNDING, &what);
    }
}

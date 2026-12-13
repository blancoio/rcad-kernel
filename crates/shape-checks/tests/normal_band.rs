//! The band that lets a surface say "undefined" near a collapsed boundary,
//! and what it does not forgive.
//!
//! Tests `check_surface_with_band` and `surface_fault_with_band` (names
//! provisional, owner question 6). Spec section 2.5: a sample where
//! `ROUNDING < |S_u x S_v|` and `normal` is `UndefinedNormal` is waived
//! exactly when `|S_u x S_v| <= band * max(|S_u|, |S_v|)` (`<=`).
//!
//! The surface is flat: `S(u, v) = (a u, b v, 0)` on `[0, 1] x [0, 1]`, with
//! `a, b >= 0`. Then `S_u = (a, 0, 0)`, `S_v = (0, b, 0)`, every second
//! partial is zero, and `S_u x S_v = (0, 0, a b)` everywhere. The lengths
//! below are exact in `f64` because each case is a power of two or a small
//! whole number (the square root of an exact square is exact), so the band
//! at which the waiver starts is known to the last bit:
//!
//! | a        | b        | cross | max(a, b) | band = cross / max |
//! |----------|----------|-------|-----------|--------------------|
//! | 1        | 2^-20    | 2^-20 | 1         | 2^-20              |
//! | 2^-20    | 4        | 2^-18 | 4         | 2^-20  (S_v larger)|
//! | 4        | 2^-20    | 2^-18 | 4         | 2^-20  (S_u larger)|
//! | 3        | 4        | 12    | 4         | 3                  |
//!
//! 2^-20 = 9.5367431640625e-7, above `ROUNDING` = 1e-12.

use geometry::{
    BoundingBox, Cone, Cylinder, Frame, GeometryError, ParameterRange, Point3, Surface,
    SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use shape_checks::{
    ROUNDING, check_surface, check_surface_with_band, surface_fault, surface_fault_with_band,
};
use std::any::Any;

/// 2^-20, exactly.
const SMALL: f64 = 1.0 / 1_048_576.0;

/// How the surface answers for `normal`, after the domain checks.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Normal {
    /// `UndefinedNormal` everywhere.
    Undefined,
    /// `(0, 0, 1)`, which is `S_u x S_v / |S_u x S_v|` when `a b > 0`.
    Right,
    /// `(0, 0, -1)`: along the axis but pointing the wrong way.
    Flipped,
    /// `(1, 0, 0)`: in the surface's own plane.
    Sideways,
}

struct Flat {
    a: f64,
    b: f64,
    normal: Normal,
}

fn flat(a: f64, b: f64, normal: Normal) -> Flat {
    Flat { a, b, normal }
}

impl Surface for Flat {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn u_domain(&self) -> ParameterRange {
        ParameterRange::new(0.0, 1.0).unwrap()
    }

    fn v_domain(&self) -> ParameterRange {
        ParameterRange::new(0.0, 1.0).unwrap()
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.u_domain().check(u)?;
        self.v_domain().check(v)?;
        Ok(Point3::new(self.a * u, self.b * v, 0.0))
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        let point = self.evaluate(u, v)?;
        SurfaceDerivatives::from_fn(point, order, |i, j| match (i, j) {
            (1, 0) => Vector3::new(self.a, 0.0, 0.0),
            (0, 1) => Vector3::new(0.0, self.b, 0.0),
            _ => Vector3::ZERO,
        })
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.evaluate(u, v)?;
        match self.normal {
            Normal::Undefined => Err(GeometryError::UndefinedNormal { u, v }),
            Normal::Right => Ok(Vector3::new(0.0, 0.0, 1.0)),
            Normal::Flipped => Ok(Vector3::new(0.0, 0.0, -1.0)),
            Normal::Sideways => Ok(Vector3::new(1.0, 0.0, 0.0)),
        }
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        BoundingBox::from_corners(Point3::new(0.0, 0.0, 0.0), Point3::new(self.a, self.b, 0.0))
    }
}

const LOOSE: f64 = 1e-9;

fn plain(s: &Flat) -> Option<String> {
    surface_fault(s, 3, LOOSE)
}

fn banded(s: &Flat, band: f64) -> Option<String> {
    surface_fault_with_band(s, 3, LOOSE, band)
}

fn is_normal_fault(fault: &Option<String>) -> bool {
    fault.as_ref().is_some_and(|f| f.contains("normal"))
}

/// The cases the band's edge is tested on: `(a, b, band at which the waiver
/// starts)`. See the table in the module documentation.
const EDGES: [(f64, f64, f64); 4] = [
    (1.0, SMALL, SMALL),
    (SMALL, 4.0, SMALL),
    (4.0, SMALL, SMALL),
    (3.0, 4.0, 3.0),
];

// The surface itself is sound, so only `normal` is under test.

#[test]
fn the_throwaway_surface_has_the_cross_product_the_table_says() {
    for (a, b, band) in EDGES {
        let s = flat(a, b, Normal::Right);
        let d = s.derivatives(0.5, 0.5, 1).unwrap();
        let cross = d.get(1, 0).unwrap().cross(d.get(0, 1).unwrap());
        assert_eq!(cross, Vector3::new(0.0, 0.0, a * b));
        let max = d
            .get(1, 0)
            .unwrap()
            .length()
            .max(d.get(0, 1).unwrap().length());
        assert_eq!(cross.length() / max, band, "a {a}, b {b}");
        assert!(cross.length() > ROUNDING);
    }
}

#[test]
fn a_correct_flat_surface_passes_the_plain_check() {
    for (a, b, _) in EDGES {
        assert_eq!(plain(&flat(a, b, Normal::Right)), None, "a {a}, b {b}");
    }
}

#[test]
fn without_a_band_a_missing_normal_over_the_rounding_limit_is_a_fault() {
    for (a, b, _) in EDGES {
        let fault = plain(&flat(a, b, Normal::Undefined));
        assert!(is_normal_fault(&fault), "a {a}, b {b}: {fault:?}");
    }
    // `check_surface` is the same check, panicking. No `should_panic`: it
    // would also pass on a panic from anywhere.
    let faulty = std::panic::catch_unwind(|| {
        check_surface(&flat(1.0, SMALL, Normal::Undefined), 3, LOOSE);
    });
    assert!(faulty.is_err());
}

// The edge of the band: `<=`, so the cross product equal to
// `band * max(|S_u|, |S_v|)` is waived and one float under that is not.

#[test]
fn a_band_equal_to_cross_over_the_larger_partial_waives_a_missing_normal_le() {
    for (a, b, band) in EDGES {
        let s = flat(a, b, Normal::Undefined);
        assert_eq!(banded(&s, band), None, "a {a}, b {b}");
        check_surface_with_band(&s, 3, LOOSE, band);
    }
}

#[test]
fn a_band_one_float_under_the_edge_does_not_waive_it_le() {
    for (a, b, band) in EDGES {
        let s = flat(a, b, Normal::Undefined);
        let fault = banded(&s, band.next_down());
        assert!(is_normal_fault(&fault), "a {a}, b {b}: {fault:?}");
        let panicked = std::panic::catch_unwind(|| {
            check_surface_with_band(&flat(a, b, Normal::Undefined), 3, LOOSE, band.next_down());
        });
        assert!(panicked.is_err(), "a {a}, b {b}");
    }
}

#[test]
fn a_band_one_float_over_the_edge_and_far_over_it_waive_it() {
    for (a, b, band) in EDGES {
        let s = flat(a, b, Normal::Undefined);
        for wider in [band.next_up(), band * 2.0, band * 1e3] {
            assert_eq!(banded(&s, wider), None, "a {a}, b {b}, band {wider}");
        }
    }
}

#[test]
fn the_larger_partial_is_taken_from_s_v_when_it_is_the_larger() {
    // a = 2^-20, b = 4: cross = 2^-18. Against |S_u| alone the waiver would
    // need a band of 2^-18 / 2^-20 = 4; against max, 2^-20.
    let s = flat(SMALL, 4.0, Normal::Undefined);
    assert_eq!(banded(&s, SMALL), None);
    assert!(is_normal_fault(&banded(&s, 1.0 * SMALL * 0.5)));
    assert!(is_normal_fault(&banded(&s, SMALL.next_down())));
}

#[test]
fn the_larger_partial_is_taken_from_s_u_when_it_is_the_larger() {
    let s = flat(4.0, SMALL, Normal::Undefined);
    assert_eq!(banded(&s, SMALL), None);
    assert!(is_normal_fault(&banded(&s, SMALL.next_down())));
}

// A band that is zero, negative or not a number is no band.

#[test]
fn a_band_of_zero_negative_or_nan_is_the_plain_check() {
    let cases = [
        flat(1.0, SMALL, Normal::Undefined),
        flat(1.0, SMALL, Normal::Right),
        flat(1.0, SMALL, Normal::Flipped),
        flat(1.0, SMALL, Normal::Sideways),
        flat(0.0, 1.0, Normal::Right),
        flat(0.0, 1.0, Normal::Undefined),
        flat(1.0, 1e-13, Normal::Undefined),
        flat(1.0, 1e-13, Normal::Sideways),
    ];
    for s in &cases {
        let expected = plain(s);
        for bad in [
            0.0,
            -0.0,
            -1.0,
            -f64::MIN_POSITIVE,
            f64::NEG_INFINITY,
            f64::NAN,
        ] {
            assert_eq!(
                banded(s, bad),
                expected,
                "a {}, b {}, {:?}, band {bad}",
                s.a,
                s.b,
                s.normal
            );
        }
    }
    // The cases above include both a pass and a fault.
    assert!(plain(&cases[0]).is_some() && plain(&cases[1]).is_none());
}

// What the band does not forgive.

#[test]
fn a_wrong_normal_inside_the_band_is_still_a_fault() {
    for (a, b, band) in EDGES {
        for normal in [Normal::Flipped, Normal::Sideways] {
            let s = flat(a, b, normal);
            // At the edge, over it and far over it, a normal that is given is
            // held to S_u x S_v.
            for wide in [band, band.next_up(), band * 1e3, 1e9] {
                let fault = banded(&s, wide);
                assert!(
                    is_normal_fault(&fault),
                    "a {a}, b {b}, {normal:?}, band {wide}: {fault:?}"
                );
            }
        }
    }
}

#[test]
fn a_right_normal_inside_the_band_passes_whatever_the_band() {
    for (a, b, band) in EDGES {
        let s = flat(a, b, Normal::Right);
        for wide in [0.0, band.next_down(), band, band.next_up(), 1e9] {
            assert_eq!(banded(&s, wide), None, "a {a}, b {b}, band {wide}");
        }
    }
}

#[test]
fn an_exact_zero_cross_product_still_requires_an_undefined_normal() {
    // a = 0: S_u is the zero vector, so the cross product is exactly zero.
    // The band, however wide, is about cross products above ROUNDING.
    for (a, b) in [(0.0, 1.0), (1.0, 0.0), (0.0, 4.0)] {
        for band in [0.0, SMALL, 1.0, 1e9] {
            for given in [Normal::Right, Normal::Flipped, Normal::Sideways] {
                let fault = banded(&flat(a, b, given), band);
                assert!(
                    fault
                        .as_ref()
                        .is_some_and(|f| f.contains("should be undefined")),
                    "a {a}, b {b}, {given:?}, band {band}: {fault:?}"
                );
            }
            assert_eq!(
                banded(&flat(a, b, Normal::Undefined), band),
                None,
                "a {a}, b {b}, band {band}"
            );
        }
    }
}

// The branch below it: a cross product of at most ROUNDING accepts either
// answer, with and without a band. `<=`: ROUNDING itself is in that branch.

#[test]
fn a_cross_product_at_most_rounding_accepts_either_answer_le() {
    // a = 1, so the cross product is b. Take `b` as ROUNDING and under it.
    let at = Vector3::new(0.0, 0.0, ROUNDING).length();
    assert_eq!(at, ROUNDING, "the length of an exact square root");
    for b in [ROUNDING, ROUNDING.next_down(), 1e-13, 1e-15] {
        for normal in [
            Normal::Undefined,
            Normal::Right,
            Normal::Flipped,
            Normal::Sideways,
        ] {
            for band in [0.0, b, 1.0] {
                assert_eq!(
                    banded(&flat(1.0, b, normal), band),
                    None,
                    "b {b}, {normal:?}, band {band}"
                );
            }
        }
    }
}

#[test]
fn a_cross_product_one_float_over_rounding_is_held_to_the_rule_le() {
    let b = ROUNDING.next_up();
    // Over: a missing normal is a fault without the band, waived with it ...
    assert!(is_normal_fault(&plain(&flat(1.0, b, Normal::Undefined))));
    assert_eq!(banded(&flat(1.0, b, Normal::Undefined), b), None);
    assert!(is_normal_fault(&banded(
        &flat(1.0, b, Normal::Undefined),
        b.next_down()
    )));
    // ... and a wrong normal is a fault.
    assert!(is_normal_fault(&plain(&flat(1.0, b, Normal::Flipped))));
    assert!(is_normal_fault(&banded(
        &flat(1.0, b, Normal::Sideways),
        1.0
    )));
}

// `check_surface` and `surface_fault` are the band-0 case, bit for bit, on
// shapes of the kernel.

fn world_frame() -> Frame {
    Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        Tolerance::default(),
    )
    .unwrap()
}

fn tilted_frame() -> Frame {
    Frame::new(
        Point3::new(10.0, -20.0, 30.0),
        Vector3::new(1.0, 2.0, 3.0),
        Vector3::new(1.0, 0.0, 0.0),
        Tolerance::default(),
    )
    .unwrap()
}

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

#[test]
fn the_plain_check_is_the_band_of_zero_on_a_cylinder() {
    for frame in [world_frame(), tilted_frame()] {
        let c = Cylinder::new(
            frame,
            2.0,
            ParameterRange::FULL_TURN,
            range(-1.0, 3.0),
            Tolerance::default(),
        )
        .unwrap();
        assert_eq!(surface_fault(&c, 3, 0.04), None);
        assert_eq!(surface_fault_with_band(&c, 3, 0.04, 0.0), None);
        check_surface(&c, 3, 0.04);
        check_surface_with_band(&c, 3, 0.04, 0.0);
    }
}

#[test]
fn the_plain_check_is_the_band_of_zero_on_a_cone() {
    // The apex is in the domain (R = 0, v from 0): the normal there is
    // undefined and the cross product is exactly zero, so no band is needed.
    let half_angle = 0.75_f64.atan();
    for frame in [world_frame(), tilted_frame()] {
        for (radius, v) in [(2.0, range(-1.0, 6.0)), (0.0, range(0.0, 3.0))] {
            let c = Cone::new(
                frame,
                radius,
                half_angle,
                ParameterRange::FULL_TURN,
                v,
                Tolerance::default(),
            )
            .unwrap();
            let plain = surface_fault(&c, 3, 0.04);
            assert_eq!(surface_fault_with_band(&c, 3, 0.04, 0.0), plain);
            assert_eq!(plain, None, "radius {radius}");
        }
    }
}

#[test]
fn the_plain_check_and_band_zero_give_the_same_text_for_the_same_fault() {
    let s = flat(1.0, SMALL, Normal::Undefined);
    let fault = plain(&s);
    assert!(fault.is_some());
    assert_eq!(banded(&s, 0.0), fault);
}

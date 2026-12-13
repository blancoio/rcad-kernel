//! Behavioural tests for the record of a `Sphere`.
//!
//! Status: written before `SurfaceRecord::Sphere` exists. Pattern:
//! `crates/records/tests/cone.rs`. `SurfaceRecord::build` gives a `RecordError`, so each
//! constructor error is wrapped in `RecordError::Geometry`.

use geometry::{
    Cone, Cylinder, Frame, GeometryError, ParameterRange, Point3, Sphere, Surface, Vector3,
};
use numeric::Tolerance;
use records::{FrameRecord, RangeRecord, RecordError, SurfaceRecord};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

fn tolerance() -> Tolerance {
    Tolerance::default()
}

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

/// A frame off the origin and tilted, so no axis lines up with the world's.
fn frame() -> Frame {
    let origin = Point3::new(1.0, -2.0, 3.0);
    let z = Vector3::new(1.0, 1.0, 1.0);
    Frame::new(origin, z, Vector3::new(1.0, 0.0, 0.0), tolerance()).unwrap()
}

fn sphere() -> Sphere {
    Sphere::new(frame(), 2.5, range(0.5, 4.0), range(-1.0, 1.2), tolerance()).unwrap()
}

fn frame_record() -> FrameRecord {
    FrameRecord {
        origin: Point3::new(0.0, 0.0, 0.0),
        z_axis: Vector3::new(0.0, 0.0, 1.0),
        x_axis: Vector3::new(1.0, 0.0, 0.0),
    }
}

fn domain(start: f64, end: f64) -> RangeRecord {
    RangeRecord { start, end }
}

fn sphere_record(radius: f64, v_domain: RangeRecord) -> SurfaceRecord {
    SurfaceRecord::Sphere {
        frame: frame_record(),
        radius,
        u_domain: domain(0.0, TAU),
        v_domain,
    }
}

#[test]
fn a_record_of_a_sphere_names_what_built_it() {
    let Some(SurfaceRecord::Sphere {
        frame: f,
        radius,
        u_domain,
        v_domain,
    }) = SurfaceRecord::of(&sphere())
    else {
        panic!("a sphere has a sphere record");
    };
    assert_eq!(radius, 2.5);
    assert_eq!((u_domain.start, u_domain.end), (0.5, 4.0));
    assert_eq!((v_domain.start, v_domain.end), (-1.0, 1.2));
    assert_eq!(f, FrameRecord::from(sphere().frame()));
}

#[test]
fn a_sphere_rebuilds_from_its_record_bit_for_bit() {
    let original = sphere();
    let record = SurfaceRecord::of(&original).unwrap();
    let rebuilt = record.build(tolerance()).unwrap();
    let again = rebuilt.as_any().downcast_ref::<Sphere>().unwrap();
    // The same value: frame, radius, both domains, and the tolerance it was
    // built with (`Sphere` compares all of them).
    assert_eq!(*again, original);
    assert_eq!(again.radius().to_bits(), 2.5_f64.to_bits());
    assert_eq!(
        (rebuilt.u_domain(), rebuilt.v_domain()),
        (original.u_domain(), original.v_domain())
    );
    // And every value of every kind is the same bits.
    for i in 0..=8 {
        for j in 0..=8 {
            let u = (0.5 + 3.5 * f64::from(i) / 8.0).min(4.0);
            let v = (-1.0 + 2.2 * f64::from(j) / 8.0).min(1.2);
            let (a, b) = (
                original.evaluate(u, v).unwrap(),
                rebuilt.evaluate(u, v).unwrap(),
            );
            assert_eq!(
                [a.x.to_bits(), a.y.to_bits(), a.z.to_bits()],
                [b.x.to_bits(), b.y.to_bits(), b.z.to_bits()],
                "({u}, {v})"
            );
        }
    }
    // The record of the rebuilt sphere is the record it was built from.
    assert_eq!(SurfaceRecord::of(&*rebuilt), Some(record));
}

#[test]
fn a_whole_sphere_keeps_its_poles_exactly() {
    let whole = Sphere::new(
        frame(),
        1.0,
        ParameterRange::FULL_TURN,
        range(-FRAC_PI_2, FRAC_PI_2),
        tolerance(),
    )
    .unwrap();
    let Some(SurfaceRecord::Sphere { v_domain, .. }) = SurfaceRecord::of(&whole) else {
        panic!("a sphere has a sphere record");
    };
    assert_eq!((v_domain.start, v_domain.end), (-FRAC_PI_2, FRAC_PI_2));
    let rebuilt = SurfaceRecord::of(&whole)
        .unwrap()
        .build(tolerance())
        .unwrap();
    assert_eq!(rebuilt.v_domain(), whole.v_domain());
    // The constants themselves, bit for bit (the pole is not one float short).
    assert_eq!(rebuilt.v_domain().end().to_bits(), FRAC_PI_2.to_bits());
    assert_eq!(rebuilt.v_domain().start().to_bits(), (-FRAC_PI_2).to_bits());
    assert_eq!(rebuilt.u_domain().end().to_bits(), TAU.to_bits());
}

#[test]
fn a_sphere_behind_a_trait_object_is_recognised_and_is_not_taken_for_another_shape() {
    let surface: Arc<dyn Surface + Send + Sync> = Arc::new(sphere());
    assert!(matches!(
        SurfaceRecord::of(&*surface),
        Some(SurfaceRecord::Sphere { .. })
    ));
    // And the other round surfaces keep their own.
    let t = tolerance();
    let cylinder = Cylinder::new(frame(), 1.0, ParameterRange::FULL_TURN, range(0.0, 1.0), t);
    assert!(matches!(
        SurfaceRecord::of(&cylinder.unwrap()),
        Some(SurfaceRecord::Cylinder { .. })
    ));
    let cone = Cone::new(
        frame(),
        1.0,
        0.5,
        ParameterRange::FULL_TURN,
        range(0.0, 1.0),
        t,
    );
    assert!(matches!(
        SurfaceRecord::of(&cone.unwrap()),
        Some(SurfaceRecord::Cone { .. })
    ));
}

#[test]
fn a_sphere_record_breaking_a_constructor_rule_is_refused() {
    let error = |record: SurfaceRecord| record.build(tolerance()).err();
    let past = domain(0.0, FRAC_PI_2.next_up());
    assert_eq!(
        error(sphere_record(1.0, past)),
        Some(RecordError::Geometry(GeometryError::LatitudeOutOfRange {
            domain: range(0.0, FRAC_PI_2.next_up())
        }))
    );
    assert_eq!(
        error(sphere_record(-1.0, domain(0.0, 1.0))),
        Some(RecordError::Geometry(GeometryError::InvalidRadius {
            radius: -1.0
        }))
    );
    assert_eq!(
        error(sphere_record(0.0, domain(0.0, 1.0))),
        Some(RecordError::Geometry(GeometryError::ExtentBelowTolerance {
            extent: 0.0
        }))
    );
    let long = SurfaceRecord::Sphere {
        frame: frame_record(),
        radius: 1.0,
        u_domain: domain(0.0, TAU.next_up()),
        v_domain: domain(0.0, 1.0),
    };
    assert!(matches!(
        error(long),
        Some(RecordError::Geometry(GeometryError::ExceedsFullTurn { .. }))
    ));
}

#[test]
fn a_sphere_record_is_built_frame_first_then_domains_then_shape() {
    let nan = domain(0.0, f64::NAN);
    let backwards = domain(2.0, 1.0);
    let ok = domain(0.0, 1.0);
    let build = |frame, radius, u_domain, v_domain| {
        SurfaceRecord::Sphere {
            frame,
            radius,
            u_domain,
            v_domain,
        }
        .build(tolerance())
        .err()
    };
    // A bad frame comes before a bad range and a bad radius.
    let bad_frame = FrameRecord {
        z_axis: Vector3::new(1.0, 0.0, 0.0),
        ..frame_record()
    };
    assert_eq!(
        build(bad_frame, -1.0, nan, ok),
        Some(RecordError::Geometry(GeometryError::ParallelAxes))
    );
    // The longitude's range comes before the latitude's, and both before the
    // radius: the error holds the longitude's numbers.
    match build(frame_record(), -1.0, nan, backwards) {
        Some(RecordError::Geometry(GeometryError::InvalidParameterRange { start, end })) => {
            assert!(start == 0.0 && end.is_nan(), "{start} {end}");
        }
        other => panic!("{other:?}"),
    }
    // The shape's own checks come last, and in their own order: a bad radius
    // (1) before a latitude past the pole (3).
    assert_eq!(
        build(frame_record(), -1.0, ok, domain(0.0, FRAC_PI_2.next_up())),
        Some(RecordError::Geometry(GeometryError::InvalidRadius {
            radius: -1.0
        }))
    );
    // The latitude's range comes before the radius.
    assert_eq!(
        build(frame_record(), -1.0, ok, backwards),
        Some(RecordError::Geometry(
            GeometryError::InvalidParameterRange {
                start: 2.0,
                end: 1.0
            }
        ))
    );
}

#[test]
fn a_sphere_record_is_judged_with_the_tolerance_it_is_built_with() {
    // A sphere of radius 1e-3 is one to the default tolerance, and too small
    // for one whose linear tolerance is 1e-2.
    let coarse = Tolerance::new(1e-2, tolerance().angular()).unwrap();
    let record = sphere_record(1e-3, domain(-1.0, 1.0));
    assert!(record.build(tolerance()).is_ok());
    assert_eq!(
        record.build(coarse).err(),
        Some(RecordError::Geometry(GeometryError::ExtentBelowTolerance {
            extent: 1e-3
        }))
    );
}

#[cfg(feature = "serde")]
mod json {
    use super::*;

    fn round_trip(record: &SurfaceRecord) -> SurfaceRecord {
        let text = serde_json::to_string(record).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn a_sphere_record_survives_json_exactly() {
        let frame = FrameRecord {
            origin: Point3::new(0.1, -0.0, 1e-300),
            z_axis: Vector3::new(1.0 / 3.0, f64::MIN_POSITIVE, 1.0),
            x_axis: Vector3::new(1.0, 0.0, 0.0),
        };
        for (radius, v_domain) in [
            (1e-3, domain(-0.3, 0.1_f64.next_up())),
            (1e300, domain(-FRAC_PI_2, FRAC_PI_2)),
            (2.0, domain(FRAC_PI_2 - 1e-9, FRAC_PI_2)),
        ] {
            let record = SurfaceRecord::Sphere {
                frame,
                radius,
                u_domain: domain(-0.3, TAU),
                v_domain,
            };
            assert_eq!(round_trip(&record), record);
        }
    }

    #[test]
    fn a_sphere_goes_through_json_and_back_bit_for_bit() {
        let whole = Sphere::new(
            frame(),
            2.5,
            ParameterRange::FULL_TURN,
            range(-FRAC_PI_2, FRAC_PI_2),
            tolerance(),
        )
        .unwrap();
        for original in [sphere(), whole] {
            let record = SurfaceRecord::of(&original).unwrap();
            let text = serde_json::to_string(&record).unwrap();
            let back: SurfaceRecord = serde_json::from_str(&text).unwrap();
            assert_eq!(back, record);
            let built = back.build(tolerance()).unwrap();
            assert_eq!(*built.as_any().downcast_ref::<Sphere>().unwrap(), original);
        }
    }

    #[test]
    fn the_decimals_of_tau_and_a_quarter_turn_come_back_exact() {
        // 6.283185307179586 is `TAU` and 1.5707963267948966 is `FRAC_PI_2` as
        // Python's repr prints them (the shortest text that reads back as the
        // same f64); the text must hold them, and reading must give the bits.
        let record = SurfaceRecord::Sphere {
            frame: frame_record(),
            radius: 1.0,
            u_domain: domain(0.0, TAU),
            v_domain: domain(-FRAC_PI_2, FRAC_PI_2),
        };
        let text = serde_json::to_string(&record).unwrap();
        assert!(text.contains("6.283185307179586"), "{text}");
        assert!(text.contains("1.5707963267948966"), "{text}");
        assert!(text.contains("-1.5707963267948966"), "{text}");
        let Some(SurfaceRecord::Sphere {
            u_domain, v_domain, ..
        }) = serde_json::from_str(&text).ok()
        else {
            panic!("{text}");
        };
        assert_eq!(u_domain.end.to_bits(), TAU.to_bits());
        assert_eq!(v_domain.end.to_bits(), FRAC_PI_2.to_bits());
        assert_eq!(v_domain.start.to_bits(), (-FRAC_PI_2).to_bits());
    }

    #[test]
    fn a_sphere_record_names_its_kind_and_keeps_its_fields_in_order() {
        let text = serde_json::to_string(&sphere_record(2.0, domain(0.0, 1.0))).unwrap();
        assert!(text.starts_with(r#"{"kind":"Sphere","frame":{"#), "{text}");
        assert!(
            !text.contains("Cone") && !text.contains("tolerance"),
            "{text}"
        );
        let at = |key: &str| text.find(key).unwrap_or_else(|| panic!("{key} in {text}"));
        assert!(at(r#""frame""#) < at(r#""radius":2.0"#));
        assert!(at(r#""radius""#) < at(r#""u_domain""#));
        assert!(at(r#""u_domain""#) < at(r#""v_domain""#));
    }

    #[test]
    fn a_sphere_record_reads_from_text_written_by_hand() {
        // The numbers are the shortest round-trip text of the f64 constants:
        // 6.283185307179586 is `TAU` and 1.5707963267948966 is `FRAC_PI_2`
        // (`format!("{}", TAU)`); checked below so a typo cannot pass.
        assert_eq!(TAU.to_string(), "6.283185307179586");
        assert_eq!(FRAC_PI_2.to_string(), "1.5707963267948966");
        let text = r#"{"kind":"Sphere",
            "frame":{"origin":{"x":0.0,"y":0.0,"z":0.0},
                     "z_axis":{"x":0.0,"y":0.0,"z":1.0},
                     "x_axis":{"x":1.0,"y":0.0,"z":0.0}},
            "radius":2.0,
            "u_domain":{"start":0.0,"end":6.283185307179586},
            "v_domain":{"start":-1.5707963267948966,"end":1.5707963267948966}}"#;
        let record: SurfaceRecord = serde_json::from_str(text).unwrap();
        assert_eq!(record, sphere_record(2.0, domain(-FRAC_PI_2, FRAC_PI_2)));
    }
}

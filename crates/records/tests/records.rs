//! Behavioural tests for geometry records: plain data that names a shape and
//! rebuilds it through the shape's own constructor.

use geometry::{
    BoundingBox, Circle, Circle2, Curve, Curve2, Curve2Derivatives, CurveDerivatives, Cylinder,
    Frame, GeometryError, Line, Line2, ParameterRange, Plane, Point2, Point3, Surface,
    SurfaceDerivatives, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use records::{Curve2Record, CurveRecord, FrameRecord, RangeRecord, RecordError, SurfaceRecord};
use std::f64::consts::TAU;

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

/// Nine parameters spread over `domain`, both ends included.
fn samples(domain: ParameterRange) -> impl Iterator<Item = f64> {
    (0..=8).map(move |i| {
        let t = domain.start() + domain.length() * f64::from(i) / 8.0;
        t.min(domain.end())
    })
}

fn assert_same_curve(a: &dyn Curve, b: &dyn Curve) {
    assert_eq!(a.domain(), b.domain());
    for u in samples(a.domain()) {
        let gap = (a.evaluate(u).unwrap() - b.evaluate(u).unwrap()).length();
        assert!(tolerance().is_zero(gap), "u = {u}, gap = {gap:e}");
    }
}

fn assert_same_surface(a: &dyn Surface, b: &dyn Surface) {
    assert_eq!((a.u_domain(), a.v_domain()), (b.u_domain(), b.v_domain()));
    for u in samples(a.u_domain()) {
        for v in samples(a.v_domain()) {
            let gap = (a.evaluate(u, v).unwrap() - b.evaluate(u, v).unwrap()).length();
            assert!(
                tolerance().is_zero(gap),
                "(u, v) = ({u}, {v}), gap = {gap:e}"
            );
        }
    }
}

// Each shape rebuilds from its record.

#[test]
fn a_line_rebuilds_from_its_record() {
    let start = Point3::new(1.0, 2.0, 3.0);
    let line = Line::between(start, Point3::new(-4.0, 0.5, 7.0), tolerance()).unwrap();
    let record = CurveRecord::of(&line).unwrap();
    assert_same_curve(&line, record.build(tolerance()).unwrap().as_ref());
}

#[test]
fn an_arc_in_a_tilted_frame_rebuilds_from_its_record() {
    let arc = Circle::new(frame(), 2.5, range(0.5, 2.0), tolerance()).unwrap();
    let record = CurveRecord::of(&arc).unwrap();
    assert_same_curve(&arc, record.build(tolerance()).unwrap().as_ref());
}

#[test]
fn a_plane_rebuilds_from_its_record() {
    let plane = Plane::new(frame(), range(-1.0, 4.0), range(0.0, 2.0), tolerance()).unwrap();
    let record = SurfaceRecord::of(&plane).unwrap();
    assert_same_surface(&plane, record.build(tolerance()).unwrap().as_ref());
}

#[test]
fn a_full_cylinder_rebuilds_from_its_record() {
    let full = ParameterRange::FULL_TURN;
    let cylinder = Cylinder::new(frame(), 3.0, full, range(-1.0, 5.0), tolerance()).unwrap();
    let record = SurfaceRecord::of(&cylinder).unwrap();
    assert_same_surface(&cylinder, record.build(tolerance()).unwrap().as_ref());
}

// A p-curve is not normalized by its constructor, so its record comes back
// bit for bit.

#[test]
fn a_parameter_space_line_rebuilds_exactly() {
    let origin = Point2::new(0.25, -1.0);
    let line = Line2::new(origin, Vector2::new(0.1, 3.0), range(0.0, 7.0)).unwrap();
    let record = Curve2Record::of(&line).unwrap();
    let rebuilt = record.build().unwrap();
    assert_eq!(Curve2Record::of(&*rebuilt), Some(record));
}

#[test]
fn a_parameter_space_circle_rebuilds_exactly_either_way_round() {
    for winding in [Winding::CounterClockwise, Winding::Clockwise] {
        let start = Vector2::new(0.3, -0.4);
        let circle = Circle2::new(Point2::new(1.0, 2.0), start, winding, range(1.0, 4.0));
        let record = Curve2Record::of(&circle.unwrap()).unwrap();
        let rebuilt = record.build().unwrap();
        assert_eq!(Curve2Record::of(&*rebuilt), Some(record), "{winding:?}");
    }
}

// A shape that has no record says so rather than inventing one.

struct Unrecorded;

impl Curve for Unrecorded {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }

    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        Ok(Point3::new(u, 0.0, 0.0))
    }

    fn derivatives(&self, _: f64, _: usize) -> Result<CurveDerivatives, GeometryError> {
        Err(GeometryError::UnsupportedDerivativeOrder {
            requested: 0,
            max: 0,
        })
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Err(GeometryError::NonFiniteBoundingBox)
    }
}

#[test]
fn a_shape_without_a_record_has_none() {
    assert_eq!(CurveRecord::of(&Unrecorded), None);
}

struct UnrecordedSurface;

impl Surface for UnrecordedSurface {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn u_domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }

    fn v_domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        Ok(Point3::new(u, v, 0.0))
    }

    fn derivatives(&self, _: f64, _: f64, _: usize) -> Result<SurfaceDerivatives, GeometryError> {
        Err(GeometryError::UnsupportedDerivativeOrder {
            requested: 0,
            max: 0,
        })
    }

    fn normal(&self, _: f64, _: f64) -> Result<Vector3, GeometryError> {
        Ok(Vector3::new(0.0, 0.0, 1.0))
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Err(GeometryError::NonFiniteBoundingBox)
    }
}

struct UnrecordedCurve2;

impl Curve2 for UnrecordedCurve2 {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        range(0.0, 1.0)
    }

    fn evaluate(&self, t: f64) -> Result<Point2, GeometryError> {
        Ok(Point2::new(t, 0.0))
    }

    fn derivatives(&self, _: f64, _: usize) -> Result<Curve2Derivatives, GeometryError> {
        Err(GeometryError::UnsupportedDerivativeOrder {
            requested: 0,
            max: 0,
        })
    }
}

#[test]
fn a_surface_or_p_curve_without_a_record_has_none() {
    assert_eq!(SurfaceRecord::of(&UnrecordedSurface), None);
    assert_eq!(Curve2Record::of(&UnrecordedCurve2), None);
}

// A record is found through the trait object, as topology holds shapes.
#[test]
fn a_shape_behind_a_trait_object_is_recognised() {
    let line = Line::between(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(1.0, 0.0, 0.0),
        tolerance(),
    );
    let curve: std::sync::Arc<dyn Curve + Send + Sync> = std::sync::Arc::new(line.unwrap());
    assert!(matches!(
        CurveRecord::of(&*curve),
        Some(CurveRecord::Line { .. })
    ));
    let plane = Plane::new(frame(), range(0.0, 1.0), range(0.0, 1.0), tolerance());
    let surface: std::sync::Arc<dyn Surface + Send + Sync> = std::sync::Arc::new(plane.unwrap());
    assert!(matches!(
        SurfaceRecord::of(&*surface),
        Some(SurfaceRecord::Plane { .. })
    ));
}

// What `of` reads is what the constructor was given, so the record names the
// same shape bit for bit.
#[test]
fn a_record_of_a_shape_names_what_built_it() {
    let arc = Circle::new(frame(), 2.5, range(0.5, 2.0), tolerance()).unwrap();
    let Some(CurveRecord::Circle { radius, domain, .. }) = CurveRecord::of(&arc) else {
        panic!("a circle has a circle record");
    };
    assert_eq!(radius, 2.5);
    assert_eq!((domain.start, domain.end), (0.5, 2.0));
}

// A record is checked when it is built, by the same rules as the constructor.

fn line_record(direction: Vector3, end: f64) -> CurveRecord {
    CurveRecord::Line {
        origin: Point3::new(0.0, 0.0, 0.0),
        direction,
        domain: RangeRecord { start: 0.0, end },
    }
}

fn error_of(record: &CurveRecord) -> Option<GeometryError> {
    match record.build(tolerance()).err()? {
        RecordError::Geometry(error) => Some(error),
        other => panic!("expected a geometry error, got {other:?}"),
    }
}

#[test]
fn a_record_breaking_a_constructor_rule_is_refused() {
    let x = Vector3::new(1.0, 0.0, 0.0);
    let zero = Vector3::new(0.0, 0.0, 0.0);
    assert_eq!(
        error_of(&line_record(zero, 1.0)),
        Some(GeometryError::InvalidDirection)
    );
    assert_eq!(
        error_of(&line_record(x, 0.0)),
        Some(GeometryError::InvalidParameterRange {
            start: 0.0,
            end: 0.0
        })
    );

    let flat = FrameRecord {
        origin: Point3::new(0.0, 0.0, 0.0),
        z_axis: x,
        x_axis: x * 2.0,
    };
    let circle = |frame: FrameRecord, radius: f64, end: f64| CurveRecord::Circle {
        frame,
        radius,
        domain: RangeRecord { start: 0.0, end },
    };
    assert_eq!(
        error_of(&circle(flat, 1.0, 1.0)),
        Some(GeometryError::ParallelAxes)
    );
    let upright = FrameRecord {
        z_axis: Vector3::new(0.0, 0.0, 1.0),
        ..flat
    };
    assert_eq!(
        error_of(&circle(upright, -1.0, 1.0)),
        Some(GeometryError::InvalidRadius { radius: -1.0 })
    );
    let past = TAU.next_up();
    assert!(matches!(
        error_of(&circle(upright, 1.0, past)),
        Some(GeometryError::ExceedsFullTurn { .. })
    ));
    assert_eq!(error_of(&circle(upright, 1.0, TAU)), None);
}

// The shortest line a record may hold is exactly the linear tolerance:
// coincidence is strict, so that length is two distinct points.
#[test]
fn a_line_record_as_short_as_the_tolerance_is_accepted() {
    let x = Vector3::new(1.0, 0.0, 0.0);
    let linear = tolerance().linear();
    assert_eq!(error_of(&line_record(x, linear)), None);
    assert_eq!(error_of(&line_record(x, linear.next_up())), None);
    assert_eq!(
        error_of(&line_record(x, linear.next_down())),
        Some(GeometryError::ExtentBelowTolerance {
            extent: linear.next_down()
        })
    );
}

#[test]
fn a_surface_record_breaking_a_constructor_rule_is_refused() {
    let frame = FrameRecord {
        origin: Point3::new(0.0, 0.0, 0.0),
        z_axis: Vector3::new(0.0, 0.0, 1.0),
        x_axis: Vector3::new(1.0, 0.0, 0.0),
    };
    let plane = SurfaceRecord::Plane {
        frame,
        u_domain: RangeRecord {
            start: 0.0,
            end: f64::NAN,
        },
        v_domain: RangeRecord {
            start: 0.0,
            end: 1.0,
        },
    };
    assert!(matches!(
        plane.build(tolerance()).err(),
        Some(RecordError::Geometry(
            GeometryError::InvalidParameterRange { .. }
        ))
    ));
}

#[test]
fn a_parameter_space_record_breaking_a_constructor_rule_is_refused() {
    let line = Curve2Record::Line2 {
        origin: Point2::new(0.0, 0.0),
        velocity: Vector2::new(0.0, 0.0),
        domain: RangeRecord {
            start: 0.0,
            end: 1.0,
        },
    };
    assert_eq!(
        line.build().err(),
        Some(RecordError::Geometry(GeometryError::InvalidDirection))
    );
}

// Through JSON, a record comes back bit for bit, awkward values included.
#[cfg(feature = "serde")]
mod json {
    use super::*;

    fn round_trip<T>(record: &T) -> T
    where
        T: serde::Serialize + serde::de::DeserializeOwned,
    {
        let text = serde_json::to_string(record).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn every_kind_of_record_survives_json_exactly() {
        let awkward = Point3::new(0.1, -0.0, 1e-300);
        let frame = FrameRecord {
            origin: awkward,
            z_axis: Vector3::new(1.0 / 3.0, f64::MIN_POSITIVE, 1.0),
            x_axis: Vector3::new(1.0, 0.0, 0.0),
        };
        let domain = RangeRecord {
            start: -0.3,
            end: TAU,
        };
        let curves = [
            line_record(Vector3::new(0.1, 0.2, 0.3), 1.7),
            CurveRecord::Circle {
                frame,
                radius: 2.0_f64.sqrt(),
                domain,
            },
        ];
        for record in curves {
            assert_eq!(round_trip(&record), record);
        }
        let surfaces = [
            SurfaceRecord::Plane {
                frame,
                u_domain: domain,
                v_domain: domain,
            },
            SurfaceRecord::Cylinder {
                frame,
                radius: 1e-3,
                u_domain: domain,
                v_domain: domain,
            },
        ];
        for record in surfaces {
            assert_eq!(round_trip(&record), record);
        }
        let point = Point2::new(f64::EPSILON, -1e300);
        let p_curves = [
            Curve2Record::Line2 {
                origin: point,
                velocity: Vector2::new(0.7, 0.0),
                domain,
            },
            Curve2Record::Circle2 {
                centre: point,
                start: Vector2::new(0.0, 0.2),
                winding: Winding::Clockwise,
                domain,
            },
        ];
        for record in p_curves {
            assert_eq!(round_trip(&record), record);
        }
    }

    #[test]
    fn a_record_names_its_kind() {
        let text = serde_json::to_string(&line_record(Vector3::new(1.0, 0.0, 0.0), 1.0));
        assert!(text.unwrap().contains(r#""kind":"Line""#));
    }
}

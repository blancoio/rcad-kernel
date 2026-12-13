//! A record refused when it is built says so with a `RecordError`.

use geometry::{GeometryError, Point2, Point3, Vector2, Vector3};
use numeric::Tolerance;
use nurbs::NurbsError;
use records::{Curve2Record, CurveRecord, RangeRecord, RecordError};

fn tolerance() -> Tolerance {
    Tolerance::default()
}

#[test]
fn an_analytic_record_error_is_still_a_geometry_error() {
    let line = CurveRecord::Line {
        origin: Point3::new(0.0, 0.0, 0.0),
        direction: Vector3::new(0.0, 0.0, 0.0),
        domain: RangeRecord {
            start: 0.0,
            end: 1.0,
        },
    };
    assert_eq!(
        line.build(tolerance()).err(),
        Some(RecordError::Geometry(GeometryError::InvalidDirection))
    );
    let line2 = Curve2Record::Line2 {
        origin: Point2::new(0.0, 0.0),
        velocity: Vector2::new(0.0, 0.0),
        domain: RangeRecord {
            start: 0.0,
            end: 1.0,
        },
    };
    assert_eq!(
        line2.build().err(),
        Some(RecordError::Geometry(GeometryError::InvalidDirection))
    );
}

#[test]
fn a_record_error_displays_as_the_error_inside() {
    let geometry = GeometryError::InvalidDirection;
    assert_eq!(
        RecordError::Geometry(geometry).to_string(),
        geometry.to_string()
    );
    let spline = NurbsError::InvalidWeight {
        index: 1,
        weight: 0.0,
    };
    assert_eq!(RecordError::Nurbs(spline).to_string(), spline.to_string());
    assert_eq!(RecordError::from(geometry), RecordError::Geometry(geometry));
    assert_eq!(RecordError::from(spline), RecordError::Nurbs(spline));
    let _: &dyn std::error::Error = &RecordError::Nurbs(spline);
}

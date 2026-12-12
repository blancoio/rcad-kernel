//! Behavioural tests for everything that implements `Curve` or `Surface`.
//!
//! `contract` holds the checks every implementor must pass; the other
//! modules run them and add what is specific to each shape.

mod contract;
mod fixtures;
mod frame;
mod line;
mod plane;

use geometry::{Frame, ParameterRange, Point3, Vector3};
use numeric::Tolerance;

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

/// A frame aligned with no model axis, away from the origin.
fn tilted_frame() -> Frame {
    Frame::new(
        Point3::new(10.0, -20.0, 30.0),
        Vector3::new(1.0, 2.0, 3.0),
        Vector3::new(1.0, 0.0, 0.0),
        Tolerance::default(),
    )
    .unwrap()
}

/// Model axes at the origin.
fn world_frame() -> Frame {
    Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        Tolerance::default(),
    )
    .unwrap()
}

/// NaN and infinity on each axis in turn.
fn non_finite_points() -> Vec<Point3> {
    [f64::NAN, f64::INFINITY, f64::NEG_INFINITY]
        .into_iter()
        .flat_map(|bad| {
            [
                Point3::new(bad, 0.0, 0.0),
                Point3::new(0.0, bad, 0.0),
                Point3::new(0.0, 0.0, bad),
            ]
        })
        .collect()
}

/// Extents on the other side of these linear tolerances than of the default,
/// so a constructor that ignored its argument would give the wrong answer.
/// Each is (extent, tolerance, whether the extent is long enough).
fn custom_tolerance_cases() -> [(f64, Tolerance, bool); 2] {
    let angular = Tolerance::default().angular();
    [
        (1e-3, Tolerance::new(1e-2, angular).unwrap(), false),
        (1e-7, Tolerance::new(1e-9, angular).unwrap(), true),
    ]
}

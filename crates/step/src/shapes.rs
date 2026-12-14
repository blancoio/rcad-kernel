//! What the exporter knows about curves and surfaces.
//!
//! This is the only module of the exporter that looks at records. A shape is
//! recognised by its record. One with no record, or with a record that export
//! cannot write yet, has no entity in the file, and is refused by name.

use crate::{ExportError, ShapeKind};
use geometry::{Curve, Point3, Surface, Vector3};
use numeric::Tolerance;
use records::{CurveRecord, FrameRecord, SurfaceRecord};
use topology::StableId;

/// An `AXIS2_PLACEMENT_3D`: where a shape is and which way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placement {
    pub origin: Point3,
    pub axis: Vector3,
    pub ref_direction: Vector3,
}

impl From<FrameRecord> for Placement {
    fn from(frame: FrameRecord) -> Self {
        Self {
            origin: frame.origin,
            axis: frame.z_axis,
            ref_direction: frame.x_axis,
        }
    }
}

/// A curve the file can hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CurveShape {
    /// A line through `origin` along the unit vector `direction`.
    Line {
        origin: Point3,
        direction: Vector3,
    },
    Circle {
        placement: Placement,
        radius: f64,
    },
}

/// A surface the file can hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SurfaceShape {
    Plane(Placement),
    Cylinder { placement: Placement, radius: f64 },
}

/// The curve's shape, or why export cannot write it. `id` is that of the edge
/// that holds the curve.
pub(crate) fn curve_shape(curve: &dyn Curve, id: StableId) -> Result<CurveShape, ExportError> {
    let record = CurveRecord::of(curve).ok_or(ExportError::NoRecord {
        kind: ShapeKind::Curve,
        id,
    })?;
    Ok(match record {
        CurveRecord::Line {
            origin, direction, ..
        } => CurveShape::Line { origin, direction },
        CurveRecord::Circle { frame, radius, .. } => CurveShape::Circle {
            placement: frame.into(),
            radius,
        },
        CurveRecord::Ellipse { .. } => {
            return Err(ExportError::Unsupported {
                kind: ShapeKind::Curve,
                shape: "Ellipse",
                id,
            });
        }
        CurveRecord::NurbsCurve { .. } => {
            return Err(ExportError::Unsupported {
                kind: ShapeKind::Curve,
                shape: "NurbsCurve",
                id,
            });
        }
    })
}

/// The surface's shape, or why export cannot write it. `id` is that of the
/// face that holds the surface.
pub(crate) fn surface_shape(
    surface: &dyn Surface,
    id: StableId,
) -> Result<SurfaceShape, ExportError> {
    let record = SurfaceRecord::of(surface).ok_or(ExportError::NoRecord {
        kind: ShapeKind::Surface,
        id,
    })?;
    Ok(match record {
        SurfaceRecord::Plane { frame, .. } => SurfaceShape::Plane(frame.into()),
        SurfaceRecord::Cylinder { frame, radius, .. } => SurfaceShape::Cylinder {
            placement: frame.into(),
            radius,
        },
        SurfaceRecord::Cone { .. } => {
            return Err(ExportError::Unsupported {
                kind: ShapeKind::Surface,
                shape: "Cone",
                id,
            });
        }
        SurfaceRecord::Torus { .. } => {
            return Err(ExportError::Unsupported {
                kind: ShapeKind::Surface,
                shape: "Torus",
                id,
            });
        }
        SurfaceRecord::NurbsSurface { .. } => {
            return Err(ExportError::Unsupported {
                kind: ShapeKind::Surface,
                shape: "NurbsSurface",
                id,
            });
        }
    })
}

/// Whether every surface is a plane, and all are the same plane: each one's
/// origin is less than `length_mm` from the first plane, and its normal is
/// parallel or antiparallel to the first's, within the default angular
/// tolerance.
pub(crate) fn on_one_plane(surfaces: &[SurfaceShape], length_mm: f64) -> bool {
    let Ok(tolerance) = Tolerance::new(length_mm, Tolerance::default().angular()) else {
        return false;
    };
    let mut planes = surfaces.iter().map(|s| match s {
        SurfaceShape::Plane(placement) => Some(placement),
        SurfaceShape::Cylinder { .. } => None,
    });
    let Some(Some(first)) = planes.next() else {
        return false;
    };
    planes.all(|plane| {
        plane.is_some_and(|p| {
            let angle = first
                .axis
                .cross(p.axis)
                .length()
                .atan2(first.axis.dot(p.axis));
            tolerance.is_parallel(angle)
                && tolerance.is_zero((p.origin - first.origin).dot(first.axis))
        })
    })
}

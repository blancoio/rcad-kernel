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

/// A spline curve, as its record holds it: knots as one flat list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SplineCurve {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub points: Vec<Point3>,
    pub weights: Vec<f64>,
}

/// A spline surface, as its record holds it: `v` runs fastest in `points`
/// and `weights`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SplineSurface {
    pub u_degree: usize,
    pub v_degree: usize,
    pub u_knots: Vec<f64>,
    pub v_knots: Vec<f64>,
    pub points: Vec<Point3>,
    pub weights: Vec<f64>,
}

/// An analytic curve the file can hold.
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

/// An analytic surface the file can hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SurfaceShape {
    Plane(Placement),
    Cylinder { placement: Placement, radius: f64 },
}

/// A curve export can write. The importer reads analytic shapes only, so
/// splines are kept out of [`CurveShape`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum WrittenCurve {
    Analytic(CurveShape),
    Spline(SplineCurve),
}

/// A surface export can write.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum WrittenSurface {
    Analytic(SurfaceShape),
    Spline(SplineSurface),
}

/// The curve's shape, or why export cannot write it. `id` is that of the edge
/// that holds the curve.
pub(crate) fn curve_shape(curve: &dyn Curve, id: StableId) -> Result<WrittenCurve, ExportError> {
    let record = CurveRecord::of(curve).ok_or(ExportError::NoRecord {
        kind: ShapeKind::Curve,
        id,
    })?;
    Ok(match record {
        CurveRecord::Line {
            origin, direction, ..
        } => WrittenCurve::Analytic(CurveShape::Line { origin, direction }),
        CurveRecord::Circle { frame, radius, .. } => WrittenCurve::Analytic(CurveShape::Circle {
            placement: frame.into(),
            radius,
        }),
        CurveRecord::Ellipse { .. } => {
            return Err(ExportError::Unsupported {
                kind: ShapeKind::Curve,
                shape: "Ellipse",
                id,
            });
        }
        CurveRecord::NurbsCurve {
            knots,
            control_points,
            weights,
        } => WrittenCurve::Spline(SplineCurve {
            degree: knots.degree,
            knots: knots.values,
            points: control_points,
            weights,
        }),
    })
}

/// The surface's shape, or why export cannot write it. `id` is that of the
/// face that holds the surface.
pub(crate) fn surface_shape(
    surface: &dyn Surface,
    id: StableId,
) -> Result<WrittenSurface, ExportError> {
    let record = SurfaceRecord::of(surface).ok_or(ExportError::NoRecord {
        kind: ShapeKind::Surface,
        id,
    })?;
    Ok(match record {
        SurfaceRecord::Plane { frame, .. } => {
            WrittenSurface::Analytic(SurfaceShape::Plane(frame.into()))
        }
        SurfaceRecord::Cylinder { frame, radius, .. } => {
            WrittenSurface::Analytic(SurfaceShape::Cylinder {
                placement: frame.into(),
                radius,
            })
        }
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
        SurfaceRecord::NurbsSurface {
            u_knots,
            v_knots,
            control_points,
            weights,
        } => WrittenSurface::Spline(SplineSurface {
            u_degree: u_knots.degree,
            v_degree: v_knots.degree,
            u_knots: u_knots.values,
            v_knots: v_knots.values,
            points: control_points,
            weights,
        }),
    })
}

/// Whether every surface is a plane, and all are the same plane: each one's
/// origin is less than `length_mm` from the first plane, and its normal is
/// parallel or antiparallel to the first's, within the default angular
/// tolerance.
pub(crate) fn on_one_plane(surfaces: &[WrittenSurface], length_mm: f64) -> bool {
    let Ok(tolerance) = Tolerance::new(length_mm, Tolerance::default().angular()) else {
        return false;
    };
    let mut planes = surfaces.iter().map(|s| match s {
        WrittenSurface::Analytic(SurfaceShape::Plane(placement)) => Some(placement),
        WrittenSurface::Analytic(SurfaceShape::Cylinder { .. }) | WrittenSurface::Spline(_) => None,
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

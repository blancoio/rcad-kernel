//! What the exporter knows about curves and surfaces.
//!
//! This is the only module that looks at records. A shape is recognised by
//! its record, and one with no record has no entity in the file. When the
//! records move to their own crate (task 23a) only this module changes.

use geometry::{Curve, Point3, Surface, Vector3};
use records::{CurveRecord, FrameRecord, SurfaceRecord};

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

/// The curve's shape, or `None` if it has no record.
pub(crate) fn curve_shape(curve: &dyn Curve) -> Option<CurveShape> {
    Some(match CurveRecord::of(curve)? {
        CurveRecord::Line {
            origin, direction, ..
        } => CurveShape::Line { origin, direction },
        CurveRecord::Circle { frame, radius, .. } => CurveShape::Circle {
            placement: frame.into(),
            radius,
        },
    })
}

/// The surface's shape, or `None` if it has no record.
pub(crate) fn surface_shape(surface: &dyn Surface) -> Option<SurfaceShape> {
    Some(match SurfaceRecord::of(surface)? {
        SurfaceRecord::Plane { frame, .. } => SurfaceShape::Plane(frame.into()),
        SurfaceRecord::Cylinder { frame, radius, .. } => SurfaceShape::Cylinder {
            placement: frame.into(),
            radius,
        },
    })
}

impl SurfaceShape {
    /// Whether faces on this surface alone can bound a volume.
    ///
    /// Written as a match with no catch-all arm so that adding a surface to
    /// the records fails to compile here, until someone decides: a plane or a
    /// cylinder never closes on itself, but a sphere or a torus does.
    fn can_enclose_alone(&self) -> bool {
        match self {
            Self::Plane(_) | Self::Cylinder { .. } => false,
        }
    }
}

/// Whether faces on these surfaces make a sheet and not a solid: all on one
/// surface, which cannot enclose a volume by itself.
pub(crate) fn is_sheet(surfaces: &[SurfaceShape]) -> bool {
    match surfaces.split_first() {
        Some((first, rest)) => !first.can_enclose_alone() && rest.iter().all(|s| s == first),
        None => false,
    }
}

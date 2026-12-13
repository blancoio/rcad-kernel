//! Records: plain data naming a shape, for saving and loading geometry.
//!
//! A record holds what the shape's constructor takes, not what the shape
//! stores, so building one goes through that constructor and its checks.
//! Nothing is checked when a record is made or read; everything is checked
//! when it is built. Shapes whose constructors normalize their input, such
//! as [`Line`]'s direction, come back equal within tolerance rather than bit
//! for bit.

use crate::{
    Circle, Circle2, Curve, Curve2, Cylinder, Frame, GeometryError, Line, Line2, ParameterRange,
    Plane, Point2, Point3, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::sync::Arc;

/// The bounds of a [`ParameterRange`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RangeRecord {
    pub start: f64,
    pub end: f64,
}

impl RangeRecord {
    fn build(self) -> Result<ParameterRange, GeometryError> {
        ParameterRange::new(self.start, self.end)
    }
}

impl From<ParameterRange> for RangeRecord {
    fn from(range: ParameterRange) -> Self {
        Self {
            start: range.start(),
            end: range.end(),
        }
    }
}

/// A [`Frame`], given as [`Frame::new`] takes it: `x_axis` is the hint.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FrameRecord {
    pub origin: Point3,
    pub z_axis: Vector3,
    pub x_axis: Vector3,
}

impl FrameRecord {
    fn build(self, tolerance: Tolerance) -> Result<Frame, GeometryError> {
        Frame::new(self.origin, self.z_axis, self.x_axis, tolerance)
    }
}

impl From<&Frame> for FrameRecord {
    fn from(frame: &Frame) -> Self {
        Self {
            origin: frame.origin(),
            z_axis: frame.z_axis(),
            x_axis: frame.x_axis(),
        }
    }
}

/// A [`Curve`] this crate can rebuild.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind"))]
pub enum CurveRecord {
    Line {
        origin: Point3,
        direction: Vector3,
        domain: RangeRecord,
    },
    Circle {
        frame: FrameRecord,
        radius: f64,
        domain: RangeRecord,
    },
}

impl CurveRecord {
    /// The curve this record names. Fails as its constructor would.
    pub fn build(
        &self,
        tolerance: Tolerance,
    ) -> Result<Arc<dyn Curve + Send + Sync>, GeometryError> {
        Ok(match *self {
            Self::Line {
                origin,
                direction,
                domain,
            } => Arc::new(Line::new(origin, direction, domain.build()?, tolerance)?),
            Self::Circle {
                frame,
                radius,
                domain,
            } => {
                let frame = frame.build(tolerance)?;
                Arc::new(Circle::new(frame, radius, domain.build()?, tolerance)?)
            }
        })
    }
}

/// A [`Surface`] this crate can rebuild.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind"))]
pub enum SurfaceRecord {
    Plane {
        frame: FrameRecord,
        u_domain: RangeRecord,
        v_domain: RangeRecord,
    },
    Cylinder {
        frame: FrameRecord,
        radius: f64,
        u_domain: RangeRecord,
        v_domain: RangeRecord,
    },
}

impl SurfaceRecord {
    /// The surface this record names. Fails as its constructor would.
    pub fn build(
        &self,
        tolerance: Tolerance,
    ) -> Result<Arc<dyn Surface + Send + Sync>, GeometryError> {
        Ok(match *self {
            Self::Plane {
                frame,
                u_domain,
                v_domain,
            } => {
                let frame = frame.build(tolerance)?;
                let (u, v) = (u_domain.build()?, v_domain.build()?);
                Arc::new(Plane::new(frame, u, v, tolerance)?)
            }
            Self::Cylinder {
                frame,
                radius,
                u_domain,
                v_domain,
            } => {
                let frame = frame.build(tolerance)?;
                let (u, v) = (u_domain.build()?, v_domain.build()?);
                Arc::new(Cylinder::new(frame, radius, u, v, tolerance)?)
            }
        })
    }
}

/// A [`Curve2`] this crate can rebuild. Its constructors normalize nothing,
/// so it comes back bit for bit.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind"))]
pub enum Curve2Record {
    Line2 {
        origin: Point2,
        velocity: Vector2,
        domain: RangeRecord,
    },
    Circle2 {
        centre: Point2,
        start: Vector2,
        winding: Winding,
        domain: RangeRecord,
    },
}

impl Curve2Record {
    /// The p-curve this record names. Fails as its constructor would.
    pub fn build(&self) -> Result<Arc<dyn Curve2 + Send + Sync>, GeometryError> {
        Ok(match *self {
            Self::Line2 {
                origin,
                velocity,
                domain,
            } => Arc::new(Line2::new(origin, velocity, domain.build()?)?),
            Self::Circle2 {
                centre,
                start,
                winding,
                domain,
            } => Arc::new(Circle2::new(centre, start, winding, domain.build()?)?),
        })
    }
}

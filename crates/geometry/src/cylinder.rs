use crate::{
    BoundingBox, Circle, Curve, Frame, GeometryError, ParameterRange, Point3, RigidTransform,
    Surface, SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use std::any::Any;
use std::sync::Arc;

/// The lateral surface of a circular cylinder, or a strip of it,
/// `S(u, v) = C(u) + v * z_axis` where `C` is the [`Circle`] of the same
/// frame and radius.
///
/// `u` is an angle in radians and `v` a signed distance in millimetres. The
/// normal points away from the axis.
///
/// # Seam
///
/// Over a full turn, `u = start` and `u = end` are the same line in model
/// space: the seam. The surface does not hide it. Its domain is an ordinary
/// closed interval, parameters are never wrapped, and the two sides are
/// distinct parameter values whose points agree up to rounding. A face
/// covering the full turn therefore needs an edge along the seam, used once
/// from each side with its own p-curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cylinder {
    /// The cross-section at `v = 0`, which `v_domain` need not contain.
    section: Circle,
    v_domain: ParameterRange,
}

impl Cylinder {
    /// The frame whose z axis is the cylinder's axis, with its origin on the
    /// section at `v = 0`.
    pub fn frame(&self) -> &Frame {
        self.section.frame()
    }

    /// The radius.
    pub fn radius(&self) -> f64 {
        self.section.radius()
    }

    /// The part of the cylinder about the frame's z axis that the domains
    /// cover; [`ParameterRange::FULL_TURN`] in `u` to go all the way round.
    ///
    /// Fails if `radius` is negative or not finite, `u_domain` is longer than
    /// a full turn or reaches past [`ParameterRange::MAX_ANGLE`], or the radius, the arc's length or the height is zero
    /// within `tolerance`.
    pub fn new(
        frame: Frame,
        radius: f64,
        u_domain: ParameterRange,
        v_domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        v_domain.check_extent(tolerance)?;
        Ok(Self {
            section: Circle::new(frame, radius, u_domain, tolerance)?,
            v_domain,
        })
    }

    fn axis(&self) -> Vector3 {
        self.section.frame().z_axis()
    }
}

impl Surface for Cylinder {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn u_domain(&self) -> ParameterRange {
        self.section.domain()
    }

    fn v_domain(&self) -> ParameterRange {
        self.v_domain
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.v_domain.check(v)?;
        (self.section.evaluate(u)? + self.axis() * v).finite()
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        let point = self.evaluate(u, v)?;
        SurfaceDerivatives::from_fn(point, order, |i, j| match (i, j) {
            (i, 0) => self.section.derivative(u, i),
            (0, 1) => self.axis(),
            _ => Vector3::ZERO,
        })
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.u_domain().check(u)?;
        self.v_domain.check(v)?;
        Ok(self.section.radial(u))
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        let section = self.section.bounding_box()?;
        let rim = |v: f64| {
            let offset = self.axis() * v;
            BoundingBox::from_corners(
                (section.min() + offset).finite()?,
                (section.max() + offset).finite()?,
            )
        };
        Ok(rim(self.v_domain.start())?.union(rim(self.v_domain.end())?))
    }

    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Surface + Send + Sync>, GeometryError> {
        Ok(Arc::new(Self {
            section: self.section.moved_circle(transform)?,
            ..*self
        }))
    }
}

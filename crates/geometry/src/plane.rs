use crate::{
    BoundingBox, Frame, GeometryError, ParameterRange, Point3, RigidTransform, Surface,
    SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use std::any::Any;
use std::sync::Arc;

/// A flat rectangle, `S(u, v) = origin + u * x_axis + v * y_axis` in its
/// frame, with the frame's z axis as its normal.
///
/// The axes are unit length, so `u` and `v` are signed distances in
/// millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    frame: Frame,
    u_domain: ParameterRange,
    v_domain: ParameterRange,
}

impl Plane {
    /// The frame whose origin is the plane's `(0, 0)` and whose z axis is the
    /// normal.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// Fails if either side of the rectangle is zero within `tolerance`.
    pub fn new(
        frame: Frame,
        u_domain: ParameterRange,
        v_domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        u_domain.check_extent(tolerance)?;
        v_domain.check_extent(tolerance)?;
        Ok(Self {
            frame,
            u_domain,
            v_domain,
        })
    }
}

impl Surface for Plane {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn u_domain(&self) -> ParameterRange {
        self.u_domain
    }

    fn v_domain(&self) -> ParameterRange {
        self.v_domain
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.u_domain.check(u)?;
        self.v_domain.check(v)?;
        (self.frame.origin() + self.frame.x_axis() * u + self.frame.y_axis() * v).finite()
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        let point = self.evaluate(u, v)?;
        SurfaceDerivatives::from_fn(point, order, |i, j| match (i, j) {
            (1, 0) => self.frame.x_axis(),
            (0, 1) => self.frame.y_axis(),
            _ => Vector3::ZERO,
        })
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.u_domain.check(u)?;
        self.v_domain.check(v)?;
        Ok(self.frame.z_axis())
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        let (u, v) = (self.u_domain, self.v_domain);
        let diagonal = BoundingBox::from_corners(
            self.evaluate(u.start(), v.start())?,
            self.evaluate(u.end(), v.end())?,
        )?;
        let other_diagonal = BoundingBox::from_corners(
            self.evaluate(u.start(), v.end())?,
            self.evaluate(u.end(), v.start())?,
        )?;
        Ok(diagonal.union(other_diagonal))
    }

    fn moved(
        &self,
        transform: &RigidTransform,
    ) -> Result<Arc<dyn Surface + Send + Sync>, GeometryError> {
        Ok(Arc::new(Self {
            frame: transform.apply_frame(&self.frame)?,
            ..*self
        }))
    }
}

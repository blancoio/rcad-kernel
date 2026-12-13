use crate::{Frame, GeometryError, Point3, Vector3};

/// A rotation followed by a translation: the map that takes the world frame
/// onto `frame`. A point `p` goes to
/// `frame.origin() + (x_axis * p.x + y_axis * p.y + z_axis * p.z)`.
///
/// Never a mirror or a scaling: a [`Frame`] is always right-handed and
/// orthonormal, so a transform built from one is too.
///
/// The only error a move can give is [`GeometryError::Overflow`], for a
/// result too large for an `f64`. The axes of a composed or inverted
/// transform are rebuilt to be orthonormal again, so they do not drift over
/// a long chain; the positions do accumulate rounding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidTransform {
    frame: Frame,
}

impl RigidTransform {
    /// The transform that leaves every point where it is.
    pub const IDENTITY: RigidTransform = RigidTransform {
        frame: Frame::raw(
            Point3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
        ),
    };

    /// The transform taking the world frame onto `frame`. It cannot fail: a
    /// `Frame` is already valid.
    pub fn new(frame: Frame) -> Self {
        Self { frame }
    }

    /// The frame the world frame is taken onto: its origin is the
    /// translation and its axes are the columns of the rotation.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// `p` moved: rotated, then translated.
    ///
    /// Fails with [`GeometryError::Overflow`] if a coordinate of the result
    /// is too large for an `f64`.
    pub fn apply_point(&self, p: Point3) -> Result<Point3, GeometryError> {
        let rotated = self.rotate(Vector3::new(p.x, p.y, p.z));
        (self.frame.origin() + rotated).finite()
    }

    /// `v` rotated. A vector has no position, so the translation is left
    /// out.
    ///
    /// Fails with [`GeometryError::Overflow`] if a component of the result
    /// is too large for an `f64`.
    pub fn apply_vector(&self, v: Vector3) -> Result<Vector3, GeometryError> {
        finite_vector(self.rotate(v))
    }

    /// `f` moved: its origin as a point, its axes as vectors, then the axes
    /// rebuilt so that they stay orthonormal.
    ///
    /// Fails with [`GeometryError::Overflow`] as [`apply_point`] and
    /// [`apply_vector`] do.
    ///
    /// [`apply_point`]: RigidTransform::apply_point
    /// [`apply_vector`]: RigidTransform::apply_vector
    pub fn apply_frame(&self, f: &Frame) -> Result<Frame, GeometryError> {
        let origin = self.apply_point(f.origin())?;
        let z = self.apply_vector(f.z_axis())?;
        let x = self.apply_vector(f.x_axis())?;
        // Rotated unit axes are unit to within rounding, so the rebuild
        // cannot find a zero or non-finite direction: its error is not
        // reachable and is passed on, not mapped.
        Frame::rebuilt(origin, z, x)
    }

    /// The transform that does `first`, then `self`:
    /// `a.compose(&b).apply_point(p)` is `a.apply_point(b.apply_point(p)?)`
    /// up to rounding.
    ///
    /// Fails with [`GeometryError::Overflow`] if the translation or an axis
    /// is too large for an `f64`.
    pub fn compose(&self, first: &RigidTransform) -> Result<RigidTransform, GeometryError> {
        self.apply_frame(first.frame()).map(Self::new)
    }

    /// The transform that undoes this one.
    ///
    /// Fails with [`GeometryError::Overflow`] if the translation is too
    /// large for an `f64`.
    pub fn inverse(&self) -> Result<RigidTransform, GeometryError> {
        let (x, y, z) = (
            self.frame.x_axis(),
            self.frame.y_axis(),
            self.frame.z_axis(),
        );
        let o = self.frame.origin();
        let o = Vector3::new(o.x, o.y, o.z);
        // The rotation's inverse is its transpose: the rows of [x y z] are
        // the new axes.
        let origin = Point3::new(-o.dot(x), -o.dot(y), -o.dot(z)).finite()?;
        Frame::rebuilt(
            origin,
            Vector3::new(x.z, y.z, z.z),
            Vector3::new(x.x, y.x, z.x),
        )
        .map(Self::new)
    }

    /// `x_axis * v.x + y_axis * v.y + z_axis * v.z`, summed left to right.
    fn rotate(&self, v: Vector3) -> Vector3 {
        self.frame.x_axis() * v.x + self.frame.y_axis() * v.y + self.frame.z_axis() * v.z
    }
}

fn finite_vector(v: Vector3) -> Result<Vector3, GeometryError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(v)
    } else {
        Err(GeometryError::Overflow)
    }
}

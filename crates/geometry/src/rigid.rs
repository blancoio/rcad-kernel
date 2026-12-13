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
        let o = self.frame.origin();
        let p = [p.x, p.y, p.z];
        let row = |k| self.row(k);
        Point3::new(
            offset_sum(o.x, row(0), p),
            offset_sum(o.y, row(1), p),
            offset_sum(o.z, row(2), p),
        )
        .finite()
    }

    /// `v` rotated. A vector has no position, so the translation is left
    /// out.
    ///
    /// Fails with [`GeometryError::Overflow`] if a component of the result
    /// is too large for an `f64`.
    pub fn apply_vector(&self, v: Vector3) -> Result<Vector3, GeometryError> {
        let v = [v.x, v.y, v.z];
        finite_vector(Vector3::new(
            sum(self.row(0), v),
            sum(self.row(1), v),
            sum(self.row(2), v),
        ))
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
        let o = [o.x, o.y, o.z];
        // The rotation's inverse is its transpose: the rows of [x y z] are
        // the new axes, and the new origin is `-(o.x_axis, o.y_axis, o.z_axis)`.
        let origin = Point3::new(
            -sum([x.x, x.y, x.z], o),
            -sum([y.x, y.y, y.z], o),
            -sum([z.x, z.y, z.z], o),
        )
        .finite()?;
        Frame::rebuilt(
            origin,
            Vector3::new(x.z, y.z, z.z),
            Vector3::new(x.x, y.x, z.x),
        )
        .map(Self::new)
    }

    /// Row `k` of the rotation, whose columns are the axes.
    fn row(&self, k: usize) -> [f64; 3] {
        let (x, y, z) = (
            self.frame.x_axis(),
            self.frame.y_axis(),
            self.frame.z_axis(),
        );
        match k {
            0 => [x.x, y.x, z.x],
            1 => [x.y, y.y, z.y],
            _ => [x.z, y.z, z.z],
        }
    }
}

/// `w[0] * p[0] + w[1] * p[1] + w[2] * p[2]`, summed left to right.
fn dot3(w: [f64; 3], p: [f64; 3]) -> f64 {
    w[0] * p[0] + w[1] * p[1] + w[2] * p[2]
}

/// `dot3(w, p)`, without overflowing in a partial sum when the whole sum is
/// finite.
///
/// The plain sum comes first, so a finite result is the same bits as before.
/// Only if it is not finite is the sum redone with `p` scaled by 1/4 and the
/// result scaled back by 4. The weights are components of unit axes, at most
/// 1 to within rounding, so every partial sum of the scaled terms (and the
/// scaled offset) stays under `MAX`, and scaling by a power of two is
/// exact away from the subnormals, so each rounding is the one the plain sum
/// would make with no overflow. The scaling back overflows exactly when the
/// rounded result does. A component that overflowed has a term near `MAX`, so a
/// tiny term that the scaling makes subnormal is far below its last bit.
fn sum(w: [f64; 3], p: [f64; 3]) -> f64 {
    let plain = dot3(w, p);
    if plain.is_finite() {
        return plain;
    }
    dot3(w, p.map(|c| c * 0.25)) * 4.0
}

/// `o + dot3(w, p)`, overflow-safe in the same way as [`sum`]: the offset
/// is inside the scaled sum, since it can bring a rotated sum past `MAX`
/// back into range.
fn offset_sum(o: f64, w: [f64; 3], p: [f64; 3]) -> f64 {
    let plain = o + dot3(w, p);
    if plain.is_finite() {
        return plain;
    }
    (o * 0.25 + dot3(w, p.map(|c| c * 0.25))) * 4.0
}

fn finite_vector(v: Vector3) -> Result<Vector3, GeometryError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(v)
    } else {
        Err(GeometryError::Overflow)
    }
}

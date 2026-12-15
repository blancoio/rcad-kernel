use crate::circle::{arc_bounding_box, unit_circle_derivative};
use crate::parameter_range::check_extent;
use crate::{
    BoundingBox, Frame, GeometryError, ParameterRange, Point3, RigidTransform, Surface,
    SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use std::any::Any;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// A sphere, or a patch of one,
/// `S(u, v) = origin + radius * (cos(v) * (cos(u) * x_axis + sin(u) * y_axis) + sin(v) * z_axis)`.
///
/// `u` is the longitude, an angle in radians counter-clockwise about the
/// frame's z axis, and `v` the latitude in `[-pi/2, pi/2]`, from the equator
/// towards `+z`. The poles are on the z axis, at `v = -pi/2` and `v = pi/2`.
///
/// The normal is `(S - origin) / radius`: it points away from the centre.
///
/// # Poles
///
/// The domain may end at a pole, and never goes past one: a latitude beyond
/// `pi/2` is the same sphere again, traversed the other way, so it is refused.
/// The normal is undefined wherever `radius * cos(v)`, the radius of the
/// circle of latitude, is at most the linear tolerance given to
/// [`Sphere::new`]. That is not an exact comparison with the pole, since
/// `cos(pi/2)` is not zero in `f64`. The sphere stores the tolerance, so two
/// spheres that differ only in it are not equal.
///
/// # Seam
///
/// As for a [`Cylinder`](crate::Cylinder): over a full turn, `u = start` and
/// `u = end` are two parameter values of one meridian in model space, and the
/// surface does not hide it. Likewise every `u` is the same point at a pole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sphere {
    frame: Frame,
    radius: f64,
    u_domain: ParameterRange,
    v_domain: ParameterRange,
    /// The linear tolerance, for the undefined normal.
    linear: f64,
}

impl Sphere {
    /// The part of the sphere about the frame's origin that the domains cover;
    /// [`ParameterRange::FULL_TURN`] in `u` and `[-pi/2, pi/2]` in `v` for the
    /// whole sphere.
    ///
    /// Fails, in this order:
    /// 1. [`InvalidRadius`](GeometryError::InvalidRadius): `radius` is
    ///    negative or not finite.
    /// 2. [`AngleOutOfRange`](GeometryError::AngleOutOfRange) or
    ///    [`ExceedsFullTurn`](GeometryError::ExceedsFullTurn): `u_domain`, as
    ///    for a [`Circle`](crate::Circle).
    /// 3. [`LatitudeOutOfRange`](GeometryError::LatitudeOutOfRange): an end of
    ///    `v_domain` is past a pole. At the pole is accepted, and not one
    ///    float past it.
    /// 4. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    radius is below the linear tolerance, which includes zero.
    /// 5. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    meridian arc, `radius * v_domain.length()`, is below it.
    /// 6. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    widest circle of latitude on the face is at most the tolerance, so
    ///    that the normal is undefined everywhere. That circle has the radius
    ///    of the sphere if `v_domain` holds the equator, and otherwise
    ///    `radius * cos(v)` at the end nearer to it.
    /// 7. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    arc along that circle, its radius times the length of `u_domain`,
    ///    is below the tolerance.
    /// 8. [`Overflow`](GeometryError::Overflow): twice the radius, the width
    ///    of the box of a whole sphere, is not finite, or the box is not.
    pub fn new(
        frame: Frame,
        radius: f64,
        u_domain: ParameterRange,
        v_domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(GeometryError::InvalidRadius { radius });
        }
        u_domain.check_at_most_full_turn()?;
        if v_domain.start() < -FRAC_PI_2 || v_domain.end() > FRAC_PI_2 {
            return Err(GeometryError::LatitudeOutOfRange { domain: v_domain });
        }
        check_extent(radius, tolerance)?;
        check_extent(radius * v_domain.length(), tolerance)?;
        let widest = if v_domain.start() <= 0.0 && v_domain.end() >= 0.0 {
            radius
        } else {
            radius * v_domain.start().cos().max(v_domain.end().cos())
        };
        let linear = tolerance.linear();
        // At most the tolerance, the normal is undefined on the whole face.
        if widest <= linear {
            return Err(GeometryError::ExtentBelowTolerance { extent: widest });
        }
        check_extent(widest * u_domain.length(), tolerance)?;
        if !(radius * 2.0).is_finite() {
            return Err(GeometryError::Overflow);
        }
        let sphere = Self {
            frame,
            radius,
            u_domain,
            v_domain,
            linear,
        };
        sphere.bounding_box()?;
        Ok(sphere)
    }

    /// The frame whose origin is the centre and whose z axis runs through the
    /// poles.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The radius of the sphere.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The unit vector from the axis towards the surface at `u`.
    fn radial(&self, u: f64) -> Vector3 {
        let (sin, cos) = u.sin_cos();
        self.frame.x_axis() * cos + self.frame.y_axis() * sin
    }

    /// The position at `(u, v)`, whether or not it is in the domain.
    fn point_at(&self, u: f64, v: f64) -> Point3 {
        let (sin, cos) = v.sin_cos();
        self.frame.origin()
            + self.radial(u) * (self.radius * cos)
            + self.frame.z_axis() * (self.radius * sin)
    }
}

impl Surface for Sphere {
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
        self.point_at(u, v).finite()
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        let point = self.evaluate(u, v)?;
        let (x, y, z) = (
            self.frame.x_axis(),
            self.frame.y_axis(),
            self.frame.z_axis(),
        );
        // The `i`-th derivative of the radial direction in `u` is a turn of
        // it; the `j`-th of `(cos v, sin v)` multiplies it, and the pole
        // component has no `u` in it.
        SurfaceDerivatives::from_fn(point, order, |i, j| {
            let (cos, sin) = unit_circle_derivative(v, j);
            let (rx, ry) = unit_circle_derivative(u, i);
            let radial = (x * rx + y * ry) * (self.radius * cos);
            if i == 0 {
                radial + z * (self.radius * sin)
            } else {
                radial
            }
        })
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.u_domain.check(u)?;
        self.v_domain.check(v)?;
        if self.radius * v.cos() <= self.linear {
            return Err(GeometryError::UndefinedNormal { u, v });
        }
        let (sin, cos) = v.sin_cos();
        Ok(self.radial(u) * cos + self.frame.z_axis() * sin)
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        let (x, y, z) = (
            self.frame.x_axis(),
            self.frame.y_axis(),
            self.frame.z_axis(),
        );
        // As for a torus: along a model axis the surface is `cos(v)` times
        // `x * cos(u) + y * sin(u)`, plus a term in `v` alone, and `cos(v)` is
        // not negative on the domain. So in `u` it is extreme only at
        // `atan2(y, x)` and half a turn later, whatever `v` is. Every extreme
        // of the patch is then on a rim at an end of `v`, or on a meridian at
        // one of those `u` or at an end of `u`. Each is an arc of a circle
        // whose box is exact.
        let (start, end) = (self.u_domain.start(), self.u_domain.end());
        let mut meridians = vec![start, end];
        for peak in [y.x.atan2(x.x), y.y.atan2(x.y), y.z.atan2(x.z)] {
            for extreme in [peak, peak + PI] {
                // Its first occurrence at or after the start. Rounding can
                // only misplace one that is next to an end, which is in the
                // list already.
                let u = extreme + ((start - extreme) / TAU).ceil() * TAU;
                if u <= end {
                    meridians.push(u);
                }
            }
        }
        let rim = |v: f64| arc_bounding_box(self.u_domain, x, y, |u| self.point_at(u, v));
        let mut bounds = rim(self.v_domain.start())?.union(rim(self.v_domain.end())?);
        for u in meridians {
            let meridian =
                arc_bounding_box(self.v_domain, self.radial(u), z, |v| self.point_at(u, v))?;
            bounds = bounds.union(meridian);
        }
        Ok(bounds)
    }

    /// Only the frame changes. The radius, domains and the stored linear
    /// tolerance do not depend on where the sphere is, so the normal is
    /// undefined at the same parameters as before.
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

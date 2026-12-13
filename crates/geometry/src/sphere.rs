use crate::circle::unit_circle_derivative;
use crate::parameter_range::check_extent;
use crate::{
    BoundingBox, Frame, GeometryError, ParameterRange, Point3, Surface, SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use std::any::Any;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A sphere, or a patch of one,
/// `S(u, v) = origin + radius * (cos(v) * (cos(u) * x_axis + sin(u) * y_axis) + sin(v) * z_axis)`
/// in its frame.
///
/// `u` is the longitude, an angle in radians counter-clockwise about the
/// frame's z axis from its x axis. `v` is the latitude, an angle in radians
/// from the x-y plane towards the z axis, in `[-pi/2, pi/2]`. The frame's
/// origin is the centre, and its z axis points to the north pole,
/// `v = pi/2`. The normal points away from the centre.
///
/// # Poles
///
/// The poles are `v = -pi/2` and `v = pi/2`. At a pole every `u` is one
/// point. The normal is undefined wherever the ring of latitude `v` has a
/// radius, `radius * cos(v)`, of at most the linear tolerance given to
/// [`Sphere::new`]. `cos(pi/2)` is `6.1e-17` in `f64`, not zero, so a pole
/// is within the tolerance for a radius up to about `1.6e11` mm. The sphere
/// stores that tolerance, so two spheres that differ only in it are not
/// equal.
///
/// # Seam
///
/// As for a [`Cylinder`](crate::Cylinder): over a full turn, `u = start` and
/// `u = end` are two parameter values of one meridian in model space, and the
/// surface does not hide it.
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
    /// The part of the sphere about the frame's origin that the domains
    /// cover; [`ParameterRange::FULL_TURN`] in `u` and `[-pi/2, pi/2]` in `v`
    /// to go all the way round.
    ///
    /// Fails, in this order:
    /// 1. [`InvalidRadius`](GeometryError::InvalidRadius): `radius` is
    ///    negative or not finite.
    /// 2. [`AngleOutOfRange`](GeometryError::AngleOutOfRange) or
    ///    [`ExceedsFullTurn`](GeometryError::ExceedsFullTurn): `u_domain`, as
    ///    for a [`Circle`](crate::Circle).
    /// 3. [`LatitudeOutOfRange`](GeometryError::LatitudeOutOfRange):
    ///    `v_domain` starts below `-pi/2` or ends above `pi/2`. Exactly at a
    ///    pole is accepted, and one float past it is not.
    /// 4. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance):
    ///    - the radius is below the linear tolerance;
    ///    - the meridian arc, `radius * v_domain.length()`, is below it;
    ///    - the widest ring on the face, `radius * cos(v)` at the latitude
    ///      nearest the equator, is at most it, so that the normal is
    ///      undefined on the whole face; or
    ///    - the longest parallel arc, that ring's radius times the length of
    ///      `u_domain`, is below it.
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
        let linear = tolerance.linear();
        check_extent(radius, tolerance)?;
        check_extent(radius * v_domain.length(), tolerance)?;
        // The ring nearest the equator is the widest. It is computed as
        // `ring_radius` does, so that the two agree to the bit.
        let widest = radius * nearest_to_equator(v_domain).cos();
        if widest <= linear {
            return Err(GeometryError::ExtentBelowTolerance { extent: widest });
        }
        check_extent(widest * u_domain.length(), tolerance)?;
        Ok(Self {
            frame,
            radius,
            u_domain,
            v_domain,
            linear,
        })
    }

    /// The frame whose origin is the centre and whose z axis points to the
    /// north pole.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The radius, as given.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The radius of the ring of latitude `v`, `radius * cos(v)`. At a pole
    /// it is about `1e-16` times the radius, not zero.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] if `v` is outside
    /// the domain.
    pub fn ring_radius(&self, v: f64) -> Result<f64, GeometryError> {
        self.v_domain.check(v)?;
        Ok(self.radius * v.cos())
    }

    /// The unit vector from the axis towards the surface at `u`.
    fn radial(&self, u: f64) -> Vector3 {
        let (sin, cos) = u.sin_cos();
        self.frame.x_axis() * cos + self.frame.y_axis() * sin
    }

    /// The unit vector from the centre to the surface at `(u, v)`, whether or
    /// not it is in the domain.
    fn direction_at(&self, u: f64, v: f64) -> Vector3 {
        let (sin, cos) = v.sin_cos();
        self.radial(u) * cos + self.frame.z_axis() * sin
    }

    /// The position at `(u, v)`, whether or not it is in the domain.
    fn point_at(&self, u: f64, v: f64) -> Point3 {
        self.frame.origin() + self.direction_at(u, v) * self.radius
    }
}

/// The latitude of `range` nearest the equator: 0 if it holds the equator.
fn nearest_to_equator(range: ParameterRange) -> f64 {
    let (start, end) = (range.start(), range.end());
    if start <= 0.0 && 0.0 <= end {
        0.0
    } else if start > 0.0 {
        start
    } else {
        end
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
        let (x, y) = (self.frame.x_axis(), self.frame.y_axis());
        // Each differentiation turns (cos, sin) a quarter turn, so the
        // derivatives are the same expression with the components swapped.
        // `v` carries `cos` and `sin` of the latitude's derivative, `u` those
        // of the longitude's, which only the horizontal part depends on.
        SurfaceDerivatives::from_fn(point, order, |i, j| {
            let (c, s) = unit_circle_derivative(v, j);
            let (cu, su) = unit_circle_derivative(u, i);
            let horizontal = (x * cu + y * su) * c;
            if i == 0 {
                (horizontal + self.frame.z_axis() * s) * self.radius
            } else {
                horizontal * self.radius
            }
        })
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.u_domain.check(u)?;
        let ring = self.ring_radius(v)?;
        if ring <= self.linear {
            return Err(GeometryError::UndefinedNormal { u, v });
        }
        Ok(self.direction_at(u, v))
    }

    /// The box of the points where each coordinate is largest or smallest.
    ///
    /// The patch is an arc of meridian turned about the axis. Along a model
    /// axis, whose components in the frame are `(a, b, c)`, a coordinate is
    /// `o + R * (cos(v) * h(u) + c * sin(v))` with `h(u) = a cos(u) + b sin(u)`
    /// and `cos(v)` at least zero on the domain. For a fixed `v` it is
    /// extreme in `u` where `h` is, which is at the two angles half a turn
    /// apart given by `atan2(b, a)`, or at an end of `u_domain`. For a fixed
    /// `u` it is extreme in `v` at `atan2(c, h(u))` or half a turn from it,
    /// or at an end of `v_domain`. Every extreme of the patch is at one of
    /// those, so the box of those points inside the domains is exact.
    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        let (start, end) = (self.u_domain.start(), self.u_domain.end());
        let (low, high) = (self.v_domain.start(), self.v_domain.end());
        let first = self.point_at(start, low).finite()?;
        let mut bounds = BoundingBox::from_corners(first, first)?;
        let (x, y, z) = (
            self.frame.x_axis(),
            self.frame.y_axis(),
            self.frame.z_axis(),
        );
        for (a, b, c) in [(x.x, y.x, z.x), (x.y, y.y, z.y), (x.z, y.z, z.z)] {
            let mut longitudes = vec![start, end];
            let peak = b.atan2(a);
            for extreme in [peak, peak + PI] {
                // Its first occurrence at or after the start. Rounding can
                // only misplace one that is next to an end of the domain,
                // where the surface is flat in `u` and the end itself is
                // included.
                let u = extreme + ((start - extreme) / TAU).ceil() * TAU;
                if u <= end {
                    longitudes.push(u);
                }
            }
            for u in longitudes {
                let h = a * u.cos() + b * u.sin();
                let best = c.atan2(h);
                // The same holds in `v`: a miss next to an end is flat.
                for v in [low, high, best, best + PI, best - PI] {
                    if low <= v && v <= high {
                        let p = self.point_at(u, v).finite()?;
                        bounds = bounds.union(BoundingBox::from_corners(p, p)?);
                    }
                }
            }
        }
        Ok(bounds)
    }
}

use crate::circle::{arc_bounding_box, unit_circle_derivative};
use crate::parameter_range::check_extent;
use crate::{
    BoundingBox, Frame, GeometryError, ParameterRange, Point3, RigidTransform, Surface,
    SurfaceDerivatives, Vector3,
};
use numeric::Tolerance;
use std::any::Any;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// A torus, or a patch of one,
/// `S(u, v) = origin + (R + r * cos(v)) * (cos(u) * x_axis + sin(u) * y_axis) + r * sin(v) * z_axis`
/// with `R` the major radius and `r` the minor radius.
///
/// `u` is an angle in radians, counter-clockwise about the frame's z axis: it
/// goes round the ring. `v` is an angle round the tube: `v = 0` is the
/// outermost circle, `v = pi / 2` the top, towards `+z`, and `v = pi` the
/// innermost circle. The normal is `cos(v) * radial + sin(v) * z_axis`: it
/// points away from the centre line of the tube.
///
/// # The axis
///
/// The distance from the axis at `v` is `R + r * cos(v)`. The torus refuses a
/// domain on which that distance is at most the linear tolerance given to
/// [`Torus::new`], so a torus accepted never touches its axis or crosses
/// itself, and its normal is defined everywhere. This is why the torus stores
/// no tolerance.
///
/// Where the domain reaches the inner part, `R - r` must be above the
/// tolerance: a distance exactly equal to it is refused. That is the opposite
/// of the usual extent rule, where a length exactly equal to the tolerance is
/// accepted, because the normal rule treats a circle of that radius as a
/// point. Where the domain stays on the outer part, off the axis by more than
/// the tolerance, `r` may equal or exceed `R`, as for a rounded end of a
/// shaft.
///
/// # Seams
///
/// There can be one in each direction. Over a full turn in `u` or in `v`,
/// the two ends are two parameter values of one circle in model space, and
/// the surface does not hide it. A whole torus is a face with one vertex, two
/// edges and one face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Torus {
    frame: Frame,
    major_radius: f64,
    minor_radius: f64,
    u_domain: ParameterRange,
    v_domain: ParameterRange,
}

impl Torus {
    /// The part of the torus about the frame's z axis that the domains cover;
    /// [`ParameterRange::FULL_TURN`] in both to go all the way round.
    ///
    /// Fails, in this order:
    /// 1. [`InvalidRadius`](GeometryError::InvalidRadius): `major_radius`, then
    ///    `minor_radius`, is negative or not finite.
    /// 2. [`AngleOutOfRange`](GeometryError::AngleOutOfRange) or
    ///    [`ExceedsFullTurn`](GeometryError::ExceedsFullTurn): `u_domain`, then
    ///    `v_domain`, as for a [`Circle`](crate::Circle).
    /// 3. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance):
    ///    `major_radius`, then `minor_radius`, is below the linear tolerance.
    ///    Exactly at it is accepted.
    /// 4. [`Overflow`](GeometryError::Overflow): `major_radius + minor_radius`
    ///    is not finite.
    /// 5. [`TorusReachesAxis`](GeometryError::TorusReachesAxis): the smallest
    ///    distance from the axis over `v_domain` is at most the linear
    ///    tolerance. Exactly at it is refused, the opposite of rules 3 and 6;
    ///    see the type's documentation. The distance is
    ///    reported, negative where the domain crosses the axis.
    /// 6. [`ExtentBelowTolerance`](GeometryError::ExtentBelowTolerance): the
    ///    arc length of `v_domain` at the minor radius, `minor_radius` times
    ///    its length, is below the linear tolerance; then that of `u_domain` at
    ///    the largest distance from the axis over `v_domain`. Exactly at it is
    ///    accepted.
    ///
    /// A domain shifted by whole turns decides as the unshifted one does.
    /// Radii of zero pass rule 1 and are refused by rule 3: a torus with no
    /// major radius is a sphere, which is its own shape.
    pub fn new(
        frame: Frame,
        major_radius: f64,
        minor_radius: f64,
        u_domain: ParameterRange,
        v_domain: ParameterRange,
        tolerance: Tolerance,
    ) -> Result<Self, GeometryError> {
        for radius in [major_radius, minor_radius] {
            if !radius.is_finite() || radius < 0.0 {
                return Err(GeometryError::InvalidRadius { radius });
            }
        }
        u_domain.check_at_most_full_turn()?;
        v_domain.check_at_most_full_turn()?;
        check_extent(major_radius, tolerance)?;
        check_extent(minor_radius, tolerance)?;
        if !(major_radius + minor_radius).is_finite() {
            return Err(GeometryError::Overflow);
        }
        let (nearest, farthest) = axis_distances(major_radius, minor_radius, v_domain);
        if nearest <= tolerance.linear() {
            return Err(GeometryError::TorusReachesAxis { distance: nearest });
        }
        check_extent(minor_radius * v_domain.length(), tolerance)?;
        check_extent(farthest * u_domain.length(), tolerance)?;
        Ok(Self {
            frame,
            major_radius,
            minor_radius,
            u_domain,
            v_domain,
        })
    }

    /// The frame whose z axis is the torus's axis, with its origin at the
    /// centre.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The radius of the circle that the centre of the tube follows, as given.
    pub fn major_radius(&self) -> f64 {
        self.major_radius
    }

    /// The radius of the tube, as given.
    pub fn minor_radius(&self) -> f64 {
        self.minor_radius
    }

    /// The distance from the axis at `v`: `major_radius + minor_radius *
    /// cos(v)`, evaluated in that order in `f64`. It is the quantity that
    /// [`Torus::new`] compares with the tolerance.
    ///
    /// Fails with [`GeometryError::ParameterOutOfDomain`] if `v` is NaN or
    /// outside the domain.
    pub fn axis_distance(&self, v: f64) -> Result<f64, GeometryError> {
        self.v_domain.check(v)?;
        Ok(ring_distance(self.major_radius, self.minor_radius, v))
    }

    /// The unit vector from the axis towards the tube's centre at `u`.
    fn radial(&self, u: f64) -> Vector3 {
        let (sin, cos) = u.sin_cos();
        self.frame.x_axis() * cos + self.frame.y_axis() * sin
    }

    /// The position at `(u, v)`, whether or not it is in the domain.
    fn point_at(&self, u: f64, v: f64) -> Point3 {
        let (sin, cos) = v.sin_cos();
        let rho = self.major_radius + self.minor_radius * cos;
        self.frame.origin() + self.radial(u) * rho + self.frame.z_axis() * (self.minor_radius * sin)
    }
}

/// `major + minor * cos(v)`, the one way the distance from the axis is
/// computed.
fn ring_distance(major: f64, minor: f64, v: f64) -> f64 {
    major + minor * v.cos()
}

/// The smallest and the largest distance from the axis over `v_domain`.
fn axis_distances(major: f64, minor: f64, v_domain: ParameterRange) -> (f64, f64) {
    let (start, end) = (v_domain.start(), v_domain.end());
    let (a, b) = (
        ring_distance(major, minor, start),
        ring_distance(major, minor, end),
    );
    let (mut nearest, mut farthest) = (a.min(b), a.max(b));
    // The distance is extreme at each multiple of pi inside the domain: the
    // largest at an even one, the smallest at an odd one. The domain is at
    // most a turn long, so at most three are inside.
    let first = (start / PI).ceil();
    for step in 0..4 {
        let k = first + f64::from(step);
        if k * PI > end {
            break;
        }
        if k % 2.0 == 0.0 {
            farthest = major + minor;
        } else {
            nearest = major - minor;
        }
    }
    (nearest, farthest)
}

impl Surface for Torus {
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
        let radial = |i: usize| {
            let (c, s) = unit_circle_derivative(u, i);
            x * c + y * s
        };
        let rho = ring_distance(self.major_radius, self.minor_radius, v);
        SurfaceDerivatives::from_fn(point, order, |i, j| {
            if j == 0 {
                return radial(i) * rho;
            }
            // The `j`-th derivative of `(cos(v), sin(v))` scales the radial
            // direction and the axis; the axis part vanishes once `u` is
            // differentiated.
            let (c, s) = unit_circle_derivative(v, j);
            let round = radial(i) * (self.minor_radius * c);
            if i == 0 {
                round + z * (self.minor_radius * s)
            } else {
                round
            }
        })
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.u_domain.check(u)?;
        self.v_domain.check(v)?;
        let (sin, cos) = v.sin_cos();
        Ok(self.radial(u) * cos + self.frame.z_axis() * sin)
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        let (x, y, z) = (
            self.frame.x_axis(),
            self.frame.y_axis(),
            self.frame.z_axis(),
        );
        let (start, end) = (self.u_domain.start(), self.u_domain.end());
        // Along a model axis the surface is `rho(v)` times `x * cos(u) + y *
        // sin(u)`, plus a term in `v` alone, and `rho` is positive. So in
        // `u` it is extreme only at `atan2(y, x)` and half a turn later,
        // whatever `v` is. Every extreme of the patch is then on a rim at an
        // end of `v`, or on a meridian at one of those `u` or at an end of
        // `u`. Each is an arc of a circle whose box is exact.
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

    /// Only the frame changes. The radii and domains do not depend on where
    /// the torus is.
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

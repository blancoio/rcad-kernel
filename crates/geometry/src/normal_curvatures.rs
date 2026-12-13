use crate::{GeometryError, MAX_DERIVATIVE_ORDER, SurfaceDerivatives, Vector2, Vector3};

/// The normal curvatures of a surface at one point, about one direction in
/// its tangent plane. In 1/mm.
///
/// With `n` the unit normal in the direction of `S_u x S_v`, `t` the unit
/// direction and `w = n x t`, the surface curves by
/// `along cos²θ + 2 twist sinθ cosθ + across sin²θ` in the direction
/// `t cosθ + w sinθ`. Positive means it bends towards `n`: a sphere whose
/// normal points outwards has `along = across = -1/r`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalCurvatures {
    /// In the given direction.
    pub along: f64,
    /// The mixed term: how fast the normal turns about `t`, moving along `t`,
    /// as a second fundamental form entry `II(t, w)`.
    pub twist: f64,
    /// At a right angle to the given direction.
    pub across: f64,
}

/// `v / length`, component by component.
fn divide(v: Vector3, length: f64) -> Vector3 {
    Vector3::new(v.x / length, v.y / length, v.z / length)
}

/// Whether `length` can be divided by: finite and above zero.
fn usable(length: f64) -> bool {
    length.is_finite() && length > 0.0
}

impl NormalCurvatures {
    /// From a surface's partial derivatives to order 2 at a point, and a
    /// `direction` there in its parameter space. Only the direction counts,
    /// not the length.
    ///
    /// The caller decides first whether the normal is defined, with
    /// [`normal_is_undefined`](crate::normal_is_undefined). This only refuses
    /// what cannot be computed. Nearly parallel `S_u` and `S_v` lose digits.
    ///
    /// Fails, checked in this order, with:
    /// - `UnsupportedDerivativeOrder { requested: 2, max }` if `d` holds fewer
    ///   than order 2, where `max` is the order it holds;
    /// - `InvalidDirection` if `direction` is zero or not finite;
    /// - `ParallelAxes` if `S_u` or `S_v` is zero or not finite, or their
    ///   computed cross product is exactly zero;
    /// - `Overflow` if a curvature is too large for an `f64`.
    pub fn new(d: &SurfaceDerivatives, direction: Vector2) -> Result<Self, GeometryError> {
        let (Some(su), Some(sv), Some(suu), Some(suv), Some(svv)) = (
            d.get(1, 0),
            d.get(0, 1),
            d.get(2, 0),
            d.get(1, 1),
            d.get(0, 2),
        ) else {
            let max = (1..=MAX_DERIVATIVE_ORDER)
                .take_while(|&k| d.get(k, 0).is_some())
                .count();
            return Err(GeometryError::UnsupportedDerivativeOrder { requested: 2, max });
        };
        if !direction.has_direction() {
            return Err(GeometryError::InvalidDirection);
        }

        // Unit partials, so that no length is squared.
        let (len_u, len_v) = (su.length(), sv.length());
        if !usable(len_u) || !usable(len_v) {
            return Err(GeometryError::ParallelAxes);
        }
        let (a, b) = (divide(su, len_u), divide(sv, len_v));
        let cross = a.cross(b);
        let s = cross.length();
        if s == 0.0 {
            return Err(GeometryError::ParallelAxes);
        }
        let n = divide(cross, s);

        // Second fundamental form on the unit partials, divided one length at
        // a time since the product of two could overflow.
        let l = suu.dot(n) / len_u / len_u;
        let m = suv.dot(n) / len_u / len_v;
        let nn = svv.dot(n) / len_v / len_v;

        // The direction in the unit partials' coordinates.
        let step = direction.normalized()?;
        let c = Vector2::new(len_u * step.u, len_v * step.v).normalized()?;
        let moved = a * c.u + b * c.v;
        let moved_length = moved.length();
        let (x, y) = (c.u / moved_length, c.v / moved_length);
        let t = divide(moved, moved_length);

        // The perpendicular direction `w = n x t`, in the same coordinates.
        let w = n.cross(t);
        let x2 = w.cross(b).dot(n) / s;
        let y2 = a.cross(w).dot(n) / s;

        let form =
            |p: f64, q: f64, p2: f64, q2: f64| l * p * p2 + m * (p * q2 + q * p2) + nn * q * q2;
        let found = Self {
            along: form(x, y, x, y),
            twist: form(x, y, x2, y2),
            across: form(x2, y2, x2, y2),
        };
        if found.along.is_finite() && found.twist.is_finite() && found.across.is_finite() {
            Ok(found)
        } else {
            Err(GeometryError::Overflow)
        }
    }

    /// The same surface and direction with the normal reversed: `along` and
    /// `across` change sign and `twist` does not, since `w` turns round too.
    pub fn reversed(self) -> Self {
        Self {
            along: -self.along,
            twist: self.twist,
            across: -self.across,
        }
    }

    /// The largest difference in normal curvature between the two, over every
    /// direction in the tangent plane. Symmetric, never negative, and
    /// infinite if it overflows.
    ///
    /// Both must be about the same direction in model space.
    pub fn largest_difference(self, other: Self) -> f64 {
        // The difference in direction `θ` is `(P+R)/2 + (P-R)/2 cos 2θ +
        // Q sin 2θ`. Its largest magnitude is that of the symmetric matrix
        // `[[P, Q], [Q, R]]`'s eigenvalues: `|P/2 + R/2| + hypot(P/2 - R/2, Q)`.
        let p = (self.along - other.along) / 2.0;
        let q = self.twist - other.twist;
        let r = (self.across - other.across) / 2.0;
        // Two differences that overflow with opposite signs give NaN.
        let largest = (p + r).abs() + (p - r).hypot(q);
        if largest.is_nan() {
            f64::INFINITY
        } else {
            largest
        }
    }
}

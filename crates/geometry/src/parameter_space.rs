use std::ops::{Add, Mul};

/// A position in the (u, v) parameter space of a surface.
///
/// The units are the surface's own: on a cylinder `u` is an angle and `v` a
/// length. Distances and angles between these points therefore have no fixed
/// meaning, and no tolerance applies to them.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point2 {
    pub u: f64,
    pub v: f64,
}

/// A displacement in the (u, v) parameter space of a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Vector2 {
    pub u: f64,
    pub v: f64,
}

impl Point2 {
    pub const fn new(u: f64, v: f64) -> Self {
        Self { u, v }
    }

    pub(crate) fn is_finite(self) -> bool {
        self.u.is_finite() && self.v.is_finite()
    }

    /// `self`, or [`GeometryError::Overflow`] if computing it overflowed.
    pub(crate) fn finite(self) -> Result<Self, crate::GeometryError> {
        if self.is_finite() {
            Ok(self)
        } else {
            Err(crate::GeometryError::Overflow)
        }
    }
}

impl Vector2 {
    pub const ZERO: Self = Self::new(0.0, 0.0);

    pub const fn new(u: f64, v: f64) -> Self {
        Self { u, v }
    }

    /// The Euclidean length. Does not overflow or underflow in the middle
    /// of the sum of squares.
    pub fn length(self) -> f64 {
        self.u.hypot(self.v)
    }

    /// The unit vector in this direction.
    ///
    /// Fails if the vector is zero or not finite. No tolerance applies, as
    /// for [`Vector3::normalized`](crate::Vector3::normalized).
    pub fn normalized(self) -> Result<Self, crate::GeometryError> {
        let largest = self.u.abs().max(self.v.abs());
        // Scaling first keeps the length computation exact at any magnitude.
        let scaled = Self::new(self.u / largest, self.v / largest);
        let length = scaled.length();
        // NaN for a zero, infinite or NaN component.
        if length.is_nan() {
            return Err(crate::GeometryError::InvalidDirection);
        }
        Ok(Self::new(scaled.u / length, scaled.v / length))
    }

    /// True if the vector is finite and not zero.
    pub(crate) fn has_direction(self) -> bool {
        self.u.is_finite() && self.v.is_finite() && self != Self::ZERO
    }
}

impl Add<Vector2> for Point2 {
    type Output = Self;

    fn add(self, v: Vector2) -> Self {
        Self::new(self.u + v.u, self.v + v.v)
    }
}

impl Add for Vector2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.u + other.u, self.v + other.v)
    }
}

impl Mul<f64> for Vector2 {
    type Output = Self;

    fn mul(self, scale: f64) -> Self {
        Self::new(self.u * scale, self.v * scale)
    }
}

use crate::GeometryError;
use std::ops::{Add, Mul, Sub};

/// A position in model space, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// A displacement or direction in model space. Not necessarily unit length.
///
/// Distinct from [`Point3`] so that adding two positions, or taking the
/// length of one, does not compile.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Vector3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Whether every coordinate is finite: neither NaN nor infinite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// Whether `self` and `other` are strictly less than the linear tolerance
    /// apart, decided exactly by [`numeric::coincident`]. A non-finite point
    /// coincides with nothing, itself included.
    ///
    /// Every coincidence decision in the kernel goes through here, so that
    /// [`Line::between`](crate::Line::between) and topology's `validate()`
    /// cannot disagree.
    pub fn coincides_with(self, other: Point3, tolerance: numeric::Tolerance) -> bool {
        let a = [self.x, self.y, self.z];
        let b = [other.x, other.y, other.z];
        numeric::coincident(a, b, tolerance) == Some(true)
    }

    /// `self`, or [`GeometryError::Overflow`] if computing it overflowed.
    pub(crate) fn finite(self) -> Result<Self, GeometryError> {
        if self.is_finite() {
            Ok(self)
        } else {
            Err(GeometryError::Overflow)
        }
    }
}

impl Vector3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Right-handed cross product.
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// The Euclidean length, correct to a few ulps at any magnitude.
    ///
    /// Infinite only if the length itself exceeds `f64::MAX`, and NaN if a
    /// component is NaN.
    pub fn length(self) -> f64 {
        let naive = self.dot(self).sqrt();
        // Below this the squares may have lost bits to underflow; above
        // `f64::MAX` they overflowed. In between the naive result is kept, so
        // ordinary lengths are bit-for-bit what they always were.
        if (SMALLEST_EXACT_LENGTH..=f64::MAX).contains(&naive) {
            return naive;
        }
        let largest = self.x.abs().max(self.y.abs()).max(self.z.abs());
        if largest == 0.0 || !largest.is_finite() {
            return naive;
        }
        let scaled = Self::new(self.x / largest, self.y / largest, self.z / largest);
        largest * scaled.dot(scaled).sqrt()
    }

    /// The unit vector in this direction.
    ///
    /// Fails if the vector is zero or not finite. No tolerance applies: a
    /// short vector still has a direction, and whether it is *too* short is
    /// a question about the geometry it came from.
    pub fn normalized(self) -> Result<Self, GeometryError> {
        let largest = self.x.abs().max(self.y.abs()).max(self.z.abs());
        // Dividing by the largest component first keeps the squares in
        // `length` from overflowing or underflowing.
        let scaled = Self::new(self.x / largest, self.y / largest, self.z / largest);
        let length = scaled.length();
        // NaN for a zero, infinite or NaN component.
        if length.is_nan() {
            return Err(GeometryError::InvalidDirection);
        }
        Ok(Self::new(
            scaled.x / length,
            scaled.y / length,
            scaled.z / length,
        ))
    }
}

/// 2^-511: the shortest length whose square is still a normal `f64`.
const SMALLEST_EXACT_LENGTH: f64 = 1.4916681462400413e-154;

impl Add<Vector3> for Point3 {
    type Output = Self;

    fn add(self, v: Vector3) -> Self {
        Self::new(self.x + v.x, self.y + v.y, self.z + v.z)
    }
}

impl Sub<Vector3> for Point3 {
    type Output = Self;

    fn sub(self, v: Vector3) -> Self {
        Self::new(self.x - v.x, self.y - v.y, self.z - v.z)
    }
}

impl Add for Vector3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Point3 {
    type Output = Vector3;

    /// The displacement from `other` to `self`.
    fn sub(self, other: Self) -> Vector3 {
        Vector3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Sub for Vector3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f64> for Vector3 {
    type Output = Self;

    fn mul(self, scale: f64) -> Self {
        Self::new(self.x * scale, self.y * scale, self.z * scale)
    }
}

use crate::{GeometryError, Point3};

/// A finite axis-aligned box in model space, possibly flat along any axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    min: Point3,
    max: Point3,
}

impl BoundingBox {
    /// The box spanned by two opposite corners, given in any order. Fails if
    /// any coordinate is NaN or infinite.
    pub fn from_corners(a: Point3, b: Point3) -> Result<Self, GeometryError> {
        if a.is_finite() && b.is_finite() {
            Ok(Self {
                min: lowest(a, b),
                max: highest(a, b),
            })
        } else {
            Err(GeometryError::NonFiniteBoundingBox)
        }
    }

    pub fn min(&self) -> Point3 {
        self.min
    }

    pub fn max(&self) -> Point3 {
        self.max
    }

    /// The smallest box enclosing both boxes.
    pub fn union(self, other: Self) -> Self {
        Self {
            min: lowest(self.min, other.min),
            max: highest(self.max, other.max),
        }
    }

    /// True if `p` is inside or exactly on the box. No tolerance is applied.
    pub fn contains(&self, p: Point3) -> bool {
        (self.min.x..=self.max.x).contains(&p.x)
            && (self.min.y..=self.max.y).contains(&p.y)
            && (self.min.z..=self.max.z).contains(&p.z)
    }
}

fn lowest(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn highest(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

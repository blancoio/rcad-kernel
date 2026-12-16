//! Whether a point is inside a block or a cylinder, from its sizes and
//! placement alone. See docs/drafts/phase-5.md section 6. Nothing here uses
//! the modeller or the shapes the builders make.
//!
//! The answer has three values: inside, outside, or within a band round the
//! boundary. The band is closed: a point at exactly `band` from the boundary
//! is [`Membership::InBand`], and inside and outside are strictly further.
//! The distance is the Euclidean one, so outside an edge, a corner or the
//! cylinder's rim it is the root of the summed squares of how far the point
//! is past each face.

use crate::BodyError;
use crate::place::{Place, check_size};
use geometry::{Frame, Point3};
use numeric::Tolerance;

/// Where a point is with respect to a solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    /// Inside, further than the band from the boundary.
    Inside,
    /// Outside, further than the band from the boundary.
    Outside,
    /// At most the band from the boundary, on either side.
    InBand,
}

use Membership::{InBand, Inside, Outside};

impl Membership {
    fn not(self) -> Self {
        match self {
            Inside => Outside,
            Outside => Inside,
            InBand => InBand,
        }
    }

    /// Where the point is with respect to the union of the two solids:
    /// inside if inside either, outside if outside both, else in the band.
    pub fn union(self, other: Self) -> Self {
        match (self, other) {
            (Inside, _) | (_, Inside) => Inside,
            (Outside, Outside) => Outside,
            _ => InBand,
        }
    }

    /// Where the point is with respect to the intersection of the two
    /// solids: outside if outside either, inside if inside both, else in the
    /// band.
    pub fn intersection(self, other: Self) -> Self {
        self.not().union(other.not()).not()
    }

    /// Where the point is with respect to `self`'s solid less `other`'s.
    pub fn difference(self, other: Self) -> Self {
        self.intersection(other.not())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Block([f64; 3]),
    Cylinder { radius: f64, height: f64 },
}

/// A block or a cylinder, placed as the builder of the same name places it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Primitive {
    shape: Shape,
    placement: Frame,
}

impl Primitive {
    /// The box of [`block`](crate::block): from the local origin to `size`.
    ///
    /// Fails as [`block`](crate::block) does for a size out of range or a
    /// placement too far away.
    pub fn block(
        size: [f64; 3],
        placement: &Frame,
        tolerance: Tolerance,
    ) -> Result<Self, BodyError> {
        Place::new(placement, tolerance)?;
        for (what, value) in ["size in x", "size in y", "size in z"]
            .into_iter()
            .zip(size)
        {
            check_size(what, value, tolerance)?;
        }
        Ok(Self {
            shape: Shape::Block(size),
            placement: *placement,
        })
    }

    /// The cylinder of [`cylinder`](crate::cylinder): standing on local
    /// z = 0 about the z axis.
    ///
    /// Fails as [`cylinder`](crate::cylinder) does for a size out of range
    /// or a placement too far away.
    pub fn cylinder(
        radius: f64,
        height: f64,
        placement: &Frame,
        tolerance: Tolerance,
    ) -> Result<Self, BodyError> {
        Place::new(placement, tolerance)?;
        check_size("radius", radius, tolerance)?;
        check_size("height", height, tolerance)?;
        Ok(Self {
            shape: Shape::Cylinder { radius, height },
            placement: *placement,
        })
    }

    /// Where `p` is, with a closed band of `band` round the boundary: a point
    /// whose distance to the boundary is `<= band` is in it. A band of 0
    /// leaves only points on the boundary in it.
    ///
    /// `None` if `p` is not finite, or `band` is negative, NaN or infinite.
    pub fn classify(&self, p: Point3, band: f64) -> Option<Membership> {
        if !p.is_finite() || !(0.0..f64::INFINITY).contains(&band) {
            return None;
        }
        let q = p - self.placement.origin();
        let [x, y, z] = [
            self.placement.x_axis(),
            self.placement.y_axis(),
            self.placement.z_axis(),
        ]
        .map(|axis| q.dot(axis));
        // How far past the nearer of two faces, at 0 and `size`, the point is:
        // negative inside. Each difference is exact near its own face, where
        // going through the middle would round a small distance away.
        let past = |c: f64, size: f64| (-c).max(c - size);
        let excess = match self.shape {
            Shape::Block([a, b, c]) => [past(x, a), past(y, b), past(z, c)],
            Shape::Cylinder { radius, height } => [
                (x * x + y * y).sqrt() - radius,
                past(z, height),
                f64::NEG_INFINITY,
            ],
        };
        let deepest = excess.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let (distance, side) = if deepest <= 0.0 {
            (-deepest, Inside)
        } else {
            let squares: f64 = excess.iter().map(|e| e.max(0.0) * e.max(0.0)).sum();
            (squares.sqrt(), Outside)
        };
        Some(if distance <= band { InBand } else { side })
    }
}

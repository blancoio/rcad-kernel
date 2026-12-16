//! Intersections of curves and surfaces, and the booleans built on them.
//!
//! The types a boolean takes and returns live in `kernel`, which owns whole
//! bodies. The mathematics of intersecting two shapes, without a body, lives
//! here: [`SurfaceIntersection`] is what intersecting two surfaces returns.

mod result;

pub use result::{
    Contact, CurveParameter, Facing, IntersectionCurve, IntersectionPoint, PointKind,
    SurfaceIntersection,
};

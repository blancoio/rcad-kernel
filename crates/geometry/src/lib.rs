//! Geometry layer of the rcad kernel: what shapes are, independent of how
//! topology connects them.
//!
//! [`Curve`] and [`Surface`] are the boundary other crates program against.
//! [`Line`], [`Circle`], [`Plane`] and [`Cylinder`] implement them; the rest
//! are value types.

mod bounding_box;
mod circle;
mod curve;
mod cylinder;
mod derivatives;
mod error;
mod frame;
mod line;
mod parameter_range;
mod plane;
mod surface;
mod vector;

pub use bounding_box::BoundingBox;
pub use circle::Circle;
pub use curve::Curve;
pub use cylinder::Cylinder;
pub use derivatives::{CurveDerivatives, MAX_DERIVATIVE_ORDER, SurfaceDerivatives};
pub use error::GeometryError;
pub use frame::Frame;
pub use line::Line;
pub use parameter_range::ParameterRange;
pub use plane::Plane;
pub use surface::Surface;
pub use vector::{Point3, Vector3};

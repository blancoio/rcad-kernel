//! Geometry layer of the rcad kernel: what shapes are, independent of how
//! topology connects them.
//!
//! [`Curve`] and [`Surface`] are the boundary other crates program against.
//! [`Line`], [`Circle`], [`Plane`] and [`Cylinder`] implement them; the rest
//! are value types. [`Curve2`], with [`Line2`] and [`Circle2`], describes curves
//! in a surface's parameter space.

mod bounding_box;
mod circle;
mod circle2;
mod curve;
mod curve2;
mod cylinder;
mod derivatives;
mod error;
mod frame;
mod line;
mod line2;
mod normal_rule;
mod parameter_range;
mod parameter_space;
mod plane;
mod record;
mod side;
mod surface;
mod vector;

pub use bounding_box::BoundingBox;
pub use circle::Circle;
pub use circle2::{Circle2, Winding};
pub use curve::Curve;
pub use curve2::Curve2;
pub use cylinder::Cylinder;
pub use derivatives::{
    Curve2Derivatives, CurveDerivatives, MAX_DERIVATIVE_ORDER, SurfaceDerivatives,
};
pub use error::GeometryError;
pub use frame::Frame;
pub use line::Line;
pub use line2::Line2;
pub use normal_rule::{NormalScale, normal_is_undefined};
pub use parameter_range::ParameterRange;
pub use parameter_space::{Point2, Vector2};
pub use plane::Plane;
pub use record::{Curve2Record, CurveRecord, FrameRecord, RangeRecord, SurfaceRecord};
pub use side::Side;
pub use surface::Surface;
pub use vector::{Point3, Vector3};

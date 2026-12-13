//! Geometry layer of the rcad kernel: what shapes are, independent of how
//! topology connects them.
//!
//! [`Curve`] and [`Surface`] are the boundary other crates program against.
//! [`Line`], [`Circle`], [`Ellipse`], [`Plane`], [`Cylinder`] and [`Cone`]
//! implement them; the rest are value types. [`Curve2`], with [`Line2`],
//! [`Circle2`] and [`Ellipse2`], describes curves in a surface's parameter
//! space, and [`closed_form_pcurve`] works out the one a curve has on a
//! surface. The saved form of a shape is in the `records` crate, above this
//! one.
//!
//! [`NormalCurvatures`] measures how a surface bends at a point, and
//! [`curvature_mismatch`] compares two surfaces along a shared boundary.

mod boundary;
mod bounding_box;
mod circle;
mod circle2;
mod cone;
mod curve;
mod curve2;
mod cylinder;
mod derivatives;
mod ellipse;
mod ellipse2;
mod error;
mod frame;
mod line;
mod line2;
mod normal_curvatures;
mod normal_rule;
mod parameter_range;
mod parameter_space;
mod pcurve;
mod plane;
mod seam;
mod side;
mod surface;
mod vector;

pub use boundary::{BoundarySide, CurvatureMismatch, PathSide, WorstSample, curvature_mismatch};
pub use bounding_box::BoundingBox;
pub use circle::Circle;
pub use circle2::{Circle2, Winding};
pub use cone::Cone;
pub use curve::Curve;
pub use curve2::Curve2;
pub use cylinder::Cylinder;
pub use derivatives::{
    Curve2Derivatives, CurveDerivatives, MAX_DERIVATIVE_ORDER, SurfaceDerivatives,
};
pub use ellipse::Ellipse;
pub use ellipse2::Ellipse2;
pub use error::GeometryError;
pub use frame::Frame;
pub use line::Line;
pub use line2::Line2;
pub use normal_curvatures::NormalCurvatures;
pub use normal_rule::{NormalScale, normal_is_undefined};
pub use parameter_range::ParameterRange;
pub use parameter_space::{Point2, Vector2};
pub use pcurve::{ANGLE_GRID, ClosedFormPcurve, PcurveError, closed_form_pcurve, on_angle_grid};
pub use plane::Plane;
pub use seam::{LoopPcurve, SeamError, place_loops};
pub use side::Side;
pub use surface::Surface;
pub use vector::{Point3, Vector3};

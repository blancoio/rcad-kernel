//! Geometry layer of the rcad kernel: what shapes are, independent of how
//! topology connects them.
//!
//! [`Curve`] and [`Surface`] are the boundary other crates program against.
//! [`Line`], [`Circle`], [`Ellipse`], [`Plane`], [`Cylinder`], [`Cone`],
//! [`Sphere`] and [`Torus`] implement them; the rest are value types. [`Curve2`], with [`Line2`],
//! [`Circle2`] and [`Ellipse2`], describes curves in a surface's parameter
//! space, and [`closed_form_pcurve`] finds one for a curve on a surface where
//! it has a closed form, and [`place_loops`] moves a face's p-curves by whole
//! turns round a periodic surface. The saved form of a shape is in the
//! `records` crate, above this one.
//!
//! [`NormalCurvatures`] measures how a surface bends at a point, and
//! [`curvature_mismatch`] compares two surfaces along a shared boundary, and
//! [`tangent_mismatch`] measures their gap and the angle between their normals.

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
mod nearest_point;
mod normal_curvatures;
mod normal_rule;
mod parameter_range;
mod parameter_space;
mod pcurve;
mod plane;
mod rigid;
mod seam;
mod side;
mod signed_area;
mod sphere;
mod surface;
mod tangent_mismatch;
mod torus;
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
pub use nearest_point::{CurveNearest, SurfaceNearest};
pub use normal_curvatures::NormalCurvatures;
pub use normal_rule::{NormalScale, normal_is_undefined};
pub use parameter_range::ParameterRange;
pub use parameter_space::{Point2, Vector2};
pub use pcurve::closed_form_pcurve;
pub use plane::Plane;
pub use rigid::RigidTransform;
pub use seam::{FaceExtent, LoopPcurve, SeamError, place_loops};
pub use side::Side;
pub use signed_area::SignedArea;
pub use sphere::Sphere;
pub use surface::Surface;
pub use tangent_mismatch::{TangentMismatch, tangent_mismatch};
pub use torus::Torus;
pub use vector::{Point3, Vector3};

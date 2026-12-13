//! B-spline and NURBS curves: knot vectors, de Boor evaluation, and the
//! basis-function values that fitting needs.
//!
//! [`KnotVector`] checks and indexes a clamped knot list. [`NurbsCurve`] is a
//! rational curve in model space, evaluated by de Boor's algorithm; basis
//! functions come from [`KnotVector::basis_functions`] and are never used to
//! evaluate a point.
//!
//! ```
//! use geometry::Point3;
//! use nurbs::{KnotVector, NurbsCurve};
//!
//! // A quarter of the unit circle: a rational quadratic.
//! let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?;
//! let curve = NurbsCurve::new(
//!     knots,
//!     vec![
//!         Point3::new(1.0, 0.0, 0.0),
//!         Point3::new(1.0, 1.0, 0.0),
//!         Point3::new(0.0, 1.0, 0.0),
//!     ],
//!     vec![1.0, std::f64::consts::FRAC_1_SQRT_2, 1.0],
//! )?;
//! let p = curve.point_at(0.5)?;
//! assert!((p.x.hypot(p.y) - 1.0).abs() < 1e-15);
//! # Ok::<(), nurbs::NurbsError>(())
//! ```

mod curve;
mod deboor;
mod error;
mod knots;

pub use curve::NurbsCurve;
pub use error::NurbsError;
pub use knots::{BasisValues, KnotVector, MAX_DEGREE, MAX_KNOT};

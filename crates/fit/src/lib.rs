//! Fitting splines to points: interpolation and least-squares approximation.
//!
//! Evaluation in `nurbs` answers "given a curve, where is it"; this crate
//! answers "given points, what curve". It builds on `nurbs`'s knot vectors
//! and basis values and keeps its own tolerance, [`FitTolerance`].
//!
//! To fit a curve, give the points parameters, then either pass through
//! every point or come as near to them as given knots allow:
//!
//! - [`Parameterization`] gives data points their parameters, by a
//!   caller-chosen exponent between uniform and chord length, defaulting to
//!   centripetal.
//! - [`interpolate_curve`] and [`interpolate_curve_2d`] give the curve of a
//!   chosen degree through every point, with optional derivatives at its
//!   ends. [`interpolation_knots`] makes the knots they use.
//! - [`least_squares_curve`] and [`least_squares_curve_2d`] give the curve
//!   on given knots that is nearest to the points. At each end, an
//!   [`EndCondition`] can fix the position and any number of derivatives up
//!   to the degree.
//!
//! [`interpolate_control_points`] and [`least_squares_control_points`] do the
//! same for rows of any number of coordinates, such as weighted points.
//! Beneath them are:
//!
//! - [`BandedLeastSquares`] solves the banded least-squares systems a fit
//!   makes, by Givens QR, and refuses a nearly singular one.
//! - [`check_schoenberg_whitney`] says whether a set of parameters can
//!   determine a spline on given knots, and if not, which basis function
//!   has no data.
//!
//! ```
//! use fit::{Parameterization, interpolate_curve};
//! use geometry::Point3;
//!
//! let points = [
//!     Point3::new(0.0, 0.0, 0.0),
//!     Point3::new(1.0, 0.0, 0.0),
//!     Point3::new(1.0, 4.0, 0.0),
//!     Point3::new(2.0, 4.0, 0.0),
//!     Point3::new(2.0, 4.0, 4.0),
//! ];
//! // Centripetal: steps of 1 and 4 count as 1 and 2.
//! let t = Parameterization::default().parameters(&points)?;
//! assert_eq!(t, vec![0.0, 1.0 / 6.0, 0.5, 4.0 / 6.0, 1.0]);
//!
//! // The cubic through all five, with nothing prescribed at the ends.
//! let curve = interpolate_curve(3, &t, &points, &[], &[])?;
//! let p = curve.point_at(t[2])?;
//! assert!((p.x - 1.0).abs() < 1e-11 && (p.y - 4.0).abs() < 1e-11 && p.z.abs() < 1e-11);
//! # Ok::<(), fit::FitError>(())
//! ```

mod error;
mod interpolation;
mod least_squares;
mod parameters;
mod schoenberg_whitney;
mod solver;
mod tolerance;

pub use error::FitError;
pub use interpolation::{
    INTERPOLATION_RESIDUAL_MAX, interpolate_control_points, interpolate_curve,
    interpolate_curve_2d, interpolation_knots,
};
pub use least_squares::{
    EndCondition, least_squares_control_points, least_squares_curve, least_squares_curve_2d,
};
pub use parameters::Parameterization;
pub use schoenberg_whitney::check_schoenberg_whitney;
pub use solver::{BandedLeastSquares, RANK_RATIO_MIN, Solution};
pub use tolerance::FitTolerance;

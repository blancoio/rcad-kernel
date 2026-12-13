//! Fitting splines to points: interpolation and least-squares approximation.
//!
//! Evaluation in `nurbs` answers "given a curve, where is it"; this crate
//! answers "given points, what curve". It builds on `nurbs`'s knot vectors
//! and basis values and keeps its own tolerance, [`FitTolerance`].
//!
//! - [`Parameterization`] gives data points their parameters, by a
//!   caller-chosen exponent between uniform and chord length, defaulting to
//!   centripetal.
//! - [`least_squares_curve`] and [`least_squares_curve_2d`] give the curve
//!   on given knots that is nearest to the points. At each end, an
//!   [`EndCondition`] can fix the position and any number of derivatives up
//!   to the degree. [`least_squares_control_points`] does the same for rows
//!   of any number of coordinates.
//! - [`BandedLeastSquares`] solves the banded least-squares systems a fit
//!   makes, by Givens QR, and refuses a nearly singular one.
//! - [`check_schoenberg_whitney`] says whether a set of parameters can
//!   determine a spline on given knots, and if not, which basis function
//!   has no data.
//!
//! ```
//! use fit::Parameterization;
//! use geometry::Point3;
//!
//! let points = [
//!     Point3::new(0.0, 0.0, 0.0),
//!     Point3::new(1.0, 0.0, 0.0),
//!     Point3::new(1.0, 4.0, 0.0),
//! ];
//! // Centripetal: steps of 1 and 4 count as 1 and 2.
//! let t = Parameterization::default().parameters(&points)?;
//! assert_eq!(t, vec![0.0, 1.0 / 3.0, 1.0]);
//! # Ok::<(), fit::FitError>(())
//! ```

mod error;
mod least_squares;
mod parameters;
mod schoenberg_whitney;
mod solver;
mod tolerance;

pub use error::FitError;
pub use least_squares::{
    EndCondition, least_squares_control_points, least_squares_curve, least_squares_curve_2d,
};
pub use parameters::Parameterization;
pub use schoenberg_whitney::check_schoenberg_whitney;
pub use solver::{BandedLeastSquares, RANK_RATIO_MIN, Solution};
pub use tolerance::FitTolerance;

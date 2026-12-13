use std::fmt;

/// Error returned by fallible operations in the `fit` crate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FitError {
    /// A fit tolerance was zero, negative, NaN or infinite.
    InvalidTolerance { distance: f64 },
    /// A parameterization exponent was outside `[0, 1]`, or NaN.
    InvalidExponent { exponent: f64 },
    /// Fewer than two points were given.
    TooFewPoints { count: usize },
    /// A point had a NaN or infinite coordinate.
    NonFinitePoint { index: usize },
    /// A point equalled the one before it.
    RepeatedPoint { index: usize },
    /// A parameter came out equal to the one before it although the points
    /// differ: the step was lost to rounding beside the total.
    CoincidentParameters { index: usize },
    /// A distance or a sum of distances was not finite although every point
    /// was.
    Overflow,
}

impl fmt::Display for FitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTolerance { distance } => {
                write!(
                    f,
                    "fit tolerance {distance} is not a positive finite distance"
                )
            }
            Self::InvalidExponent { exponent } => {
                write!(f, "parameterization exponent {exponent} is not in [0, 1]")
            }
            Self::TooFewPoints { count } => {
                write!(f, "{count} points are too few; at least 2 are needed")
            }
            Self::NonFinitePoint { index } => {
                write!(f, "point {index} has a coordinate that is not finite")
            }
            Self::RepeatedPoint { index } => {
                write!(f, "point {index} equals the point before it")
            }
            Self::CoincidentParameters { index } => write!(
                f,
                "parameter {index} equals the one before it: the step was lost to rounding"
            ),
            Self::Overflow => write!(f, "a distance was not finite"),
        }
    }
}

impl std::error::Error for FitError {}

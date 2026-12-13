use geometry::ParameterRange;
use std::fmt;

/// Error returned by fallible operations in the `nurbs` crate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NurbsError {
    /// The degree was 0 or above [`MAX_DEGREE`](crate::MAX_DEGREE).
    InvalidDegree { degree: usize },
    /// There were fewer than `2 * (degree + 1)` knots.
    TooFewKnots { degree: usize, len: usize },
    /// A knot was NaN or infinite.
    KnotNotFinite { index: usize, value: f64 },
    /// A knot was further from zero than [`MAX_KNOT`](crate::MAX_KNOT).
    KnotOutOfRange { index: usize, value: f64 },
    /// A knot was smaller than the one before it.
    KnotsDecreasing { index: usize },
    /// The knots are not clamped: each end must hold exactly `degree + 1`
    /// equal knots, and the two end values must differ. Other forms are
    /// refused, not converted.
    NotClamped,
    /// An interior knot was repeated more than `degree` times.
    InteriorMultiplicityTooHigh {
        knot: f64,
        multiplicity: usize,
        max: usize,
    },
    /// The number of control points did not match the knots.
    ControlPointCountMismatch { expected: usize, found: usize },
    /// The number of weights did not match the knots.
    WeightCountMismatch { expected: usize, found: usize },
    /// A control point had a NaN or infinite coordinate.
    NonFinitePoint { index: usize },
    /// A weight was zero, negative, NaN or infinite.
    InvalidWeight { index: usize, weight: f64 },
    /// A parameter was outside the knot vector's domain, or NaN.
    ParameterOutOfDomain {
        parameter: f64,
        domain: ParameterRange,
    },
    /// A result was not finite although every input was, or a derivative was
    /// asked for where the weights that count are under 2^-969 of the largest
    /// one acting on the span, too small beside it to give a sure answer.
    /// Points have no such limit: weights of any positive finite size work.
    Overflow,
}

impl fmt::Display for NurbsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDegree { degree } => {
                write!(
                    f,
                    "degree {degree} is not between 1 and {}",
                    crate::MAX_DEGREE
                )
            }
            Self::TooFewKnots { degree, len } => write!(
                f,
                "{len} knots are too few for degree {degree}, which needs {}",
                2 * (degree + 1)
            ),
            Self::KnotNotFinite { index, value } => {
                write!(f, "knot {index} is {value}, which is not finite")
            }
            Self::KnotOutOfRange { index, value } => write!(
                f,
                "knot {index} is {value}, further from zero than {}",
                crate::MAX_KNOT
            ),
            Self::KnotsDecreasing { index } => {
                write!(f, "knot {index} is smaller than the knot before it")
            }
            Self::NotClamped => write!(
                f,
                "knots are not clamped: each end needs exactly degree + 1 equal knots"
            ),
            Self::InteriorMultiplicityTooHigh {
                knot,
                multiplicity,
                max,
            } => write!(
                f,
                "interior knot {knot} is repeated {multiplicity} times, more than the degree {max}"
            ),
            Self::ControlPointCountMismatch { expected, found } => {
                write!(f, "expected {expected} control points, found {found}")
            }
            Self::WeightCountMismatch { expected, found } => {
                write!(f, "expected {expected} weights, found {found}")
            }
            Self::NonFinitePoint { index } => {
                write!(
                    f,
                    "control point {index} has a coordinate that is not finite"
                )
            }
            Self::InvalidWeight { index, weight } => {
                write!(
                    f,
                    "weight {index} is {weight}, not a positive finite number"
                )
            }
            Self::ParameterOutOfDomain { parameter, domain } => write!(
                f,
                "parameter {parameter} is outside the domain [{}, {}]",
                domain.start(),
                domain.end()
            ),
            Self::Overflow => write!(f, "a result was not finite"),
        }
    }
}

impl std::error::Error for NurbsError {}

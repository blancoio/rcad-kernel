use crate::FitError;

/// How far a fitted curve or surface may lie from its data, as a distance in
/// model units.
///
/// Its own type, not `numeric::Tolerance`, because how
/// closely a fit follows its data and when two points are the same point are
/// different questions with different sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitTolerance {
    distance: f64,
}

impl FitTolerance {
    /// A tolerance of `distance`, which must be finite and strictly
    /// positive: zero is refused, the smallest positive value is not.
    pub fn new(distance: f64) -> Result<Self, FitError> {
        if distance.is_finite() && distance > 0.0 {
            Ok(Self { distance })
        } else {
            Err(FitError::InvalidTolerance { distance })
        }
    }

    /// The distance it was made with.
    pub fn distance(&self) -> f64 {
        self.distance
    }
}

use crate::GeometryError;
use numeric::Tolerance;

/// A closed, finite, non-empty interval of parameter values.
///
/// Not normalized to `[0, 1]`: each curve or surface keeps its natural
/// parameterization, and call sites that want a normalized one convert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterRange {
    start: f64,
    end: f64,
}

impl ParameterRange {
    /// Fails unless both bounds are finite and `start < end`.
    pub fn new(start: f64, end: f64) -> Result<Self, GeometryError> {
        if start.is_finite() && end.is_finite() && start < end {
            Ok(Self { start, end })
        } else {
            Err(GeometryError::InvalidParameterRange { start, end })
        }
    }

    pub fn start(&self) -> f64 {
        self.start
    }

    pub fn end(&self) -> f64 {
        self.end
    }

    pub fn length(&self) -> f64 {
        self.end - self.start
    }

    /// For parameters measured in millimetres: fails if the range is too
    /// short for its two ends to be distinct points.
    pub(crate) fn check_extent(&self, tolerance: Tolerance) -> Result<(), GeometryError> {
        check_extent(self.length(), tolerance)
    }

    /// Fails if `parameter` is NaN or outside `[start, end]`.
    ///
    /// The comparison is exact. Model-space tolerance is a length, and has
    /// no fixed meaning in parameter space, so a caller whose parameter may
    /// have drifted past an end by rounding must clamp it deliberately.
    pub fn check(&self, parameter: f64) -> Result<(), GeometryError> {
        if (self.start..=self.end).contains(&parameter) {
            Ok(())
        } else {
            Err(GeometryError::ParameterOutOfDomain {
                parameter,
                domain: *self,
            })
        }
    }
}

/// Fails if `extent`, in millimetres, is zero within `tolerance`.
pub(crate) fn check_extent(extent: f64, tolerance: Tolerance) -> Result<(), GeometryError> {
    if tolerance.is_zero(extent) {
        Err(GeometryError::ExtentBelowTolerance { extent })
    } else {
        Ok(())
    }
}

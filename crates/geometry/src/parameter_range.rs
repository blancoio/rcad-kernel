use crate::GeometryError;
use numeric::Tolerance;
use std::f64::consts::TAU;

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
    /// `[0, 2π]`, for parameters that are angles in radians.
    pub const FULL_TURN: Self = Self {
        start: 0.0,
        end: TAU,
    };

    /// The largest magnitude, in radians, of an end of an angular range:
    /// 2^13, about 1,300 turns.
    ///
    /// An angle `a` is stored to within about `1.1e-16 * a`. At this bound
    /// that is under 1e-12 rad, so a point on a circle as large as a model
    /// can be (1 km) moves by under 1e-6 mm, a tenth of the default linear
    /// tolerance, and the full-turn check is exact to the same margin.
    pub const MAX_ANGLE: f64 = 8192.0;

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

    /// For parameters that are angles: fails if an end is further from zero
    /// than [`MAX_ANGLE`](Self::MAX_ANGLE), or the range is longer than a
    /// full turn, so that the shape would overlap itself.
    pub(crate) fn check_at_most_full_turn(&self) -> Result<(), GeometryError> {
        if self.start < -Self::MAX_ANGLE || self.end > Self::MAX_ANGLE {
            return Err(GeometryError::AngleOutOfRange { domain: *self });
        }
        // Not `length() > TAU`: for a range built as `start + TAU`, rounding
        // can make the length come back longer than TAU.
        if self.end > self.start + TAU {
            Err(GeometryError::ExceedsFullTurn { domain: *self })
        } else {
            Ok(())
        }
    }

    /// Fails unless both ends of `part` are in this range, the start checked
    /// first.
    pub(crate) fn check_contains(&self, part: ParameterRange) -> Result<(), GeometryError> {
        self.check(part.start)?;
        self.check(part.end)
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

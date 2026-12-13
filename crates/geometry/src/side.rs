use crate::{GeometryError, MAX_DERIVATIVE_ORDER, ParameterRange};
use numeric::Tolerance;

/// Which one-sided limit of a derivative is meant at a parameter value.
///
/// At a break the two sides can disagree, so a plain derivative is not
/// enough to say what the shape does there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The limit from below the parameter.
    Before,
    /// The limit from above the parameter.
    After,
}

/// The side a plain derivative or tangent means at `u`: `After`, except at
/// the end of the domain, where nothing lies after.
pub(crate) fn default_side(domain: ParameterRange, u: f64) -> Side {
    if u == domain.end() {
        Side::Before
    } else {
        Side::After
    }
}

/// Fails unless `u` is in the domain and the side stays inside it.
pub(crate) fn check_side(domain: ParameterRange, u: f64, side: Side) -> Result<(), GeometryError> {
    domain.check(u)?;
    let leaves = match side {
        Side::After => u == domain.end(),
        Side::Before => u == domain.start(),
    };
    if leaves {
        Err(GeometryError::SideOutOfDomain { parameter: u, side })
    } else {
        Ok(())
    }
}

/// The highest order tried when looking for a tangent.
const TANGENT_ORDER: usize = 8;

/// Finds the first derivative that does not vanish on `side` and returns it,
/// signed so that it points the way the curve runs, but not normalized.
///
/// Near a point where `C'` is zero the curve still has a direction: that of
/// the first higher derivative that is not zero. `fetch(k)` returns the
/// derivatives of order 1 to `k`, widened to three components.
pub(crate) fn tangent_vector(
    domain: ParameterRange,
    u: f64,
    side: Side,
    tol: Tolerance,
    mut fetch: impl FnMut(usize) -> Result<Vec<[f64; 3]>, GeometryError>,
) -> Result<[f64; 3], GeometryError> {
    let mut order = TANGENT_ORDER.min(MAX_DERIVATIVE_ORDER);
    let found = loop {
        match fetch(order) {
            Ok(found) => break found,
            Err(GeometryError::UnsupportedDerivativeOrder { .. }) if order > 1 => order -= 1,
            Err(error) => return Err(error),
        }
    };
    let length = domain.length();
    let mut factorial = 1.0;
    let mut length_power = 1.0;
    for (index, vector) in found.iter().enumerate() {
        let k = index + 1;
        factorial *= k as f64;
        length_power *= length;
        let size = vector[0].hypot(vector[1]).hypot(vector[2]);
        // A NaN size is not "vanishing", so it surfaces as an error later.
        if size * length_power / factorial <= tol.linear() {
            continue;
        }
        // The leading term of C(u - h) - C(u) is (-h)^k C^(k) / k!, so
        // going backwards the direction is (-1)^(k-1) C^(k), as h > 0.
        let flip = side == Side::Before && k % 2 == 0;
        let sign = if flip { -1.0 } else { 1.0 };
        return Ok([vector[0] * sign, vector[1] * sign, vector[2] * sign]);
    }
    Err(GeometryError::UndefinedTangent { parameter: u })
}

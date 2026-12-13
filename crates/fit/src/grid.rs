use crate::parameters::distance;
use crate::{FitError, Parameterization};
use geometry::Point3;
use std::fmt;

/// One of a surface's two parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    U,
    V,
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::U => "u",
            Self::V => "v",
        })
    }
}

/// What was wrong with the parameters of one direction of a grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParameterFault {
    /// Parameter `index` came out equal to the one before it: the two lines of
    /// the grid are the same points, or nearly so beside its size.
    Coincident { index: usize },
}

impl fmt::Display for ParameterFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Coincident { index } => {
                write!(f, "parameter {index} equals the one before it")
            }
        }
    }
}

/// The parameters of a grid's lines in each direction.
#[derive(Debug, Clone, PartialEq)]
pub struct GridParameters {
    pub u: Vec<f64>,
    pub v: Vec<f64>,
}

/// Parameters for a grid of points, `points[k * v_count + l]` being the point
/// at `u` index `k` and `v` index `l`.
///
/// The whole grid shares one list in each direction. A step from one line of
/// points to the next counts as the sum, over every pair of points it joins,
/// of their distance raised to the exponent of `parameterization`. The running
/// sums are divided by the total, as for a curve. The first parameter is
/// exactly 0, the last exactly 1, and each is strictly greater than the one
/// before.
///
/// With an exponent over 0, a longer line thus has more say than a short one,
/// and a line that is one point, such as a pole, has none. If rounding has
/// spread the points of a pole, it still has next to none with
/// centripetal parameters or chord length. With exponent 0 every step counts
/// the same. Points may be equal within a line as long as each step moves some
/// point.
///
/// Fails, in this order, with:
///
/// 1. [`FitError::TooFewPoints`] if a count is under 2, `u_count` first;
/// 2. [`FitError::GridCountMismatch`] if `points.len()` is not
///    `u_count * v_count`;
/// 3. [`FitError::NonFinitePoint`], with the index into `points`;
/// 4. for `u`, then for `v`:
///    - [`FitError::Overflow`] if a distance or the total is not finite;
///    - [`FitError::CollapsedGrid`] if no step moves any point;
///    - [`FitError::GridParameters`] with [`ParameterFault::Coincident`] at
///      the first step that moves no point, or is so small beside the total
///      that two parameters come out equal.
pub fn grid_parameters(
    points: &[Point3],
    u_count: usize,
    v_count: usize,
    parameterization: Parameterization,
) -> Result<GridParameters, FitError> {
    for count in [u_count, v_count] {
        if count < 2 {
            return Err(FitError::TooFewPoints { count });
        }
    }
    check_grid_count(u_count, v_count, points.len())?;
    if let Some(index) = points
        .iter()
        .position(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()))
    {
        return Err(FitError::NonFinitePoint { index });
    }
    // The points that step `i` joins, one pair for each line.
    let u_step = |i: usize| {
        (0..v_count).map(move |l| (&points[(i - 1) * v_count + l], &points[i * v_count + l]))
    };
    let v_step = |i: usize| {
        (0..u_count).map(move |k| (&points[k * v_count + i - 1], &points[k * v_count + i]))
    };
    Ok(GridParameters {
        u: shared_parameters(u_count, u_step, parameterization, Direction::U)?,
        v: shared_parameters(v_count, v_step, parameterization, Direction::V)?,
    })
}

fn shared_parameters<'a, I: Iterator<Item = (&'a Point3, &'a Point3)>>(
    count: usize,
    step: impl Fn(usize) -> I,
    parameterization: Parameterization,
    direction: Direction,
) -> Result<Vec<f64>, FitError> {
    let mut sums = vec![0.0];
    // The first step that moves no point.
    let mut still = None;
    let mut collapsed = true;
    let mut total = 0.0;
    for i in 1..count {
        let mut moves = false;
        let mut sum = 0.0;
        for (a, b) in step(i) {
            let d = distance(a, b);
            if !d.is_finite() {
                return Err(FitError::Overflow);
            }
            moves |= a != b;
            sum += parameterization.weigh(d);
        }
        if moves {
            collapsed = false;
        } else if still.is_none() {
            still = Some(i);
        }
        total += sum;
        sums.push(total);
    }
    if !total.is_finite() {
        return Err(FitError::Overflow);
    }
    if collapsed {
        return Err(FitError::CollapsedGrid { direction });
    }
    let mut parameters: Vec<f64> = sums.iter().map(|s| s / total).collect();
    parameters[count - 1] = 1.0;
    match (1..count).find(|&i| still == Some(i) || parameters[i] <= parameters[i - 1]) {
        Some(index) => Err(FitError::GridParameters {
            direction,
            fault: ParameterFault::Coincident { index },
        }),
        None => Ok(parameters),
    }
}

fn check_grid_count(u_count: usize, v_count: usize, found: usize) -> Result<(), FitError> {
    let expected = u_count.saturating_mul(v_count);
    if found != expected {
        return Err(FitError::GridCountMismatch { expected, found });
    }
    Ok(())
}

use crate::least_squares::point_rows;
use crate::parameters::distance;
use crate::schoenberg_whitney::check_columns;
use crate::{EndCondition, FitError, Parameterization, least_squares_control_points};
use geometry::Point3;
use nurbs::{KnotVector, NurbsSurface};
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
    /// Parameter `index` is NaN or infinite.
    NonFinite { index: usize },
    /// Parameter `index` is smaller than the one before it.
    NotSorted { index: usize },
    /// Parameter `index` is outside the knots' domain, or NaN.
    OutOfDomain { index: usize, parameter: f64 },
    /// The first and last parameter are equal.
    EmptyDomain { parameter: f64 },
    /// Basis function `basis` has no parameter of its own in its support.
    SchoenbergWhitney { basis: usize },
    /// The parameters barely determine control point `column`.
    RankDeficient { ratio: f64, column: usize },
    /// Parameter `index` came out equal to the one before it: the two lines of
    /// the grid are the same points, or nearly so beside its size.
    Coincident { index: usize },
}

impl fmt::Display for ParameterFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { index } => write!(f, "parameter {index} is not finite"),
            Self::NotSorted { index } => {
                write!(f, "parameter {index} is less than the one before it")
            }
            Self::OutOfDomain { index, parameter } => {
                write!(
                    f,
                    "parameter {index}, {parameter}, is outside the knots' domain"
                )
            }
            Self::EmptyDomain { parameter } => {
                write!(f, "the first and last parameter are both {parameter}")
            }
            Self::SchoenbergWhitney { basis } => {
                write!(f, "basis function {basis} has no parameter of its own")
            }
            Self::RankDeficient { ratio, column } => write!(
                f,
                "the parameters barely determine control point {column}: \
                 the rank ratio is {ratio}"
            ),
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

pub(crate) fn check_grid_count(
    u_count: usize,
    v_count: usize,
    found: usize,
) -> Result<(), FitError> {
    let expected = u_count.saturating_mul(v_count);
    if found != expected {
        return Err(FitError::GridCountMismatch { expected, found });
    }
    Ok(())
}

/// The control net on exactly `u_knots` and `v_knots`, with weights all 1,
/// that is nearest to a grid of rows: it minimises the sum over the grid of
/// `|S(u_k, v_l) - rows[k * v_count + l]|^2`, where `v_count` is the number of
/// `v_parameters`.
///
/// Control point `(i, j)` is at `i * nv + j` for `nv` control points along
/// `v`, as in [`NurbsSurface`]. A row is `K` numbers, such as the coordinates
/// of a point.
///
/// Every line along `v` is fitted first, then every column of the result along
/// `u`. The matrix of the whole problem is the Kronecker product of the two
/// directions' matrices, so this is the exact minimiser. No boundary is fixed:
/// the corners of the surface are near the grid's and not on them.
///
/// The parameters of each direction are non-decreasing and in its knots'
/// domain, both ends included. The first and last need not be the domain's
/// ends. Every row counts, also at equal parameters. Each column of the rows is
/// fitted on its own, as by [`least_squares_control_points`]: it gives the same
/// bits whatever the others hold, and a constant column gives its constant, bit
/// for bit.
///
/// Fails, in this order, with:
///
/// 1. [`FitError::GridCountMismatch`] unless `rows.len()` is the product of
///    the parameter counts;
/// 2. [`FitError::NonFinitePoint`], with the index into `rows`;
/// 3. [`FitError::GridParameters`] for `u`, then for `v`: the first parameter
///    that is [`OutOfDomain`](ParameterFault::OutOfDomain) (NaN too) or
///    [`NotSorted`](ParameterFault::NotSorted), then
///    [`SchoenbergWhitney`](ParameterFault::SchoenbergWhitney);
/// 4. [`FitError::Overflow`], or [`FitError::GridParameters`] with
///    [`RankDeficient`](ParameterFault::RankDeficient), from the fit of the
///    lines along `v`, then of the columns along `u`.
pub fn least_squares_surface_control_points<const K: usize>(
    u_knots: &KnotVector,
    v_knots: &KnotVector,
    u_parameters: &[f64],
    v_parameters: &[f64],
    rows: &[[f64; K]],
) -> Result<Vec<[f64; K]>, FitError> {
    let (mu, mv) = (u_parameters.len(), v_parameters.len());
    check_grid_count(mu, mv, rows.len())?;
    if let Some(index) = rows.iter().position(|r| r.iter().any(|x| !x.is_finite())) {
        return Err(FitError::NonFinitePoint { index });
    }
    let (nu, nv) = (u_knots.control_point_count(), v_knots.control_point_count());
    check_columns(u_knots, u_parameters, 0..nu).map_err(|e| in_grid(Direction::U, e))?;
    check_columns(v_knots, v_parameters, 0..nv).map_err(|e| in_grid(Direction::V, e))?;

    let mut across = vec![[0.0; K]; mu * nv];
    for (k, line) in rows.chunks(mv).enumerate() {
        let control = least_squares_control_points(
            v_knots,
            v_parameters,
            line,
            EndCondition::Free,
            EndCondition::Free,
        )
        .map_err(|e| in_grid(Direction::V, e))?;
        across[k * nv..(k + 1) * nv].copy_from_slice(&control);
    }
    let mut net = vec![[0.0; K]; nu * nv];
    for j in 0..nv {
        let column: Vec<[f64; K]> = (0..mu).map(|k| across[k * nv + j]).collect();
        let control = least_squares_control_points(
            u_knots,
            u_parameters,
            &column,
            EndCondition::Free,
            EndCondition::Free,
        )
        .map_err(|e| in_grid(Direction::U, e))?;
        for (i, c) in control.into_iter().enumerate() {
            net[i * nv + j] = c;
        }
    }
    Ok(net)
}

/// The surface of [`least_squares_surface_control_points`] for points in
/// model space, with weights all 1. Its errors are those, with
/// [`FitError::Nurbs`] for any the surface itself refuses.
pub fn least_squares_surface(
    u_knots: KnotVector,
    v_knots: KnotVector,
    u_parameters: &[f64],
    v_parameters: &[f64],
    points: &[Point3],
) -> Result<NurbsSurface, FitError> {
    let net = least_squares_surface_control_points(
        &u_knots,
        &v_knots,
        u_parameters,
        v_parameters,
        &point_rows(points),
    )?;
    surface_from_rows(u_knots, v_knots, &net)
}

pub(crate) fn surface_from_rows(
    u_knots: KnotVector,
    v_knots: KnotVector,
    net: &[[f64; 3]],
) -> Result<NurbsSurface, FitError> {
    let weights = vec![1.0; net.len()];
    let points = net.iter().map(|c| Point3::new(c[0], c[1], c[2])).collect();
    Ok(NurbsSurface::new(u_knots, v_knots, points, weights)?)
}

/// Gives a parameter error of one direction its direction.
fn in_grid(direction: Direction, error: FitError) -> FitError {
    let fault = match error {
        FitError::ParameterOutOfDomain { index, parameter } => {
            ParameterFault::OutOfDomain { index, parameter }
        }
        FitError::ParametersNotSorted { index } => ParameterFault::NotSorted { index },
        FitError::SchoenbergWhitney { basis } => ParameterFault::SchoenbergWhitney { basis },
        FitError::RankDeficient { ratio, column } => {
            ParameterFault::RankDeficient { ratio, column }
        }
        other => return other,
    };
    FitError::GridParameters { direction, fault }
}

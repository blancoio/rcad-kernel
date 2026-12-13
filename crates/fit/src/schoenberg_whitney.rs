use crate::FitError;
use nurbs::KnotVector;
use std::ops::Range;

/// Checks the Schoenberg-Whitney condition: that the basis functions of
/// `knots` can each be given a parameter of their own, strictly increasing,
/// at which the function is non-zero. When it holds, the least-squares
/// matrix of the basis functions at `parameters` has full column rank, so
/// a fit on these knots has a unique solution (Schoenberg and Whitney, 1953;
/// de Boor, *A Practical Guide to Splines*, chapter XIII).
///
/// Basis function `j` of degree `p` is non-zero strictly inside
/// `(knots[j], knots[j + p + 1])`, and the first and last are also non-zero
/// at the domain's start and end. The check matches each function in turn
/// to the earliest unused parameter inside its support. Supports start and
/// end in increasing order, so a parameter passed over is no use to any
/// later function, and a greedy match succeeds whenever any match does.
///
/// `parameters` must be sorted and inside the knots' domain. Fails with
/// [`FitError::SchoenbergWhitney`] naming the first function left without a
/// parameter.
pub fn check_schoenberg_whitney(knots: &KnotVector, parameters: &[f64]) -> Result<(), FitError> {
    check_columns(knots, parameters, 0..knots.control_point_count())
}

/// [`check_schoenberg_whitney`] for the basis functions in `columns` alone:
/// whether those columns of the least-squares matrix are independent. An
/// empty range still checks the parameters.
///
/// The condition decides this for any columns, not only for all of them. The
/// matrix is totally positive, and a minor of it is positive exactly when
/// every function taken is non-zero at the parameter it is paired with
/// (de Boor, "Total positivity of the spline collocation matrix", 1976).
pub(crate) fn check_columns(
    knots: &KnotVector,
    parameters: &[f64],
    columns: Range<usize>,
) -> Result<(), FitError> {
    let domain = knots.domain();
    for (index, &parameter) in parameters.iter().enumerate() {
        if !(domain.start() <= parameter && parameter <= domain.end()) {
            return Err(FitError::ParameterOutOfDomain { index, parameter });
        }
        if index > 0 && parameter < parameters[index - 1] {
            return Err(FitError::ParametersNotSorted { index });
        }
    }
    let k = knots.as_slice();
    let p = knots.degree();
    let n = knots.control_point_count();
    let mut next = 0;
    // The parameter given to the previous function; equal parameters give
    // equal rows, so the next function needs a larger one.
    let mut matched: Option<f64> = None;
    for basis in columns {
        let (lo, hi) = (k[basis], k[basis + p + 1]);
        loop {
            let Some(&t) = parameters.get(next) else {
                return Err(FitError::SchoenbergWhitney { basis });
            };
            let below_hi = t < hi || (basis == n - 1 && t == hi);
            if !below_hi {
                // Every later parameter is at least as large.
                return Err(FitError::SchoenbergWhitney { basis });
            }
            next += 1;
            let above_lo = lo < t || (basis == 0 && t == lo);
            let fresh = matched.is_none_or(|m| m < t);
            if above_lo && fresh {
                matched = Some(t);
                break;
            }
        }
    }
    Ok(())
}

use crate::FitError;
use crate::approximation::norm;
use crate::least_squares::{check_point_count, point_rows, point_rows_2d};
use crate::schoenberg_whitney::check_columns;
use geometry::{Point2, Point3};
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2};

/// How far the curve can be from the straight lines between its data points,
/// to rounding.
///
/// For each two neighbouring parameters, every point of the curve between
/// them is within this distance of the segment between their points. Points
/// at one parameter count as one, their mean. The bound is the largest
/// distance from a segment to the control points of the curve's Bezier pieces
/// over it, since a piece with positive weights stays inside the hull of its
/// control points. It is not tight: on a smooth curve through data close
/// together it is about twice the largest distance for degree 2, and 4/3 of
/// it for degree 3. The weights may be as small, as large and as far apart as
/// a curve can have them.
///
/// It compares the curve with the data, not with what the data was taken
/// from. If that is known to be within `s` of the segments, the curve is
/// within this bound plus `s` of it.
///
/// Fails, in this order, with:
///
/// 1. [`FitError::PointCountMismatch`] if there is not one point for each
///    parameter;
/// 2. at the first faulty parameter, [`FitError::ParameterOutOfDomain`] or
///    [`FitError::ParametersNotSorted`];
/// 3. [`FitError::TooFewPoints`] for fewer than two different parameters;
/// 4. [`FitError::NonFinitePoint`];
/// 5. [`FitError::Overflow`] if a value on the way is not finite.
pub fn curve_sag_bound(
    curve: &NurbsCurve,
    parameters: &[f64],
    points: &[Point3],
) -> Result<f64, FitError> {
    sag_bound(
        curve.knots(),
        &point_rows(curve.control_points()),
        curve.weights(),
        parameters,
        &point_rows(points),
    )
}

/// The same as [`curve_sag_bound`] for a curve in a surface's parameter
/// space, in the surface's `(u, v)`.
pub fn curve_sag_bound_2d(
    curve: &NurbsCurve2,
    parameters: &[f64],
    points: &[Point2],
) -> Result<f64, FitError> {
    sag_bound(
        curve.knots(),
        &point_rows_2d(curve.control_points()),
        curve.weights(),
        parameters,
        &point_rows_2d(points),
    )
}

fn sag_bound<const K: usize>(
    knots: &KnotVector,
    control: &[[f64; K]],
    weights: &[f64],
    parameters: &[f64],
    rows: &[[f64; K]],
) -> Result<f64, FitError> {
    check_point_count(parameters.len(), rows.len())?;
    check_columns(knots, parameters, 0..0)?;
    let groups: Vec<&[f64]> = parameters.chunk_by(|a, b| a == b).collect();
    if groups.len() < 2 {
        return Err(FitError::TooFewPoints {
            count: groups.len(),
        });
    }
    if let Some(index) = rows
        .iter()
        .position(|row| row.iter().any(|v| !v.is_finite()))
    {
        return Err(FitError::NonFinitePoint { index });
    }

    let mut nodes = Vec::with_capacity(groups.len());
    let mut rest = rows;
    for group in groups {
        let (here, after) = rest.split_at(group.len());
        nodes.push((group[0], mean(here)));
        rest = after;
    }
    let mut bound = 0.0f64;
    for pair in nodes.windows(2) {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        let mut cuts = vec![from];
        cuts.extend(knots.as_slice().iter().filter(|&&u| from < u && u < to));
        cuts.push(to);
        cuts.dedup();
        for cut in cuts.windows(2) {
            let span = knots.find_span(cut[0])?;
            for y_count in 0..=knots.degree() {
                let point = bezier_point(knots, control, weights, span, [cut[0], cut[1]], y_count);
                bound = bound.max(distance_to_segment(&point, &a, &b)?);
            }
        }
    }
    Ok(bound)
}

/// The mean, exactly the row if all are equal.
fn mean<const K: usize>(rows: &[[f64; K]]) -> [f64; K] {
    let origin = rows[0];
    std::array::from_fn(|k| {
        let sum: f64 = rows.iter().map(|row| row[k] - origin[k]).sum();
        origin[k] + sum / rows.len() as f64
    })
}

/// Control point `y_count` of the Bezier form of the curve over `[x, y]`,
/// which lies in `span`: de Boor's recurrence with the parameter `x` in the
/// first `degree - y_count` steps and `y` in the rest (Ramshaw's blossom).
///
/// Each step is a weighted mean of two points, so nothing grows.
fn bezier_point<const K: usize>(
    knots: &KnotVector,
    control: &[[f64; K]],
    weights: &[f64],
    span: usize,
    [x, y]: [f64; 2],
    y_count: usize,
) -> [f64; K] {
    let (u, p) = (knots.as_slice(), knots.degree());
    let mut points = control[span - p..=span].to_vec();
    let mut w: Vec<Scaled> = weights[span - p..=span]
        .iter()
        .map(|&w| Scaled::of(w))
        .collect();
    for r in 1..=p {
        let t = if r <= p - y_count { x } else { y };
        for i in (r..=p).rev() {
            let j = span - p + i;
            let (lo, hi) = (u[j], u[j + p - r + 1]);
            // Each share has its own difference. `1 - (t - lo) / (hi - lo)`
            // has few digits near `hi`, and a large weight would show it.
            let left = w[i - 1].times_ratio(hi - t, hi - lo);
            let right = w[i].times_ratio(t - lo, hi - lo);
            let top = left.e.max(right.e);
            let sum = shrink(left.m, top - left.e) + shrink(right.m, top - right.e);
            for k in 0..K {
                points[i][k] = shrink(points[i - 1][k], top - left.e) * (left.m / sum)
                    + shrink(points[i][k], top - right.e) * (right.m / sum);
            }
            let sum = Scaled::of(sum);
            w[i] = Scaled {
                e: sum.e + top,
                ..sum
            };
        }
    }
    points[p]
}

/// `m * 2^e`, with `1 <= m < 2`, or 0. Weights can be too far apart for an
/// `f64` to hold a product or quotient of them. `e` cannot run out: a step
/// moves it by at most a few thousand, and there are at most
/// [`MAX_DEGREE`](nurbs::MAX_DEGREE) steps.
#[derive(Clone, Copy)]
struct Scaled {
    m: f64,
    e: i32,
}

impl Scaled {
    /// `x` exactly, for a finite `x >= 0`.
    fn of(x: f64) -> Self {
        if x == 0.0 {
            // Far below every other exponent, so that a sum is scaled to
            // its other term.
            return Self {
                m: 0.0,
                e: -1 << 24,
            };
        }
        // 2^64 makes a subnormal number normal.
        let (x, shift) = if x < f64::MIN_POSITIVE {
            (x * power_of_two(64), 64)
        } else {
            (x, 0)
        };
        let (exponent, fraction) = (x.to_bits() >> 52, x.to_bits() & ((1 << 52) - 1));
        Self {
            m: f64::from_bits(1f64.to_bits() | fraction),
            e: exponent as i32 - 1023 - shift,
        }
    }

    /// `self * part / whole`, for `0 <= part` and `0 < whole`.
    fn times_ratio(self, part: f64, whole: f64) -> Self {
        let (part, whole) = (Self::of(part), Self::of(whole));
        let m = Self::of(self.m * part.m / whole.m);
        Self {
            m: m.m,
            e: m.e + self.e + part.e - whole.e,
        }
    }
}

/// `2^n`, for `-1022 <= n <= 1023`.
fn power_of_two(n: i32) -> f64 {
    f64::from_bits(((n + 1023) as u64) << 52)
}

/// `x * 2^-n` for `n >= 0`, also where `2^-n` itself is too small for an
/// `f64`.
fn shrink(x: f64, n: i32) -> f64 {
    // Any `f64` is 0 long before this.
    let n = n.min(3 * 1022);
    let (first, second) = (n.min(1022), (n - 1022).clamp(0, 1022));
    x * power_of_two(-first) * power_of_two(-second) * power_of_two(first + second - n)
}

/// The distance from `q` to the segment from `a` to `b`. Rounding in where
/// the foot is can only make it larger.
fn distance_to_segment<const K: usize>(
    q: &[f64; K],
    a: &[f64; K],
    b: &[f64; K],
) -> Result<f64, FitError> {
    let along: [f64; K] = std::array::from_fn(|k| b[k] - a[k]);
    let mut miss: [f64; K] = std::array::from_fn(|k| q[k] - a[k]);
    let length = norm(along)?;
    if length > 0.0 {
        let dot: f64 = (0..K).map(|k| miss[k] * (along[k] / length)).sum();
        let foot = (dot / length).clamp(0.0, 1.0);
        for k in 0..K {
            miss[k] -= foot * along[k];
        }
    }
    norm(miss)
}

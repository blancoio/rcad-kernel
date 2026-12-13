use crate::NurbsError;
use geometry::{Circle, Curve, ParameterRange};
use std::f64::consts::FRAC_PI_2;

/// The most arcs a circle is cut into: a full turn of quarter turns.
const MAX_ARCS: usize = 4;

/// How the parameter of a circle's spline maps to the circle's angle.
///
/// A circle written as a spline by
/// [`NurbsCurve::from_circle`](crate::NurbsCurve::from_circle) has the
/// circle's points and domain, but its parameter is not the angle, which no
/// rational curve can follow. The two agree at the joins, where arcs meet, and
/// in the middle of each arc. Between them they differ by up to 0.0161 rad
/// (quarter-turn arcs).
///
/// On an arc from join `a` to join `b`, with `h = (b - a) / 2`:
///
/// `psi(t) = (a + b) / 2 + 2 atan(((2t - a - b) / (b - a)) tan(h / 2))`.
///
/// Both directions increase, up to rounding, and map the domain onto itself. `psi` and its
/// first derivative are continuous; the second jumps at each interior join. So
/// does the inverse's. Something fitted to either must have a break there: see
/// [`joins`](Self::joins).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AngleMap {
    domain: ParameterRange,
    /// The first `arcs + 1` are the joins. The rest repeat the last one, so
    /// that equal maps compare equal.
    joins: [f64; MAX_ARCS + 1],
    arcs: usize,
}

impl AngleMap {
    /// The map for the spline
    /// [`NurbsCurve::from_circle`](crate::NurbsCurve::from_circle) makes of
    /// `circle`. It depends on the circle's domain only, not on its size or
    /// place.
    pub fn from_circle(circle: &Circle) -> Self {
        let domain = circle.domain();
        let (s, e) = (domain.start(), domain.end());
        // Not from `length()`, which can round down to a whole number of
        // quarter turns. `Circle` allows `e <= s + TAU`, so four are enough.
        let arcs = (1..MAX_ARCS)
            .find(|&n| e <= s + n as f64 * FRAC_PI_2)
            .unwrap_or(MAX_ARCS);
        let mut joins = [e; MAX_ARCS + 1];
        for (i, join) in joins.iter_mut().enumerate().take(arcs) {
            *join = s + (e - s) * i as f64 / arcs as f64;
        }
        Self {
            domain,
            joins,
            arcs,
        }
    }

    /// The circle's domain, in radians. Both the parameter and the angle range
    /// over it.
    pub fn domain(&self) -> ParameterRange {
        self.domain
    }

    /// The angles where arcs meet, with both ends of the domain, ascending: 2
    /// to 5 values. These are the spline's distinct knots.
    pub fn joins(&self) -> &[f64] {
        &self.joins[..=self.arcs]
    }

    /// The circle's angle, in radians, at the spline's parameter `t`:
    /// `psi(t)`. Exactly `t` at a join.
    ///
    /// Fails with [`NurbsError::ParameterOutOfDomain`] if `t` is NaN or
    /// outside the domain (both ends are inside).
    pub fn angle_at(&self, t: f64) -> Result<f64, NurbsError> {
        let (a, b) = self.arc_at(t)?;
        let (sin, cos) = ((b - a) / 2.0).sin_cos();
        // The angle from one end of the arc, at the share `s` of the way from
        // it. By the sum of tangents, `psi(t) - a` has the half-angle tangent
        // `s sin(h) / ((1 - s) + s cos(h))`. Nothing cancels, so a small
        // offset from a join keeps its digits; measured from the arc's middle
        // it would not.
        let offset = |s: f64| 2.0 * (s * sin).atan2((1.0 - s) + s * cos);
        let (before, after) = (t - a, b - t);
        Ok(if before <= after {
            a + offset(before / (b - a))
        } else {
            b - offset(after / (b - a))
        })
    }

    /// The spline's parameter at the circle's `angle`, in radians: the inverse
    /// of [`angle_at`](Self::angle_at). Exactly `angle` at a join.
    ///
    /// Fails with [`NurbsError::ParameterOutOfDomain`] if `angle` is NaN or
    /// outside the domain (both ends are inside). Angles are not wrapped by
    /// whole turns.
    pub fn parameter_at(&self, angle: f64) -> Result<f64, NurbsError> {
        let (a, b) = self.arc_at(angle)?;
        // `angle_at` solved for the share: `p / (p + q)` from `a`, and
        // `q / (p + q)` from `b`. Neither sine is negative.
        let p = ((angle - a) / 2.0).sin();
        let q = ((b - angle) / 2.0).sin();
        if p + q == 0.0 {
            // The arc is a few of the smallest `f64`s long and both halves
            // rounded to zero. The map is the identity to rounding there.
            return Ok(angle);
        }
        Ok(if p <= q {
            a + (b - a) * (p / (p + q))
        } else {
            b - (b - a) * (q / (p + q))
        })
    }

    /// The ends of the arc that holds `x`: at a join, the one after it.
    fn arc_at(&self, x: f64) -> Result<(f64, f64), NurbsError> {
        self.domain
            .check(x)
            .map_err(|_| NurbsError::ParameterOutOfDomain {
                parameter: x,
                domain: self.domain,
            })?;
        let i = self.joins[1..self.arcs].partition_point(|&join| join <= x);
        Ok((self.joins[i], self.joins[i + 1]))
    }
}

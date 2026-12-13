use crate::{GeometryError, ParameterRange, Surface};

/// The scales the undefined-normal rule needs from a surface.
///
/// A surface's normal is undefined where `S_u x S_v` is zero, but a tiny
/// cross product is only "zero" relative to how big the surface is. This
/// holds those sizes. Build it once per surface or face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalScale {
    size: f64,
    max_u: f64,
    max_v: f64,
}

impl NormalScale {
    /// `size` is a characteristic length `L` of the face, such as a sphere's
    /// radius, supplied by the caller. `max_su` and `max_sv` bound `|S_u|`
    /// and `|S_v|` over the face.
    ///
    /// Fails unless all three are finite and above zero. The error carries
    /// the first offending value as its extent.
    pub fn new(size: f64, max_su: f64, max_sv: f64) -> Result<Self, GeometryError> {
        for value in [size, max_su, max_sv] {
            if !(value.is_finite() && value > 0.0) {
                return Err(GeometryError::ExtentBelowTolerance { extent: value });
            }
        }
        Ok(Self {
            size,
            max_u: max_su,
            max_v: max_sv,
        })
    }

    /// Takes the largest `|S_u|` and `|S_v|` over a `per_axis` by `per_axis`
    /// grid of `s`, ends included. A `per_axis` below 2 is treated as 2.
    ///
    /// This is an estimate: a peak between grid points is missed. A
    /// caller who knows the true maxima should use [`new`](Self::new).
    ///
    /// Fails if a sample fails, or the maxima are not finite and positive.
    pub fn from_samples(
        s: &dyn Surface,
        size: f64,
        u: ParameterRange,
        v: ParameterRange,
        per_axis: usize,
    ) -> Result<Self, GeometryError> {
        let count = per_axis.max(2);
        let mut max_u = 0.0f64;
        let mut max_v = 0.0f64;
        for i in 0..count {
            let uu = grid_point(u, i, count);
            for j in 0..count {
                let vv = grid_point(v, j, count);
                let d = s.derivatives(uu, vv, 1)?;
                if let Some(su) = d.get(1, 0) {
                    max_u = max_u.max(su.length());
                }
                if let Some(sv) = d.get(0, 1) {
                    max_v = max_v.max(sv.length());
                }
            }
        }
        Self::new(size, max_u, max_v)
    }
}

/// The `i`-th of `count` points spread evenly over `range`, ends included.
fn grid_point(range: ParameterRange, i: usize, count: usize) -> f64 {
    if i + 1 == count {
        return range.end();
    }
    let t = i as f64 / (count - 1) as f64;
    // Clamped, since rounding must not step outside the domain.
    (range.start() + t * range.length()).clamp(range.start(), range.end())
}

/// Whether a surface normal is undefined: `|S_u x S_v| <= (tol / L) *
/// max|S_u| * max|S_v|`.
///
/// This is about the size of the cross product, not the angle between `S_u`
/// and `S_v`. The tolerance `tolerance` is a length, so the threshold is the
/// area of the patch that tolerance spans on a face of size `L`. The
/// comparison is `<=` and is evaluated as `cross_length * size <= tolerance *
/// max_u * max_v`, with no division.
///
/// A non-finite `cross_length` gives `true`: there is no usable normal. A
/// non-finite or non-positive `tolerance` also gives `true`, since no
/// meaningful threshold exists and the safe answer is to refuse a normal.
pub fn normal_is_undefined(cross_length: f64, scale: &NormalScale, tolerance: f64) -> bool {
    if !cross_length.is_finite() || !tolerance.is_finite() || tolerance <= 0.0 {
        return true;
    }
    cross_length * scale.size <= tolerance * scale.max_u * scale.max_v
}

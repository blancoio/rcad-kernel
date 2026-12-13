//! Helpers the fitting tests share. The basis functions here come straight
//! from their definition, so that no test checks a fit with the code the
//! fit was made with.

/// Basis function `j` of degree `p` at `t`, by the recursive Cox-de Boor
/// definition. 0/0 counts as 0, and the last span that is not empty holds
/// its right end.
pub fn naive_basis(knots: &[f64], j: usize, p: usize, t: f64) -> f64 {
    if p == 0 {
        let (lo, hi) = (knots[j], knots[j + 1]);
        let closed = t == hi && hi == knots[knots.len() - 1];
        return if lo < hi && lo <= t && (t < hi || closed) {
            1.0
        } else {
            0.0
        };
    }
    let part = |numerator: f64, denominator: f64, j: usize| {
        if denominator == 0.0 {
            0.0
        } else {
            numerator / denominator * naive_basis(knots, j, p - 1, t)
        }
    };
    part(t - knots[j], knots[j + p] - knots[j], j)
        + part(knots[j + p + 1] - t, knots[j + p + 1] - knots[j + 1], j + 1)
}

/// The spline with these knots and control points at `t`, one value per
/// column.
pub fn naive_spline<const K: usize>(
    knots: &[f64],
    degree: usize,
    control: &[[f64; K]],
    t: f64,
) -> [f64; K] {
    let mut sum = [0.0; K];
    for (j, c) in control.iter().enumerate() {
        let basis = naive_basis(knots, j, degree, t);
        for k in 0..K {
            sum[k] += basis * c[k];
        }
    }
    sum
}

/// The bits of one column, to compare without `-0.0 == 0.0`.
pub fn column_bits<const K: usize>(rows: &[[f64; K]], column: usize) -> Vec<u64> {
    rows.iter().map(|r| r[column].to_bits()).collect()
}

/// A repeatable source of numbers: xorshift64.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next number in `[lo, hi)`.
    pub fn between(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        lo + (hi - lo) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

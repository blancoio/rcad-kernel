//! Seeded placements for tests: grid-keeping ones, whole-millimetre shifts
//! and quarter turns, and general ones, any shift and any rotation.
//!
//! Every placement keeps a body inside the limits: its origin is within
//! [`MAX_MM`] of 0, as the builders require, and a body whose points are all
//! within a given reach of its own origin lands strictly inside the limit of
//! `Body::transform`. The same seed gives the same placements, bit for bit, on
//! every platform: every value is made with `+`, `-`, `*`, `/` and `sqrt`,
//! which IEEE 754 rounds the same everywhere. The one other function is the
//! `atan2` in `Frame::new`'s check that a hint is not parallel to the z axis,
//! which only accepts or refuses a draw. A platform whose `atan2` rounds
//! differently could only decide otherwise for a draw within a few ulps of the
//! angular tolerance from parallel, and then the sequence would shift.

use crate::MAX_MM;
use geometry::{Frame, Point3, Vector3};
use numeric::Tolerance;

/// `Body::transform` refuses a vertex with a coordinate at or past this many
/// linear tolerances from 0 (crates/topology/src/transform.rs).
const DYNAMIC_RANGE: f64 = 1e11;

/// The part of the limit left free for rounding in a general placement.
const MARGIN: f64 = 1e-9;

/// SplitMix64: a small seeded generator of 64-bit values, from Steele, Lea
/// and Flood, "Fast splittable pseudorandom number generators", OOPSLA 2014.
/// Each value adds the paper's `GOLDEN_GAMMA` to the state and mixes the sum
/// with `mix64variant13`, Stafford's Mix13 (the paper's figure 16). The
/// paper's own `nextLong` mixes with its `mix64`, the MurmurHash3 finalizer,
/// and so gives other values.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A value in `[0, 1)`, from the top 53 bits of the next value.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A value from 0 to `n - 1`, or 0 if `n` is 0. Each is equally likely to
    /// within `n / 2^64`.
    pub fn below(&mut self, n: u64) -> u64 {
        ((u128::from(self.next_u64()) * u128::from(n)) >> 64) as u64
    }

    /// A point in `[-1, 1)` on every axis.
    fn cube(&mut self) -> Vector3 {
        let mut c = || 2.0 * self.unit() - 1.0;
        Vector3::new(c(), c(), c())
    }

    /// A direction, every one equally likely: a point in the unit ball, away
    /// from its centre.
    fn direction(&mut self) -> Vector3 {
        loop {
            let v = self.cube();
            if (0.01..=1.0).contains(&v.dot(v)) {
                return v;
            }
        }
    }
}

/// The signed axes, in the order quarter turns are numbered by.
const AXES: [[f64; 3]; 6] = [
    [1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
];

/// One of the 24 rotations that take the model's axes onto its axes, then a
/// shift. `turn / 4` picks local z from `+x, -x, +y, -y, +z, -z`, and
/// `turn % 4` picks local x from the ones square to it, in the same order.
/// Turn 16 is no rotation. Every axis is exactly 0 or ±1 on each coordinate,
/// so a point with whole coordinates lands on one.
///
/// `None` for a turn from 24 on.
pub fn quarter_turn(turn: usize, shift: [i32; 3]) -> Option<Frame> {
    let z = *AXES.get(turn / 4)?;
    let square = |a: &&[f64; 3]| (0..3).all(|i| a[i] * z[i] == 0.0);
    let x = *AXES.iter().filter(square).nth(turn % 4)?;
    let [a, b, c] = shift.map(f64::from);
    let vector = |[x, y, z]: [f64; 3]| Vector3::new(x, y, z);
    Frame::new(
        Point3::new(a, b, c),
        vector(z),
        vector(x),
        Tolerance::default(),
    )
    .ok()
}

/// A seeded sequence of placements for a body whose points are all within
/// `reach` of its own origin.
#[derive(Debug, Clone)]
pub struct Placements {
    rng: Rng,
    bound: f64,
    tolerance: Tolerance,
}

impl Placements {
    /// Placements for a body of the given reach, in millimetres, built and
    /// moved with `tolerance`.
    ///
    /// The limit is [`MAX_MM`] or `Body::transform`'s, `1e11` linear
    /// tolerances, whichever is smaller. Each coordinate of an origin is at
    /// most [`bound`](Self::bound): the limit, less the reach, less a
    /// billionth of the limit for rounding.
    ///
    /// `None` if `reach` is negative, not finite, or leaves no room.
    pub fn new(seed: u64, reach: f64, tolerance: Tolerance) -> Option<Self> {
        let limit = MAX_MM.min(DYNAMIC_RANGE * tolerance.linear());
        let bound = limit - reach - limit * MARGIN;
        (reach >= 0.0 && bound >= 0.0).then_some(Self {
            rng: Rng::new(seed),
            bound,
            tolerance,
        })
    }

    /// How far from 0 each coordinate of an origin may be.
    pub fn bound(&self) -> f64 {
        self.bound
    }

    /// A quarter turn, every one equally likely, and a shift of whole
    /// millimetres up to the bound on each axis.
    pub fn grid(&mut self) -> Frame {
        let n = self.bound.floor() as i64;
        loop {
            let mut shift = || (self.rng.below(2 * n as u64 + 1) as i64 - n) as i32;
            let shift = [shift(), shift(), shift()];
            if let Some(frame) = quarter_turn(self.rng.below(24) as usize, shift) {
                return frame;
            }
        }
    }

    /// An origin up to the bound on each axis and a rotation, every one
    /// equally likely: local z in any direction, then local x in any direction
    /// square to it.
    pub fn general(&mut self) -> Frame {
        let o = self.rng.cube() * self.bound;
        let origin = Point3::new(o.x, o.y, o.z);
        loop {
            let z = self.rng.direction();
            let hint = self.rng.direction();
            if let Ok(frame) = Frame::new(origin, z, hint, self.tolerance) {
                return frame;
            }
        }
    }
}

//! Shared fixtures: surfaces, hand-built p-curves and the helpers that read
//! a result.
//!
//! A `Line2` is built by hand, so every end is an exact number: the end at
//! `t` is `origin + velocity * t`, the same formula `Line2::evaluate` uses.

use geometry::{
    Cone, Cylinder, Frame, GeometryError, Line2, LoopPcurve, ParameterRange, Point2, Point3,
    SeamError, Surface, Vector2, Vector3, place_loops,
};
use numeric::Tolerance;

pub use std::f64::consts::{PI, TAU};

pub const FULL: ParameterRange = ParameterRange::FULL_TURN;

/// What `place_loops` returns: the ranges of `u` and of `v`.
pub type Ranges = ((f64, f64), (f64, f64));

/// The two periodic surfaces that exist on this branch. The sphere (G6) and
/// the torus (G7) get a variant each when they land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Cylinder,
    Cone,
}

pub const KINDS: [Kind; 2] = [Kind::Cylinder, Kind::Cone];

/// The cone's half angle. Its tangent is not a round number, so a cone's
/// `rmax` is exact only where a rim sits at `v = 0` (radius 1).
pub const HALF_ANGLE: f64 = 0.5;

/// A tolerance with this linear part and the default angular part.
pub fn tol(linear: f64) -> Tolerance {
    Tolerance::new(linear, Tolerance::default().angular()).unwrap()
}

pub fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

pub fn world() -> Frame {
    Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        Tolerance::default(),
    )
    .unwrap()
}

/// A surface of radius 1 with a full turn in `u`. The cone has its widest
/// rim at `v = 0` (radius 1) and narrows towards negative `v`; its `v`
/// domain, like the cylinder's, is wide because `place_loops` does not read
/// it.
pub fn surface(kind: Kind, tolerance: Tolerance) -> Box<dyn Surface> {
    surface_with(kind, 1.0, FULL, tolerance).unwrap()
}

/// As [`surface`], of this radius (the cone's at `v = 0`) and `u` domain.
pub fn surface_with(
    kind: Kind,
    radius: f64,
    u: ParameterRange,
    tolerance: Tolerance,
) -> Result<Box<dyn Surface>, GeometryError> {
    Ok(match kind {
        Kind::Cylinder => Box::new(Cylinder::new(
            world(),
            radius,
            u,
            range(-1.0, 1.0),
            tolerance,
        )?),
        Kind::Cone => Box::new(Cone::new(
            world(),
            radius,
            HALF_ANGLE,
            u,
            range(-0.25, 1.0),
            tolerance,
        )?),
    })
}

/// The cone with its half angle, to work `rmax` out the way the spec does.
pub fn cone(tolerance: Tolerance) -> Cone {
    Cone::new(world(), 1.0, HALF_ANGLE, FULL, range(-0.25, 1.0), tolerance).unwrap()
}

pub fn cylinder(radius: f64, tolerance: Tolerance) -> Cylinder {
    Cylinder::new(world(), radius, FULL, range(-1.0, 1.0), tolerance).unwrap()
}

/// What building a surface of this kind over `(low, high)` says: `Ok` for a
/// range of at most a turn, `ExceedsFullTurn` for a longer one.
pub fn builds_over(
    kind: Kind,
    low: f64,
    high: f64,
    tolerance: Tolerance,
) -> Result<(), GeometryError> {
    surface_with(kind, 1.0, range(low, high), tolerance).map(|_| ())
}

/// A p-curve running with its parameter, over `t` in `[0, t_end]`.
pub fn pc(origin: (f64, f64), velocity: (f64, f64), t_end: f64) -> LoopPcurve {
    LoopPcurve {
        pcurve: Line2::new(
            Point2::new(origin.0, origin.1),
            Vector2::new(velocity.0, velocity.1),
            range(0.0, t_end),
        )
        .unwrap(),
        forwards: true,
    }
}

/// The same p-curve, run against its parameter.
pub fn against(p: LoopPcurve) -> LoopPcurve {
    LoopPcurve {
        forwards: false,
        ..p
    }
}

/// A line along `u` at height `v`, `width` long, running with `u`.
pub fn arc(u: f64, v: f64, width: f64) -> LoopPcurve {
    pc((u, v), (1.0, 0.0), width)
}

/// A line of constant `u` (a ruling), from height `v` to `v + height`.
pub fn ruling(u: f64, v: f64, height: f64) -> LoopPcurve {
    pc((u, v), (0.0, 1.0), height)
}

pub fn pt(u: f64, v: f64) -> Point2 {
    Point2::new(u, v)
}

/// Where a halfedge starts and ends, in the order it is run: the line at the
/// two ends of its domain by `origin + velocity * t`, swapped if it runs
/// against its parameter.
pub fn ends(p: &LoopPcurve) -> [(f64, f64); 2] {
    let at = |t: f64| {
        let o = p.pcurve.origin();
        let w = p.pcurve.velocity();
        (o.u + w.u * t, o.v + w.v * t)
    };
    let domain = geometry::Curve2::domain(&p.pcurve);
    let (a, b) = (at(domain.start()), at(domain.end()));
    if p.forwards { [a, b] } else { [b, a] }
}

/// The `u` of the start of a halfedge, as it is run.
pub fn start_u(p: &LoopPcurve) -> f64 {
    ends(p)[0].0
}

/// The `u` of the end of a halfedge, as it is run.
pub fn end_u(p: &LoopPcurve) -> f64 {
    ends(p)[1].0
}

pub fn origin_u(p: &LoopPcurve) -> f64 {
    p.pcurve.origin().u
}

/// Calls `place_loops`, leaving `loops` and `points` as it left them.
pub fn place(
    surface: &dyn Surface,
    loops: &mut Vec<Vec<LoopPcurve>>,
    points: &mut Vec<Point2>,
    tolerance: Tolerance,
) -> Result<Ranges, SeamError> {
    place_loops(
        surface,
        loops.as_mut_slice(),
        points.as_mut_slice(),
        tolerance,
    )
}

/// One loop, no points: places it and returns the ranges, which must be `Ok`.
pub fn place_one(
    surface: &dyn Surface,
    loop0: Vec<LoopPcurve>,
    tolerance: Tolerance,
) -> (Ranges, Vec<LoopPcurve>) {
    let mut loops = vec![loop0];
    let mut points = Vec::new();
    let ranges = place(surface, &mut loops, &mut points, tolerance)
        .unwrap_or_else(|e| panic!("place_loops failed: {e:?}"));
    (ranges, loops.remove(0))
}

/// The `n`th power of two.
pub fn pow2(n: i32) -> f64 {
    2f64.powi(n)
}

//! Shared fixtures: the shapes, the edges of a face, and the checks.
//!
//! `Geo` is a cylinder (`slope == 0.0`) or a cone (`slope > 0.0`; its half
//! angle is `atan(slope)`, so its radius at `v` is `radius + v * slope`). It
//! builds the 3D edges of a face from its own frame, and the surface (with a
//! placeholder domain, as STEP import gives it) from any frame.

use geometry::{
    ANGLE_GRID, Circle, ClosedFormPcurve, Cone, Curve, Curve2, Cylinder, Frame, Line, Line2,
    LoopPcurve, ParameterRange, Point2, Point3, Surface, Vector3, closed_form_pcurve,
};
use numeric::Tolerance;
use std::f64::consts::{PI, TAU};

pub type Range = ((f64, f64), (f64, f64));

pub fn tol() -> Tolerance {
    Tolerance::default()
}

pub fn linear(length: f64) -> Tolerance {
    Tolerance::new(length, tol().angular()).unwrap()
}

pub fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

pub fn world() -> Frame {
    Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        tol(),
    )
    .unwrap()
}

/// `f` turned by `angle` about its own z axis, moved by `dz` along it.
pub fn turned(f: &Frame, angle: f64, dz: f64) -> Frame {
    let hint = f.x_axis() * angle.cos() + f.y_axis() * angle.sin();
    Frame::new(f.origin() + f.z_axis() * dz, f.z_axis(), hint, tol()).unwrap()
}

/// A tilted frame away from the origin, to show that nothing reads the model
/// axes.
pub fn tilted() -> Frame {
    Frame::new(
        Point3::new(10.0, -20.0, 30.0),
        Vector3::new(1.0, 2.0, 3.0),
        Vector3::new(1.0, 0.0, 0.0),
        tol(),
    )
    .unwrap()
}

// ---- The surfaces and their edges -------------------------------------------

#[derive(Clone, Copy)]
pub struct Geo {
    pub frame: Frame,
    pub radius: f64,
    pub slope: f64,
}

pub struct Edge {
    pub curve: Box<dyn Curve>,
    pub forwards: bool,
}

pub fn cylinder(radius: f64) -> Geo {
    Geo {
        frame: world(),
        radius,
        slope: 0.0,
    }
}

pub fn cone(radius: f64, slope: f64) -> Geo {
    Geo {
        frame: world(),
        radius,
        slope,
    }
}

impl Geo {
    pub fn with_frame(self, frame: Frame) -> Geo {
        Geo { frame, ..self }
    }

    /// The same shape with its frame turned by `angle` about its axis and
    /// moved by `dz` along it.
    pub fn turned(self, angle: f64, dz: f64) -> Geo {
        self.with_frame(turned(&self.frame, angle, dz))
    }

    pub fn radius_at(&self, z: f64) -> f64 {
        self.radius + z * self.slope
    }

    pub fn is_cone(&self) -> bool {
        self.slope != 0.0
    }

    /// The surface with a placeholder domain: one turn, and a long `v`.
    pub fn surface(&self, tolerance: Tolerance) -> Box<dyn Surface> {
        let big = 1e6 * self.radius.max(1.0);
        if self.is_cone() {
            Box::new(
                Cone::new(
                    self.frame,
                    self.radius,
                    self.slope.atan(),
                    ParameterRange::FULL_TURN,
                    range(0.0, big),
                    tolerance,
                )
                .unwrap(),
            )
        } else {
            Box::new(
                Cylinder::new(
                    self.frame,
                    self.radius,
                    ParameterRange::FULL_TURN,
                    range(-big, big),
                    tolerance,
                )
                .unwrap(),
            )
        }
    }

    /// The point `S(u, v)` from the definition, for any `u`.
    pub fn plain(&self, u: f64, v: f64) -> [f64; 3] {
        let f = &self.frame;
        let r = self.radius_at(v);
        let (o, x, y, z) = (f.origin(), f.x_axis(), f.y_axis(), f.z_axis());
        [
            o.x + r * u.cos() * x.x + r * u.sin() * y.x + v * z.x,
            o.y + r * u.cos() * x.y + r * u.sin() * y.y + v * z.y,
            o.z + r * u.cos() * x.z + r * u.sin() * y.z + v * z.z,
        ]
    }

    /// A circle at height `z`, from angle `a0` to `a1` of this frame.
    pub fn arc(&self, z: f64, a0: f64, a1: f64, forwards: bool) -> Edge {
        let f = turned(&self.frame, 0.0, z);
        Edge {
            curve: Box::new(Circle::new(f, self.radius_at(z), range(a0, a1), tol()).unwrap()),
            forwards,
        }
    }

    /// The line at angle `a` from height `z0` to `z1` (a ruling of the cone).
    pub fn ruling(&self, a: f64, z0: f64, z1: f64, forwards: bool) -> Edge {
        let f = &self.frame;
        let (c, s) = (a.cos(), a.sin());
        let r0 = self.radius_at(z0);
        let origin = f.origin() + f.x_axis() * (r0 * c) + f.y_axis() * (r0 * s) + f.z_axis() * z0;
        let direction = f.x_axis() * (self.slope * c) + f.y_axis() * (self.slope * s) + f.z_axis();
        let length = (z1 - z0) * (1.0 + self.slope * self.slope).sqrt();
        Edge {
            curve: Box::new(Line::new(origin, direction, range(0.0, length), tol()).unwrap()),
            forwards,
        }
    }

    /// The face between angles `a0` and `a1` and heights `z0` and `z1`, as the
    /// loop bottom arc, ruling up at `a1`, top arc back, ruling down at `a0`.
    pub fn patch(&self, a0: f64, a1: f64, z0: f64, z1: f64) -> Vec<Edge> {
        vec![
            self.arc(z0, a0, a1, true),
            self.ruling(a1, z0, z1, true),
            self.arc(z1, a0, a1, false),
            self.ruling(a0, z0, z1, false),
        ]
    }

    /// A window cut out of a face: the loop runs the other way round.
    pub fn window(&self, a0: f64, a1: f64, z0: f64, z1: f64) -> Vec<Edge> {
        vec![
            self.ruling(a0, z0, z1, true),
            self.arc(z1, a0, a1, true),
            self.ruling(a1, z0, z1, false),
            self.arc(z0, a0, a1, false),
        ]
    }
}

/// The p-curves of every edge of every loop, from the closed forms.
pub fn pcurves(surface: &dyn Surface, loops: &[Vec<Edge>]) -> Vec<Vec<LoopPcurve>> {
    loops
        .iter()
        .map(|l| {
            l.iter()
                .map(|e| match closed_form_pcurve(&*e.curve, surface, tol()) {
                    Ok(ClosedFormPcurve::Line(pcurve)) => LoopPcurve {
                        pcurve,
                        forwards: e.forwards,
                    },
                    other => panic!("expected a Line2, got {other:?}"),
                })
                .collect()
        })
        .collect()
}

/// `line` with `turns` whole turns added to its `u` origin.
pub fn turn_origin(l: &LoopPcurve, turns: f64) -> LoopPcurve {
    let o = l.pcurve.origin();
    LoopPcurve {
        pcurve: Line2::new(
            Point2::new(o.u + turns * TAU, o.v),
            l.pcurve.velocity(),
            l.pcurve.domain(),
        )
        .unwrap(),
        forwards: l.forwards,
    }
}

// ---- Reading a result -------------------------------------------------------

/// The ends of a halfedge in the direction it runs, by the formula that
/// `Line2::evaluate` uses.
pub fn ends(l: &LoopPcurve) -> (Point2, Point2) {
    let (o, w, d) = (l.pcurve.origin(), l.pcurve.velocity(), l.pcurve.domain());
    let at = |t: f64| Point2::new(o.u + w.u * t, o.v + w.v * t);
    let (a, b) = (at(d.start()), at(d.end()));
    if l.forwards { (a, b) } else { (b, a) }
}

/// The lowest `u` over the ends of a loop's p-curves.
pub fn lowest(l: &[LoopPcurve]) -> f64 {
    l.iter()
        .flat_map(|p| {
            let (a, b) = ends(p);
            [a.u, b.u]
        })
        .fold(f64::INFINITY, f64::min)
}

pub fn place(
    geo: &Geo,
    tolerance: Tolerance,
    loops: &mut [Vec<LoopPcurve>],
    points: &mut [Point2],
) -> Range {
    let surface = geo.surface(tolerance);
    match geometry::place_loops(&*surface, loops, points, tolerance) {
        Ok(r) => r,
        Err(e) => panic!("expected a placement, got {e:?}"),
    }
}

/// 17 parameters over `d`, the first and the last exactly its ends.
pub fn samples(d: ParameterRange) -> Vec<f64> {
    (0..=16)
        .map(|i| {
            if i == 16 {
                d.end()
            } else {
                d.start() + d.length() * (i as f64) / 16.0
            }
        })
        .collect()
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// `max(1, radius, coordinates of the edges' ends)`, the scale of rounding.
pub fn scale(geo: &Geo, loops: &[Vec<Edge>]) -> f64 {
    let mut s = 1.0_f64.max(geo.radius);
    for e in loops.iter().flatten() {
        let d = e.curve.domain();
        for t in [d.start(), d.end()] {
            let p = e.curve.evaluate(t).unwrap();
            s = s.max(p.x.abs()).max(p.y.abs()).max(p.z.abs());
        }
    }
    s
}

/// Oracle 1: after placement every p-curve draws its 3D edge, at 17
/// parameters, within `error`.
pub fn assert_draws_edges(
    geo: &Geo,
    edges: &[Vec<Edge>],
    placed: &[Vec<LoopPcurve>],
    error: f64,
    what: &str,
) {
    assert_eq!(edges.len(), placed.len(), "{what}: loops");
    for (le, lp) in edges.iter().zip(placed) {
        assert_eq!(le.len(), lp.len(), "{what}: halfedges");
        for (i, (e, p)) in le.iter().zip(lp).enumerate() {
            assert_eq!(e.forwards, p.forwards, "{what}: sense of {i}");
            for t in samples(e.curve.domain()) {
                let q = p.pcurve.evaluate(t).unwrap();
                let c = e.curve.evaluate(t).unwrap();
                let miss = distance(geo.plain(q.u, q.v), [c.x, c.y, c.z]);
                assert!(miss <= error, "{what}: edge {i}, t = {t}: off by {miss:e}");
            }
        }
    }
}

/// Oracle 1, the other half: the same p-curves before and after, at 17
/// parameters, within `error`.
pub fn assert_same_points(
    geo: &Geo,
    before: &[Vec<LoopPcurve>],
    after: &[Vec<LoopPcurve>],
    error: f64,
    what: &str,
) {
    for (lb, la) in before.iter().zip(after) {
        for (i, (b, a)) in lb.iter().zip(la).enumerate() {
            assert_eq!(b.pcurve.domain(), a.pcurve.domain(), "{what}: domain {i}");
            assert_eq!(b.pcurve.velocity(), a.pcurve.velocity(), "{what}: velocity");
            assert_eq!(b.forwards, a.forwards, "{what}: sense");
            for t in samples(b.pcurve.domain()) {
                let (pb, pa) = (b.pcurve.evaluate(t).unwrap(), a.pcurve.evaluate(t).unwrap());
                let miss = distance(geo.plain(pb.u, pb.v), geo.plain(pa.u, pa.v));
                assert!(
                    miss <= error,
                    "{what}: edge {i}, t = {t}: moved by {miss:e}"
                );
            }
        }
    }
}

/// Oracle 3: consecutive ends agree, and every end lies in `u_range`. Where
/// the next halfedge is a line of constant `u` the snap set it to the
/// previous end exactly; any other, and the closing join of a loop, agree to
/// one `ANGLE_GRID` step (the grid rounding of a circle's angle).
pub fn assert_continuous_and_inside(placed: &[Vec<LoopPcurve>], u_range: (f64, f64), what: &str) {
    for (n, l) in placed.iter().enumerate() {
        for (i, p) in l.iter().enumerate() {
            let next = &l[(i + 1) % l.len()];
            let (_, end) = ends(p);
            let (start, _) = ends(next);
            if i + 1 < l.len() && next.pcurve.velocity().u == 0.0 {
                assert_eq!(end.u, start.u, "{what}: loop {n}, junction {i}");
            } else {
                assert!(
                    (end.u - start.u).abs() <= ANGLE_GRID,
                    "{what}: loop {n}, junction {i}: {} vs {}",
                    end.u,
                    start.u
                );
            }
            let (a, b) = ends(p);
            for e in [a, b] {
                assert!(
                    u_range.0 <= e.u && e.u <= u_range.1,
                    "{what}: loop {n}, edge {i}: end {} outside {u_range:?}",
                    e.u
                );
            }
        }
    }
}

/// The range of `v` over every end.
pub fn v_range(placed: &[Vec<LoopPcurve>]) -> (f64, f64) {
    let mut r = (f64::INFINITY, f64::NEG_INFINITY);
    for p in placed.iter().flatten() {
        let (a, b) = ends(p);
        for e in [a, b] {
            r = (r.0.min(e.v), r.1.max(e.v));
        }
    }
    r
}

/// `x` turned into `[-PI, PI]` by whole turns.
pub fn wrap(x: f64) -> f64 {
    x - TAU * (x / TAU).round()
}

/// The frame turns the tests run over: 65 values from `-PI` to `PI`
/// inclusive, with 0 among them.
pub fn frame_turns() -> Vec<f64> {
    (0..=64).map(|i| -PI + TAU * (i as f64) / 64.0).collect()
}

/// A deterministic small integer in `-limit..=limit`, from a counter.
pub fn pick(n: u64, limit: i64) -> i64 {
    let mut x = n
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 29;
    (x % (2 * limit as u64 + 1)) as i64 - limit
}

// ---- Scenarios shared by the cylinder and the cone ---------------------------

/// The bound where a snap may have moved a p-curve: the linear tolerance,
/// plus rounding.
pub fn snap_bound(geo: &Geo, edges: &[Vec<Edge>], tolerance: Tolerance) -> f64 {
    tolerance.linear() + 1e-12 * scale(geo, edges)
}

/// Oracle 5. The lateral face from angle 0 to a turn, on `base` seen through
/// a frame turned by each of 65 angles from `-PI` to `PI` (0 and both ends
/// among them). `base`'s own frame builds the 3D edges, so the seam sits at
/// a different `u` for each turn.
pub fn full_turn(base: Geo) {
    let (z0, z1) = (0.5, 1.5);
    let edges = vec![base.patch(0.0, TAU, z0, z1)];
    let bound = snap_bound(&base, &edges, tol());
    for theta in frame_turns() {
        let geo = base.turned(theta, 0.0);
        let surface = geo.surface(tol());
        let mut loops = pcurves(&*surface, &edges);
        let before = loops.clone();
        let what = format!("turn {theta}");
        let (u, v) = place(&geo, tol(), &mut loops, &mut []);
        assert_eq!(
            (u.0 / ANGLE_GRID).fract(),
            0.0,
            "{what}: start {} off the grid",
            u.0
        );
        assert_eq!(u.1, u.0 + TAU, "{what}: exactly one turn");
        let (up, down) = (&loops[0][1], &loops[0][3]);
        assert_eq!(
            up.pcurve.origin().u - down.pcurve.origin().u,
            TAU,
            "{what}: the seam p-curves are a turn apart"
        );
        assert_eq!(
            down.pcurve.origin().u,
            u.0,
            "{what}: seam down at the start"
        );
        assert_eq!(up.pcurve.origin().u, u.1, "{what}: seam up at the end");
        assert_draws_edges(&geo, &edges, &loops, bound, &what);
        assert_same_points(&geo, &before, &loops, bound, &what);
        assert_continuous_and_inside(&loops, u, &what);
        assert!(
            (v.0 - z0).abs() < 1e-12 && (v.1 - z1).abs() < 1e-12,
            "{what}: v {v:?}"
        );
        assert_eq!(v, v_range(&loops), "{what}: v is the range of the ends");
    }
}

/// Oracle 2. A patch from angle 2.8 to 3.6 (across `PI`), and the same patch
/// with the frame turned by hand by each of `turns`.
pub fn across_the_seam(base: Geo, turns: &[f64]) {
    let (z0, z1) = (0.5, 1.5);
    let edges = vec![base.patch(2.8, 3.6, z0, z1)];
    let bound = 1e-12 * scale(&base, &edges);
    let surface = base.surface(tol());
    let mut a = pcurves(&*surface, &edges);
    let before = a.clone();
    let (ua, va) = place(&base, tol(), &mut a, &mut []);
    // The patch is not a full turn: its range is the patch's, not widened.
    assert!(
        (ua.0 - 2.8).abs() < 1e-12 && (ua.1 - 3.6).abs() < 1e-12,
        "{ua:?}"
    );
    assert_draws_edges(&base, &edges, &a, bound, "across");
    assert_same_points(&base, &before, &a, bound, "across, before and after");
    assert_continuous_and_inside(&a, ua, "across");
    for &phi in turns {
        let what = format!("turned by {phi}");
        let geo = base.turned(phi, 0.0);
        let surface = geo.surface(tol());
        let mut b = pcurves(&*surface, &edges);
        let (ub, vb) = place(&geo, tol(), &mut b, &mut []);
        assert!(
            ((ub.1 - ub.0) - (ua.1 - ua.0)).abs() < 1e-12,
            "{what}: width"
        );
        assert!(
            (vb.0 - va.0).abs() < 1e-12 && (vb.1 - va.1).abs() < 1e-12,
            "{what}: v"
        );
        let d = (ua.0 - ub.0) - phi;
        assert!(
            wrap(d).abs() < 1e-12,
            "{what}: low ends differ by {} not by the turn",
            ua.0 - ub.0
        );
        assert_draws_edges(&geo, &edges, &b, bound, &what);
        assert_continuous_and_inside(&b, ub, &what);
        for (i, (pa, pb)) in a[0].iter().zip(&b[0]).enumerate() {
            for t in samples(pa.pcurve.domain()) {
                let (qa, qb) = (
                    pa.pcurve.evaluate(t).unwrap(),
                    pb.pcurve.evaluate(t).unwrap(),
                );
                let (x, y) = (base.plain(qa.u, qa.v), geo.plain(qb.u, qb.v));
                assert!(distance(x, y) <= bound, "{what}: edge {i}, t = {t}");
            }
        }
    }
}

/// Oracle 4. The outer face from angle 1.0 for a turn (heights 0 to 2) with a
/// window at each of `from` (a quarter of a radian wide, heights 0.5 to 1.5),
/// the window's p-curves given `k` whole turns extra for `k` in -3..=3, as a
/// whole and then each by its own number.
pub fn holes(base: Geo, froms: &[f64]) {
    let surface = base.surface(tol());
    for &from in froms {
        for mixed in [false, true] {
            for k in -3..=3 {
                let what = format!("window at {from}, {k} turns, mixed {mixed}");
                let edges = vec![
                    base.patch(1.0, 1.0 + TAU, 0.0, 2.0),
                    base.window(from, from + 0.25, 0.5, 1.5),
                ];
                let mut loops = pcurves(&*surface, &edges);
                let before = loops.clone();
                for (i, p) in loops[1].iter_mut().enumerate() {
                    let n = if mixed {
                        pick((i as u64) * 7 + (k + 3) as u64, 3)
                    } else {
                        k
                    };
                    *p = turn_origin(p, n as f64);
                }
                let before_moved = loops.clone();
                let (u, _) = place(&base, tol(), &mut loops, &mut []);
                let l = lowest(&loops[0]);
                let low = lowest(&loops[1]);
                assert!(
                    l <= low && low < l + TAU,
                    "{what}: lowest {low} not in [{l}, {l} + TAU)"
                );
                let want = from + TAU * ((l - from) / TAU).ceil();
                assert!(
                    (low - want).abs() < 1e-12,
                    "{what}: lowest {low}, want {want}"
                );
                assert_eq!(
                    (u.0, u.1),
                    (1.0, 1.0 + TAU),
                    "{what}: the outer loop is a turn"
                );
                let bound = snap_bound(&base, &edges, tol());
                assert_draws_edges(&base, &edges, &loops, bound, &what);
                assert_same_points(&base, &before_moved, &loops, bound, &what);
                assert_same_points(&base, &before, &loops, bound, &what);
                assert_continuous_and_inside(&loops, u, &what);
            }
        }
    }
}

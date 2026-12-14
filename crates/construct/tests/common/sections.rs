//! Helpers for the section tests: build sections, move them about, read joints.
//! Declared in `crates/construct/tests/common/mod.rs` as `pub mod sections;`.
//!
//! A section is a `Vec<NurbsCurve>`. Degree-1 segments are exact: control points are the
//! joints, bit for bit, so joints can be compared with `==`.

use geometry::Point3;
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve};
use std::f64::consts::FRAC_1_SQRT_2;

pub type Section = Vec<NurbsCurve>;
pub type Xyz = [f64; 3];

pub fn pt(a: Xyz) -> Point3 {
    Point3::new(a[0], a[1], a[2])
}

pub fn xyz(q: Point3) -> Xyz {
    [q.x, q.y, q.z]
}

pub fn tol(linear: f64, angular: f64) -> Tolerance {
    Tolerance::new(linear, angular).unwrap()
}

/// `2^e` exactly, for `e` in the normal range (-1022..=1023).
pub fn pow2(e: i32) -> f64 {
    assert!((-1022..=1023).contains(&e));
    f64::from_bits(((e + 1023) as u64) << 52)
}

/// A degree-1 segment over `[0, 1]`.
pub fn segment(a: Xyz, b: Xyz) -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        vec![pt(a), pt(b)],
        vec![1.0, 1.0],
    )
    .unwrap()
}

/// `joints.len() - 1` segments through the joints.
pub fn open_polyline(joints: &[Xyz]) -> Section {
    joints.windows(2).map(|w| segment(w[0], w[1])).collect()
}

/// `joints.len()` segments; the last returns to the first joint, bit for bit.
pub fn closed_polygon(joints: &[Xyz]) -> Section {
    let n = joints.len();
    (0..n)
        .map(|i| segment(joints[i], joints[(i + 1) % n]))
        .collect()
}

/// A regular `n`-gon, counter-clockwise seen from +z, in the plane `z`.
pub fn regular_polygon(n: usize, radius: f64, z: f64) -> Section {
    let joints: Vec<Xyz> = (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            [radius * a.cos(), radius * a.sin(), z]
        })
        .collect();
    closed_polygon(&joints)
}

/// A zig-zag open section of `n` segments in the plane `z` (n + 1 joints).
pub fn zigzag(n: usize, z: f64) -> Section {
    let joints: Vec<Xyz> = (0..=n).map(|i| [i as f64, (i % 2) as f64, z]).collect();
    open_polyline(&joints)
}

/// Joint `j` is the first control point of segment `j`; clamped curves start there exactly.
pub fn start_of(curve: &NurbsCurve) -> Xyz {
    xyz(curve.control_points()[0])
}

pub fn end_of(curve: &NurbsCurve) -> Xyz {
    xyz(*curve.control_points().last().unwrap())
}

/// The joints of a closed section (`n` of them).
pub fn joints_closed(section: &Section) -> Vec<Xyz> {
    section.iter().map(start_of).collect()
}

/// The joints of an open section (`n + 1` of them).
pub fn joints_open(section: &Section) -> Vec<Xyz> {
    let mut joints = joints_closed(section);
    joints.push(end_of(section.last().unwrap()));
    joints
}

/// The list rotated left by `k`: new segment `i` is old segment `(i + k) % n`.
pub fn rotate_list(section: &Section, k: usize) -> Section {
    let n = section.len();
    (0..n).map(|i| section[(i + k) % n].clone()).collect()
}

/// The same section with every control point mapped; knots and weights are kept.
pub fn map_points(section: &Section, f: impl Fn(Xyz) -> Xyz) -> Section {
    section
        .iter()
        .map(|c| {
            NurbsCurve::new(
                c.knots().clone(),
                c.control_points().iter().map(|&q| pt(f(xyz(q)))).collect(),
                c.weights().to_vec(),
            )
            .unwrap()
        })
        .collect()
}

pub fn translate(section: &Section, d: Xyz) -> Section {
    map_points(section, |q| [q[0] + d[0], q[1] + d[1], q[2] + d[2]])
}

/// Mirror `x -> -x`: reverses the orientation of a planar section seen from +z.
pub fn mirror_x(section: &Section) -> Section {
    map_points(section, |q| [-q[0], q[1], q[2]])
}

/// Scale by `2^s` (exact); coordinates stay finite for the `s` the tests use.
pub fn scale_pow2(section: &Section, s: i32) -> Section {
    let f = pow2(s);
    map_points(section, |q| [q[0] * f, q[1] * f, q[2] * f])
}

pub fn permute_axes(section: &Section, order: [usize; 3]) -> Section {
    map_points(section, |q| [q[order[0]], q[order[1]], q[order[2]]])
}

pub fn negate_axis(section: &Section, axis: usize) -> Section {
    map_points(section, |mut q| {
        q[axis] = -q[axis];
        q
    })
}

/// Rotate about the z axis by `theta` radians, then set z.
pub fn rotate_z_to(section: &Section, theta: f64, z: f64) -> Section {
    let (s, c) = theta.sin_cos();
    map_points(section, |q| [c * q[0] - s * q[1], s * q[0] + c * q[1], z])
}

/// A tilt about the x axis by `phi`, then a lift of `z` (planar sections in the plane z = 0).
pub fn tilt_x(section: &Section, phi: f64, z: f64) -> Section {
    let (s, c) = phi.sin_cos();
    map_points(section, |q| [q[0], q[1] * c, q[1] * s + z])
}

/// One closed rational quadratic segment: the unit circle (start at (1, 0), counter-clockwise),
/// scaled by `rx`, `ry` along x and y, rotated by `theta` about z, then moved to `center`.
/// Knots `0, 0, 0, 1/4, 1/4, 1/2, 1/2, 3/4, 3/4, 1, 1, 1`; quarter arcs with weights
/// `1, sqrt(2)/2, 1`. Parameter `t = (k + u)/4` for the angle `k pi/2 + alpha`, as in
/// `oracle/circle_params.py`. `theta = 0` is exact. First and last control points are equal bit
/// for bit.
pub fn conic_section(center: Xyz, rx: f64, ry: f64, theta: f64) -> Section {
    let w = FRAC_1_SQRT_2;
    let unit: [[f64; 2]; 9] = [
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
        [-1.0, 1.0],
        [-1.0, 0.0],
        [-1.0, -1.0],
        [0.0, -1.0],
        [1.0, -1.0],
        [1.0, 0.0],
    ];
    let (s, c) = theta.sin_cos();
    let points = unit
        .iter()
        .map(|&[x, y]| {
            let (x, y) = (rx * x, ry * y);
            pt([
                center[0] + c * x - s * y,
                center[1] + s * x + c * y,
                center[2],
            ])
        })
        .collect();
    let knots = vec![
        0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
    ];
    vec![
        NurbsCurve::new(
            KnotVector::new(2, knots).unwrap(),
            points,
            vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0],
        )
        .unwrap(),
    ]
}

/// A circle of radius `r` about the z axis at height `z`, rotated by `theta`.
pub fn circle_section(r: f64, theta: f64, z: f64) -> Section {
    conic_section([0.0, 0.0, z], r, r, theta)
}

/// The unit square with corners `(±1, ±1, z)`, joint 0 at `(1, 1)`, counter-clockwise.
pub fn unit_square(z: f64) -> Section {
    closed_polygon(&[
        [1.0, 1.0, z],
        [-1.0, 1.0, z],
        [-1.0, -1.0, z],
        [1.0, -1.0, z],
    ])
}

/// Same distance as `f64::next_up`/`next_down` in `common/mod.rs`, kept local for clarity.
pub fn up(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1)
}

pub fn down(x: f64) -> f64 {
    f64::from_bits(x.to_bits() - 1)
}

/// One closed degree-1 segment through `points` (the caller repeats the first point at the end),
/// with knots `0, 0, 1, 2, ..., m-2, m-1, m-1` for `m` points: span `i` is the straight leg from
/// point `i` to point `i + 1`, and the parameter `i + u` is `(1 - u) p_i + u p_{i+1}`. Used for
/// fixtures whose nearest points, distances and closing angles are exact.
pub fn polyline_segment(points: &[Xyz]) -> Section {
    let m = points.len();
    let mut knots = vec![0.0, 0.0];
    knots.extend((1..m - 1).map(|i| i as f64));
    knots.extend([(m - 1) as f64, (m - 1) as f64]);
    polyline_segment_with(points, knots, vec![1.0; m])
}

/// As [`polyline_segment`] with the knots and weights given.
pub fn polyline_segment_with(points: &[Xyz], knots: Vec<f64>, weights: Vec<f64>) -> Section {
    vec![
        NurbsCurve::new(
            KnotVector::new(1, knots).unwrap(),
            points.iter().map(|&q| pt(q)).collect(),
            weights,
        )
        .unwrap(),
    ]
}

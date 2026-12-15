//! Task S4: spline curves and surfaces are written as
//! `B_SPLINE_CURVE_WITH_KNOTS` and `B_SPLINE_SURFACE_WITH_KNOTS`, and as the
//! combined instance with `RATIONAL_B_SPLINE_CURVE` or `_SURFACE` when the
//! weights are not all equal.
//!
//! The golden file of a quarter cylinder patch pins the bytes. The other tests
//! read the file back with `step::read`, evaluate its splines with a small de
//! Boor written here, and compare with the kernel's own points, so a golden
//! file regenerated from a buggy writer still fails them.

use crate::corpus;

use geometry::{Curve, Curve2, Frame, Line2, ParameterRange, Plane, Point2, Point3, Vector2};
use geometry::{Surface, Vector3};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2, NurbsSurface};
use std::collections::HashMap;
use std::f64::consts::FRAC_1_SQRT_2;
use std::sync::Arc;
use step::{Part21File, RawEntity, RawInstance, Value, export_body, read};
use topology::{Body, BodyKind, Corner, EdgeGeometry, IdSource, StableId};

const GOLDEN: &str = include_str!("golden/quarter_cylinder.stp");

const RADIUS: f64 = 2.0;
const HEIGHT: f64 = 3.0;

fn knots(degree: usize, values: &[f64]) -> KnotVector {
    KnotVector::new(degree, values.to_vec()).unwrap()
}

/// The quarter of the cylinder of radius 2 about `z` from `+x` to `+y`, from
/// `z = 0` to `z = 3`. `u` runs round the axis over `[0, 1]` and `v` is the
/// height. The normal points away from the axis.
fn quarter_cylinder_surface() -> NurbsSurface {
    let w = FRAC_1_SQRT_2;
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    NurbsSurface::new(
        knots(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
        knots(1, &[0.0, 0.0, HEIGHT, HEIGHT]),
        vec![
            p(RADIUS, 0.0, 0.0),
            p(RADIUS, 0.0, HEIGHT),
            p(RADIUS, RADIUS, 0.0),
            p(RADIUS, RADIUS, HEIGHT),
            p(0.0, RADIUS, 0.0),
            p(0.0, RADIUS, HEIGHT),
        ],
        vec![1.0, 1.0, w, w, 1.0, 1.0],
    )
    .unwrap()
}

/// The quarter arc at height `z`, from `+x` to `+y` or back.
fn arc(z: f64, forwards: bool) -> NurbsCurve {
    let mut points = vec![
        Point3::new(RADIUS, 0.0, z),
        Point3::new(RADIUS, RADIUS, z),
        Point3::new(0.0, RADIUS, z),
    ];
    if !forwards {
        points.reverse();
    }
    NurbsCurve::new(
        knots(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
        points,
        vec![1.0, FRAC_1_SQRT_2, 1.0],
    )
    .unwrap()
}

/// The straight side from `a` to `b`, with the height as its parameter.
fn side(a: Point3, b: Point3) -> NurbsCurve {
    NurbsCurve::new(
        knots(1, &[0.0, 0.0, HEIGHT, HEIGHT]),
        vec![a, b],
        vec![1.0, 1.0],
    )
    .unwrap()
}

/// The p-curve from `a` to `b` in `(u, v)` over `range`.
fn pcurve(a: Point2, b: Point2, range: ParameterRange) -> Arc<Line2> {
    let length = range.end() - range.start();
    let velocity = Vector2::new((b.u - a.u) / length, (b.v - a.v) / length);
    Arc::new(Line2::new(a, velocity, range).unwrap())
}

fn geometry(curve: NurbsCurve, pcurve: Arc<Line2>) -> EdgeGeometry {
    EdgeGeometry {
        curve: Arc::new(curve),
        along: pcurve.clone(),
        against: pcurve,
    }
}

/// The quarter cylinder patch as a one-sided sheet: one face on the spline
/// surface, bounded by two arcs and two straight sides, every edge a spline
/// running the way the loop does.
fn quarter_cylinder() -> Body {
    let c = [
        Point3::new(RADIUS, 0.0, 0.0),
        Point3::new(0.0, RADIUS, 0.0),
        Point3::new(0.0, RADIUS, HEIGHT),
        Point3::new(RADIUS, 0.0, HEIGHT),
    ];
    let uv = [
        Point2::new(0.0, 0.0),
        Point2::new(1.0, 0.0),
        Point2::new(1.0, HEIGHT),
        Point2::new(0.0, HEIGHT),
    ];
    let unit = ParameterRange::new(0.0, 1.0).unwrap();
    let tall = ParameterRange::new(0.0, HEIGHT).unwrap();
    let edges = [
        geometry(arc(0.0, true), pcurve(uv[0], uv[1], unit)),
        geometry(side(c[1], c[2]), pcurve(uv[1], uv[2], tall)),
        geometry(arc(HEIGHT, false), pcurve(uv[2], uv[3], unit)),
        geometry(side(c[3], c[0]), pcurve(uv[3], uv[0], tall)),
    ];
    let [e0, e1, e2, e3] = edges;

    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(c[0], Arc::new(quarter_cylinder_surface()))
        .unwrap();
    let first = body
        .make_edge_vertex(Corner::LoneVertex(lone), c[1], e0)
        .unwrap();
    let mut last = first;
    for (i, edge) in [e1, e2].into_iter().enumerate() {
        let twin = body.halfedges().get(last).unwrap().twin();
        last = body
            .make_edge_vertex(Corner::Before(twin), c[i + 2], edge)
            .unwrap();
    }
    let twin = body.halfedges().get(last).unwrap().twin();
    let front = body
        .make_edge_face(Corner::Before(twin), Corner::Before(first), e3, None)
        .unwrap();
    let back = body.halfedges().get(front).unwrap().twin();
    let back = body.halfedges().get(back).unwrap().parent_loop().unwrap();
    let back = body.loops().get(back).unwrap().face();
    body.remove_face(back).unwrap();
    body.set_kind(BodyKind::Sheet);
    body
}

fn export(body: &Body, name: &str) -> String {
    export_body(body, &corpus::options(name)).unwrap()
}

#[test]
fn the_quarter_cylinder_is_valid() {
    assert!(quarter_cylinder().validate(Tolerance::default()).is_ok());
}

#[test]
fn the_quarter_cylinder_matches_its_golden_file() {
    assert_eq!(export(&quarter_cylinder(), "quarter_cylinder"), GOLDEN);
}

// Reading the splines back from a file.

/// The parts of an instance by keyword.
fn parts(instance: &RawInstance) -> HashMap<&str, &[Value]> {
    instance
        .parts
        .iter()
        .map(|RawEntity { keyword, params }| (keyword.as_str(), params.as_slice()))
        .collect()
}

fn int(v: &Value) -> usize {
    match v {
        Value::Integer(n) => usize::try_from(*n).unwrap(),
        other => panic!("{other:?} is not an integer"),
    }
}

fn real(v: &Value) -> f64 {
    match v {
        Value::Real(x) => *x,
        other => panic!("{other:?} is not a real"),
    }
}

fn list(v: &Value) -> &[Value] {
    match v {
        Value::List(items) => items,
        other => panic!("{other:?} is not a list"),
    }
}

fn point(file: &Part21File, v: &Value) -> Point3 {
    let Value::Reference(id) = v else {
        panic!("{v:?} is not a reference");
    };
    let instance = file.instance(id.get()).unwrap();
    assert_eq!(instance.parts[0].keyword, "CARTESIAN_POINT");
    let xyz: Vec<f64> = list(&instance.parts[0].params[1])
        .iter()
        .map(real)
        .collect();
    Point3::new(xyz[0], xyz[1], xyz[2])
}

/// Knots written distinct with multiplicities, as one flat list.
fn flat_knots(multiplicities: &Value, knots: &Value) -> Vec<f64> {
    let m = list(multiplicities).iter().map(int);
    let k = list(knots).iter().map(real);
    m.zip(k).flat_map(|(m, k)| vec![k; m]).collect()
}

/// A spline as the file gives it.
#[derive(Debug, PartialEq)]
struct FileCurve {
    degree: usize,
    knots: Vec<f64>,
    points: Vec<Point3>,
    weights: Vec<f64>,
    closed: String,
}

#[derive(Debug, PartialEq)]
struct FileSurface {
    degrees: (usize, usize),
    knots: (Vec<f64>, Vec<f64>),
    /// Rows along `u`, each a list along `v`.
    points: Vec<Vec<Point3>>,
    weights: Vec<Vec<f64>>,
    closed: (String, String),
}

fn logical(v: &Value) -> String {
    match v {
        Value::Enumeration(name) => name.clone(),
        other => panic!("{other:?} is not a logical"),
    }
}

/// The spline curve of instance `id`, simple or combined with its weights.
fn file_curve(file: &Part21File, id: u32) -> FileCurve {
    let instance = file.instance(id).unwrap();
    let parts = parts(instance);
    let (head, tail, weights) = if instance.complex {
        let head = parts["B_SPLINE_CURVE"];
        let tail = parts["B_SPLINE_CURVE_WITH_KNOTS"];
        let weights: Vec<f64> = list(&parts["RATIONAL_B_SPLINE_CURVE"][0])
            .iter()
            .map(real)
            .collect();
        (head, tail, Some(weights))
    } else {
        let all = parts["B_SPLINE_CURVE_WITH_KNOTS"];
        (&all[1..6], &all[6..], None)
    };
    let points: Vec<Point3> = list(&head[1]).iter().map(|v| point(file, v)).collect();
    let weights = weights.unwrap_or_else(|| vec![1.0; points.len()]);
    FileCurve {
        degree: int(&head[0]),
        knots: flat_knots(&tail[0], &tail[1]),
        points,
        weights,
        closed: logical(&head[3]),
    }
}

/// The spline surface of instance `id`, simple or combined with its weights.
fn file_surface(file: &Part21File, id: u32) -> FileSurface {
    let instance = file.instance(id).unwrap();
    let parts = parts(instance);
    let (head, tail, weights) = if instance.complex {
        let head = parts["B_SPLINE_SURFACE"];
        let tail = parts["B_SPLINE_SURFACE_WITH_KNOTS"];
        let weights: Vec<Vec<f64>> = list(&parts["RATIONAL_B_SPLINE_SURFACE"][0])
            .iter()
            .map(|row| list(row).iter().map(real).collect())
            .collect();
        (head, tail, Some(weights))
    } else {
        let all = parts["B_SPLINE_SURFACE_WITH_KNOTS"];
        (&all[1..8], &all[8..], None)
    };
    let points: Vec<Vec<Point3>> = list(&head[2])
        .iter()
        .map(|row| list(row).iter().map(|v| point(file, v)).collect())
        .collect();
    let weights =
        weights.unwrap_or_else(|| points.iter().map(|row| vec![1.0; row.len()]).collect());
    FileSurface {
        degrees: (int(&head[0]), int(&head[1])),
        knots: (
            flat_knots(&tail[0], &tail[2]),
            flat_knots(&tail[1], &tail[3]),
        ),
        points,
        weights,
        closed: (logical(&head[4]), logical(&head[5])),
    }
}

/// The ids of the instances that have a part with this keyword.
fn with_part(file: &Part21File, keyword: &str) -> Vec<u32> {
    file.instances
        .iter()
        .filter(|i| i.parts.iter().any(|p| p.keyword == keyword))
        .map(|i| i.id.get())
        .collect()
}

// A de Boor evaluation of the file's numbers, in homogeneous coordinates.

type H = [f64; 4];

fn lift(p: Point3, w: f64) -> H {
    [p.x * w, p.y * w, p.z * w, w]
}

fn project(h: H) -> Point3 {
    Point3::new(h[0] / h[3], h[1] / h[3], h[2] / h[3])
}

/// The point at `t` of the spline of `degree` over the flat `knots`, with
/// homogeneous control points `points`. At the last knot it uses the last
/// span of nonzero length.
fn de_boor(degree: usize, knots: &[f64], points: &[H], t: f64) -> H {
    let n = points.len();
    let mut span = degree;
    while span + 1 < n && knots[span + 1] <= t {
        span += 1;
    }
    let mut d: Vec<H> = points[span - degree..=span].to_vec();
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let i = span - degree + j;
            let alpha = (t - knots[i]) / (knots[i + degree + 1 - r] - knots[i]);
            for c in 0..4 {
                d[j][c] = (1.0 - alpha) * d[j - 1][c] + alpha * d[j][c];
            }
        }
    }
    d[degree]
}

fn eval_curve(c: &FileCurve, t: f64) -> Point3 {
    let h: Vec<H> = c
        .points
        .iter()
        .zip(&c.weights)
        .map(|(&p, &w)| lift(p, w))
        .collect();
    project(de_boor(c.degree, &c.knots, &h, t))
}

fn eval_surface(s: &FileSurface, u: f64, v: f64) -> Point3 {
    let rows: Vec<H> = s
        .points
        .iter()
        .zip(&s.weights)
        .map(|(row, weights)| {
            let h: Vec<H> = row.iter().zip(weights).map(|(&p, &w)| lift(p, w)).collect();
            de_boor(s.degrees.1, &s.knots.1, &h, v)
        })
        .collect();
    project(de_boor(s.degrees.0, &s.knots.0, &rows, u))
}

/// How far two de Boor evaluations of the same numbers may differ. Each of
/// the `levels` steps is an affine combination, which adds at most about
/// `3 eps` of the largest homogeneous coordinate `big`, and the division by
/// the weight adds one more `eps` relative; dividing by the smallest weight
/// turns that into a distance. Two evaluations, so twice that.
fn bound(levels: usize, big: f64, smallest_weight: f64) -> f64 {
    2.0 * (3.0 * levels as f64 + 1.0) * f64::EPSILON * big / smallest_weight
}

fn distance(a: Point3, b: Point3) -> f64 {
    (a - b).length()
}

fn samples(range: ParameterRange) -> impl Iterator<Item = f64> {
    (0..=16).map(move |i| range.start() + (range.end() - range.start()) * f64::from(i) / 16.0)
}

#[test]
fn the_golden_surface_evaluates_to_the_kernels_points() {
    let file = read(GOLDEN.as_bytes()).unwrap();
    let ids = with_part(&file, "B_SPLINE_SURFACE_WITH_KNOTS");
    assert_eq!(ids.len(), 1);
    let written = file_surface(&file, ids[0]);
    let kernel = quarter_cylinder_surface();
    let tolerance = bound(3, HEIGHT, FRAC_1_SQRT_2);
    for u in samples(kernel.u_domain()) {
        for v in samples(kernel.v_domain()) {
            let ours = eval_surface(&written, u, v);
            let theirs = kernel.point_at(u, v).unwrap();
            assert!(
                distance(ours, theirs) <= tolerance,
                "at ({u}, {v}): {ours:?} against {theirs:?}"
            );
            // And it is on the cylinder.
            let r = ours.x.hypot(ours.y);
            assert!((r - RADIUS).abs() <= tolerance, "radius {r} at ({u}, {v})");
        }
    }
}

#[test]
fn the_golden_surface_has_the_kernels_numbers() {
    let file = read(GOLDEN.as_bytes()).unwrap();
    let written = file_surface(&file, with_part(&file, "B_SPLINE_SURFACE_WITH_KNOTS")[0]);
    let kernel = quarter_cylinder_surface();
    assert_eq!(written.degrees, (2, 1));
    assert_eq!(
        written.knots,
        (
            kernel.u_knots().as_slice().to_vec(),
            kernel.v_knots().as_slice().to_vec()
        )
    );
    // Three rows along u, two points each along v: v runs fastest in the
    // kernel, and the inner lists of the file.
    let rows: Vec<Vec<Point3>> = kernel
        .control_points()
        .chunks(2)
        .map(<[_]>::to_vec)
        .collect();
    let weights: Vec<Vec<f64>> = kernel.weights().chunks(2).map(<[_]>::to_vec).collect();
    assert_eq!(written.points, rows);
    assert_eq!(written.weights, weights);
    assert_eq!(written.closed, ("F".to_string(), "F".to_string()));
}

#[test]
fn the_golden_edges_evaluate_to_the_kernels_points() {
    let file = read(GOLDEN.as_bytes()).unwrap();
    let body = quarter_cylinder();
    let curves: HashMap<StableId, &(dyn Curve + Send + Sync)> = body
        .edges()
        .iter()
        .map(|(h, e)| (body.edges().id(h).unwrap(), e.curve()))
        .collect();
    let edges = with_part(&file, "EDGE_CURVE");
    assert_eq!(edges.len(), 4);
    let mut rational = 0;
    for id in edges {
        let edge = &file.instance(id).unwrap().parts[0];
        let Value::String(name) = &edge.params[0] else {
            panic!("edge #{id} has no name");
        };
        let stable: u64 = name.strip_prefix("rcad:").unwrap().parse().unwrap();
        let kernel = curves
            .iter()
            .find(|(k, _)| k.get() == stable)
            .map(|(_, c)| *c)
            .unwrap();
        let Value::Reference(curve) = edge.params[3] else {
            panic!("edge #{id} has no curve");
        };
        let written = file_curve(&file, curve.get());
        if file.instance(curve.get()).unwrap().complex {
            rational += 1;
        }
        let tolerance = bound(written.degree, HEIGHT, FRAC_1_SQRT_2);
        for t in samples(kernel.domain()) {
            let ours = eval_curve(&written, t);
            let theirs = kernel.evaluate(t).unwrap();
            assert!(
                distance(ours, theirs) <= tolerance,
                "edge {stable} at {t}: {ours:?} against {theirs:?}"
            );
        }
    }
    assert_eq!(rational, 2, "the two arcs are rational, the sides are not");
}

// Exact text of single splines.

/// A plane through the origin facing `+z`, with `(u, v)` as `(x, y)`.
fn plane() -> Arc<dyn Surface + Send + Sync> {
    let t = Tolerance::default();
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    let range = ParameterRange::new(-10.0, 10.0).unwrap();
    Arc::new(Plane::new(frame, range, range, t).unwrap())
}

/// The same spline flattened onto the plane `z = 0`, as a p-curve.
fn flat(curve: &NurbsCurve) -> Arc<dyn Curve2 + Send + Sync> {
    let points = curve
        .control_points()
        .iter()
        .map(|p| Point2::new(p.x, p.y))
        .collect();
    Arc::new(NurbsCurve2::new(curve.knots().clone(), points, curve.weights().to_vec()).unwrap())
}

/// A sheet of one edge, the curve, from its start, on the plane `z = 0`. A
/// closed curve closes a face of its own.
fn sheet_with_edge(curve: NurbsCurve) -> Body {
    let start = curve.control_points()[0];
    let end = *curve.control_points().last().unwrap();
    let mut body = Body::new(IdSource::new());
    let lone = body.make_vertex_face_shell(start, plane()).unwrap();
    let side = flat(&curve);
    let geometry = EdgeGeometry {
        curve: Arc::new(curve),
        along: side.clone(),
        against: side,
    };
    let lone = Corner::LoneVertex(lone);
    if start == end {
        body.make_edge_face(lone, lone, geometry, None).unwrap();
    } else {
        body.make_edge_vertex(lone, end, geometry).unwrap();
    }
    body.set_kind(BodyKind::Sheet);
    body
}

/// A sheet of one lone vertex on the surface.
fn sheet_on(surface: NurbsSurface) -> Body {
    let mut body = Body::new(IdSource::new());
    let at = surface.control_points()[0];
    body.make_vertex_face_shell(at, Arc::new(surface)).unwrap();
    body.set_kind(BodyKind::Sheet);
    body
}

/// The line of the file that defines the only instance with a part named
/// `keyword`, and its number.
fn line_of(text: &str, keyword: &str) -> (u32, String) {
    let file = read(text.as_bytes()).unwrap();
    let ids = with_part(&file, keyword);
    assert_eq!(ids.len(), 1, "{keyword} is not written once");
    let prefix = format!("#{}=", ids[0]);
    let line = text.lines().find(|l| l.starts_with(&prefix)).unwrap();
    (ids[0], line.to_string())
}

/// The references to the `count` instances just before `id`, in order, as
/// the file writes them.
fn refs_before(id: u32, count: u32) -> Vec<String> {
    (id - count..id).map(|n| format!("#{n}")).collect()
}

fn next_up(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1)
}

fn curve_of(weights: [f64; 3]) -> NurbsCurve {
    NurbsCurve::new(
        knots(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
        vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
            Point3::new(2.0, 0.0, 0.0),
        ],
        weights.to_vec(),
    )
    .unwrap()
}

#[test]
fn a_spline_curve_with_unit_weights_is_one_entity() {
    let text = export(&sheet_with_edge(curve_of([1.0; 3])), "t");
    let (id, line) = line_of(&text, "B_SPLINE_CURVE_WITH_KNOTS");
    let p = refs_before(id, 3).join(",");
    assert_eq!(
        line,
        format!(
            "#{id}=B_SPLINE_CURVE_WITH_KNOTS('',2,({p}),.UNSPECIFIED.,.F.,.U.,(3,3),(0.0,1.0),.UNSPECIFIED.);"
        )
    );
    assert!(!text.contains("RATIONAL"));
}

#[test]
fn a_spline_curve_with_equal_weights_other_than_one_is_not_rational() {
    let text = export(&sheet_with_edge(curve_of([2.0; 3])), "t");
    let (_, line) = line_of(&text, "B_SPLINE_CURVE_WITH_KNOTS");
    assert!(line.contains("=B_SPLINE_CURVE_WITH_KNOTS('',2,"), "{line}");
    assert!(!text.contains("RATIONAL"));
}

#[test]
fn a_spline_curve_with_one_weight_an_ulp_off_is_rational() {
    let w = next_up(1.0);
    let text = export(&sheet_with_edge(curve_of([1.0, w, 1.0])), "t");
    let (id, line) = line_of(&text, "RATIONAL_B_SPLINE_CURVE");
    let p = refs_before(id, 3).join(",");
    assert_eq!(
        line,
        format!(
            "#{id}=(BOUNDED_CURVE() B_SPLINE_CURVE(2,({p}),.UNSPECIFIED.,.F.,.U.) \
             B_SPLINE_CURVE_WITH_KNOTS((3,3),(0.0,1.0),.UNSPECIFIED.) CURVE() \
             GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_CURVE((1.0,{w:?},1.0)) \
             REPRESENTATION_ITEM(''));"
        )
    );
    let file = read(text.as_bytes()).unwrap();
    assert_eq!(file_curve(&file, id).weights, vec![1.0, w, 1.0]);
}

#[test]
fn knots_are_written_distinct_with_multiplicities() {
    let half = 0.5;
    let curve = |values: &[f64], count: usize| {
        let points = (0..count)
            .map(|i| Point3::new(i as f64, (i % 2) as f64, 0.0))
            .collect();
        NurbsCurve::new(knots(2, values), points, vec![1.0; count]).unwrap()
    };
    // Two knots one ulp apart stay two knots.
    let apart = curve(&[0.0, 0.0, 0.0, half, next_up(half), 1.0, 1.0, 1.0], 5);
    let text = export(&sheet_with_edge(apart), "t");
    let (_, line) = line_of(&text, "B_SPLINE_CURVE_WITH_KNOTS");
    let expected = format!("(3,1,1,3),(0.0,0.5,{:?},1.0)", next_up(half));
    assert!(line.contains(&expected), "{line}");
    // An interior knot repeated exactly `degree` times.
    let twice = curve(&[0.0, 0.0, 0.0, half, half, 1.0, 1.0, 1.0], 5);
    let text = export(&sheet_with_edge(twice), "t");
    let (_, line) = line_of(&text, "B_SPLINE_CURVE_WITH_KNOTS");
    assert!(line.contains("(3,2,3),(0.0,0.5,1.0)"), "{line}");
}

#[test]
fn a_closed_spline_curve_says_so() {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let triangle = NurbsCurve::new(
        knots(1, &[0.0, 0.0, 1.0, 2.0, 3.0, 3.0]),
        vec![p(0.0, 0.0), p(2.0, 0.0), p(0.0, 2.0), p(0.0, 0.0)],
        vec![1.0; 4],
    )
    .unwrap();
    let text = export(&sheet_with_edge(triangle), "t");
    let (id, line) = line_of(&text, "B_SPLINE_CURVE_WITH_KNOTS");
    let p = refs_before(id, 4).join(",");
    assert_eq!(
        line,
        format!(
            "#{id}=B_SPLINE_CURVE_WITH_KNOTS('',1,({p}),.UNSPECIFIED.,.T.,.U.,(2,1,1,2),(0.0,1.0,2.0,3.0),.UNSPECIFIED.);"
        )
    );
}

/// A degree (1, 2) surface of three rows along `u` and three points along
/// `v`, none of them repeated, with the given weights.
fn surface_of(weights: Vec<f64>, closed_in_u: bool) -> NurbsSurface {
    let mut points: Vec<Point3> = (0..9)
        .map(|i| Point3::new(f64::from(i / 3), f64::from(i % 3), f64::from(i)))
        .collect();
    if closed_in_u {
        let first: Vec<Point3> = points[..3].to_vec();
        points[6..].copy_from_slice(&first);
    }
    NurbsSurface::new(
        knots(1, &[0.0, 0.0, 1.0, 2.0, 2.0]),
        knots(2, &[0.0, 0.0, 0.0, 4.0, 4.0, 4.0]),
        points,
        weights,
    )
    .unwrap()
}

/// The rows of the references to the nine control points written just
/// before `id`, three rows of three.
fn rows_before(id: u32) -> String {
    let refs = refs_before(id, 9);
    let rows: Vec<String> = refs
        .chunks(3)
        .map(|r| format!("({})", r.join(",")))
        .collect();
    format!("({})", rows.join(","))
}

#[test]
fn a_spline_surface_with_unit_weights_is_one_entity() {
    let text = export(&sheet_on(surface_of(vec![1.0; 9], false)), "t");
    let (id, line) = line_of(&text, "B_SPLINE_SURFACE_WITH_KNOTS");
    assert_eq!(
        line,
        format!(
            "#{id}=B_SPLINE_SURFACE_WITH_KNOTS('',1,2,{},.UNSPECIFIED.,.F.,.F.,.U.,\
             (2,1,2),(3,3),(0.0,1.0,2.0),(0.0,4.0),.UNSPECIFIED.);",
            rows_before(id)
        )
    );
    assert!(!text.contains("RATIONAL"));
}

#[test]
fn the_rows_of_a_surface_run_along_u() {
    let surface = surface_of(vec![1.0; 9], false);
    let text = export(&sheet_on(surface.clone()), "t");
    let file = read(text.as_bytes()).unwrap();
    let written = file_surface(&file, with_part(&file, "B_SPLINE_SURFACE_WITH_KNOTS")[0]);
    // Row i holds the points with u index i: x = i.
    for (i, row) in written.points.iter().enumerate() {
        for (j, p) in row.iter().enumerate() {
            assert_eq!((p.x, p.y), (i as f64, j as f64));
        }
    }
    for (u, v) in [(0.0, 0.0), (0.5, 1.0), (1.5, 3.0), (2.0, 4.0)] {
        let ours = eval_surface(&written, u, v);
        let theirs = surface.point_at(u, v).unwrap();
        assert!(
            distance(ours, theirs) <= bound(3, 8.0, 1.0),
            "at ({u}, {v})"
        );
    }
}

#[test]
fn a_spline_surface_with_equal_weights_other_than_one_is_not_rational() {
    let text = export(&sheet_on(surface_of(vec![2.0; 9], false)), "t");
    let (_, line) = line_of(&text, "B_SPLINE_SURFACE_WITH_KNOTS");
    assert!(
        line.contains("=B_SPLINE_SURFACE_WITH_KNOTS('',1,2,"),
        "{line}"
    );
    assert!(!text.contains("RATIONAL"));
}

#[test]
fn a_spline_surface_with_one_weight_an_ulp_off_is_rational() {
    let w = next_up(1.0);
    let mut weights = vec![1.0; 9];
    weights[5] = w;
    let text = export(&sheet_on(surface_of(weights, false)), "t");
    let (id, line) = line_of(&text, "RATIONAL_B_SPLINE_SURFACE");
    assert_eq!(
        line,
        format!(
            "#{id}=(BOUNDED_SURFACE() B_SPLINE_SURFACE(1,2,{},.UNSPECIFIED.,.F.,.F.,.U.) \
             B_SPLINE_SURFACE_WITH_KNOTS((2,1,2),(3,3),(0.0,1.0,2.0),(0.0,4.0),.UNSPECIFIED.) \
             GEOMETRIC_REPRESENTATION_ITEM() \
             RATIONAL_B_SPLINE_SURFACE(((1.0,1.0,1.0),(1.0,1.0,{w:?}),(1.0,1.0,1.0))) \
             REPRESENTATION_ITEM('') SURFACE());",
            rows_before(id)
        )
    );
}

#[test]
fn a_surface_closed_in_u_says_so() {
    let text = export(&sheet_on(surface_of(vec![1.0; 9], true)), "t");
    let file = read(text.as_bytes()).unwrap();
    let written = file_surface(&file, with_part(&file, "B_SPLINE_SURFACE_WITH_KNOTS")[0]);
    assert_eq!(written.closed, ("T".to_string(), "F".to_string()));
}

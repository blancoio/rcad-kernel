//! Task S5: reading spline curves as edges.
//!
//! The entities are those of S4: `B_SPLINE_CURVE_WITH_KNOTS`, and with weights
//! the combined instance that adds `RATIONAL_B_SPLINE_CURVE`. Every fixture is
//! the golden unit square sheet with its bottom edge's `LINE` replaced by a
//! spline, so each expected number is typed here from the file's own numbers,
//! and the curve is evaluated by a small Cox-de Boor recursion in this file,
//! not by the crate under test.
//!
//! On a plane the p-curve is exact: the plane's map applied to the control
//! points, knots and weights kept. The p-curve shares its edge's parameter and
//! runs the way the edge's curve does.

use geometry::{Point2, Point3};
use records::{Curve2Record, CurveRecord, KnotVectorRecord};
use step::{IMPORT_LINEAR_TOLERANCE_MM, ImportError, ImportOptions, ImportedBody, import_body};
use topology::{BodyRecord, EdgeRecord, IdSource};

const SHEET: &str = include_str!("golden/square_sheet.stp");

/// The bottom edge of the sheet, its curve, its two vertices and its face.
const CURVE: u32 = 22;
const EDGE: u32 = 23;
const START_VERTEX: u32 = 16;
const END_VERTEX: u32 = 18;
const FACE: u32 = 54;

const T: f64 = IMPORT_LINEAR_TOLERANCE_MM;

fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn list(xs: &[f64]) -> String {
    xs.iter().map(|&x| real(x)).collect::<Vec<_>>().join(",")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), IdSource::new())
}

fn imported(text: &str) -> ImportedBody {
    match import(text) {
        Ok(import) => {
            assert_eq!(import.body.validate(import.tolerance), Ok(()));
            import
        }
        Err(e) => panic!("import failed: {e}"),
    }
}

fn refused(text: &str) -> ImportError {
    match import(text) {
        Ok(_) => panic!("accepted"),
        Err(e) => e,
    }
}

/// A spline as the file lists it: its knots distinct, with multiplicities.
struct Spline {
    degree: usize,
    points: Vec<[f64; 3]>,
    multiplicities: Vec<usize>,
    knots: Vec<f64>,
    weights: Option<Vec<f64>>,
    spec: &'static str,
    closed: bool,
}

impl Spline {
    fn clamped(degree: usize, points: &[[f64; 3]], weights: Option<&[f64]>) -> Self {
        Self {
            degree,
            points: points.to_vec(),
            multiplicities: vec![degree + 1, degree + 1],
            knots: vec![0.0, 1.0],
            weights: weights.map(<[f64]>::to_vec),
            spec: ".UNSPECIFIED.",
            closed: false,
        }
    }

    /// The flat knot list.
    fn flat(&self) -> Vec<f64> {
        let mut flat = Vec::new();
        for (&m, &k) in self.multiplicities.iter().zip(&self.knots) {
            flat.extend(std::iter::repeat_n(k, m));
        }
        flat
    }

    fn weight_list(&self) -> Vec<f64> {
        self.weights
            .clone()
            .unwrap_or_else(|| vec![1.0; self.points.len()])
    }

    fn at(&self, t: f64) -> [f64; 3] {
        eval(
            self.degree,
            &self.flat(),
            &self.points,
            &self.weight_list(),
            t,
        )
    }

    /// The entity `#id`, its control points being `#first`, `#first + 1`, ...
    fn entity(&self, id: u32, first: u32) -> String {
        let refs: Vec<String> = (0..self.points.len())
            .map(|i| format!("#{}", first + i as u32))
            .collect();
        let refs = refs.join(",");
        let mults: Vec<String> = self.multiplicities.iter().map(|m| m.to_string()).collect();
        let mults = mults.join(",");
        let closed = if self.closed { ".T." } else { ".F." };
        let knots = list(&self.knots);
        let degree = self.degree;
        let spec = self.spec;
        match &self.weights {
            None => format!(
                "#{id}=B_SPLINE_CURVE_WITH_KNOTS('',{degree},({refs}),.UNSPECIFIED.,{closed},.U.,({mults}),({knots}),{spec});"
            ),
            Some(w) => format!(
                "#{id}=(BOUNDED_CURVE() B_SPLINE_CURVE({degree},({refs}),.UNSPECIFIED.,{closed},.U.) B_SPLINE_CURVE_WITH_KNOTS(({mults}),({knots}),{spec}) CURVE() GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_CURVE(({})) REPRESENTATION_ITEM(''));",
                list(w)
            ),
        }
    }

    fn point_entities(&self, first: u32) -> String {
        self.points
            .iter()
            .enumerate()
            .map(|(i, p)| format!("#{}=CARTESIAN_POINT('',({}));\n", first + i as u32, list(p)))
            .collect()
    }
}

/// `curve` evaluated by the Cox-de Boor recursion, over a flat knot list. The
/// parameter at the end of the domain takes the last span.
fn eval(degree: usize, knots: &[f64], points: &[[f64; 3]], weights: &[f64], t: f64) -> [f64; 3] {
    fn basis(i: usize, p: usize, knots: &[f64], t: f64, last: usize) -> f64 {
        if p == 0 {
            let inside = knots[i] <= t && t < knots[i + 1];
            let at_end = i == last && t == knots[i + 1];
            return f64::from(u8::from(inside || at_end));
        }
        let mut sum = 0.0;
        let left = knots[i + p] - knots[i];
        if left > 0.0 {
            sum += (t - knots[i]) / left * basis(i, p - 1, knots, t, last);
        }
        let right = knots[i + p + 1] - knots[i + 1];
        if right > 0.0 {
            sum += (knots[i + p + 1] - t) / right * basis(i + 1, p - 1, knots, t, last);
        }
        sum
    }
    // The last span of positive length inside the domain.
    let n = points.len();
    let last = (degree..n)
        .rev()
        .find(|&i| knots[i] < knots[i + 1])
        .unwrap();
    let mut total = [0.0; 3];
    let mut norm = 0.0;
    for i in 0..n {
        let w = weights[i] * basis(i, degree, knots, t, last);
        norm += w;
        for (k, c) in total.iter_mut().enumerate() {
            *c += w * points[i][k];
        }
    }
    total.map(|c| c / norm)
}

/// The sheet with its bottom edge on `spline`, whose points are `#70` on.
fn sheet_with(spline: &Spline) -> String {
    let text = edit(SHEET, "#22=LINE('',#19,#21);", &spline.entity(CURVE, 70));
    edit(
        &text,
        "#62=SHAPE_DEFINITION_REPRESENTATION(#9,#61);",
        &format!(
            "#62=SHAPE_DEFINITION_REPRESENTATION(#9,#61);\n{}",
            spline.point_entities(70)
        ),
    )
}

/// The sheet's plane placed at `origin` with its x axis along `x`.
fn on_plane(text: &str, origin: [f64; 3], x: [f64; 3]) -> String {
    let text = edit(
        text,
        "#49=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        &format!("#49=CARTESIAN_POINT('',({}));", list(&origin)),
    );
    edit(
        &text,
        "#51=DIRECTION('',(1.0,0.0,0.0));",
        &format!("#51=DIRECTION('',({}));", list(&x)),
    )
}

fn spline_edge(record: &BodyRecord) -> &EdgeRecord {
    let splines: Vec<_> = record
        .edges
        .iter()
        .filter(|e| matches!(e.curve, CurveRecord::NurbsCurve { .. }))
        .collect();
    assert_eq!(splines.len(), 1, "one spline edge");
    splines[0]
}

fn curve_numbers(edge: &EdgeRecord) -> (&KnotVectorRecord, &[Point3], &[f64]) {
    match &edge.curve {
        CurveRecord::NurbsCurve {
            knots,
            control_points,
            weights,
        } => (knots, control_points, weights),
        other => panic!("not a spline: {other:?}"),
    }
}

/// The p-curve of the halfedge of the spline edge that is in the face's loop.
fn pcurve_numbers(record: &BodyRecord) -> (&KnotVectorRecord, &[Point2], &[f64]) {
    let edge = spline_edge(record);
    let inside: Vec<_> = record
        .halfedges
        .iter()
        .filter(|h| h.edge == edge.id && h.pcurve.is_some())
        .collect();
    assert_eq!(inside.len(), 1, "one halfedge of the edge is in the loop");
    match inside[0].pcurve.as_ref().unwrap() {
        Curve2Record::NurbsCurve2 {
            knots,
            control_points,
            weights,
        } => (knots, control_points, weights),
        other => panic!("not a spline p-curve: {other:?}"),
    }
}

fn close(a: [f64; 3], b: Point3, eps: f64, what: &str) {
    let d = ((a[0] - b.x).powi(2) + (a[1] - b.y).powi(2) + (a[2] - b.z).powi(2)).sqrt();
    assert!(d <= eps, "{what}: {a:?} against {b:?}");
}

/// The live edge curve at each parameter agrees with the file's numbers, and
/// the face's surface at the p-curve's point agrees with the edge curve:
/// design.md, the p-curve follows its edge's curve at the same parameter.
fn assert_agrees(import: &ImportedBody, spline: &Spline, params: &[f64], eps: f64) {
    let body = &import.body;
    let id = spline_edge(&body.record().unwrap()).id;
    let (edge_handle, edge) = body
        .edges()
        .iter()
        .find(|(h, _)| body.edges().id(*h).unwrap() == id)
        .unwrap();
    let (_, halfedge) = body
        .halfedges()
        .iter()
        .find(|(_, h)| h.edge() == edge_handle && h.pcurve().is_some())
        .unwrap();
    let bound = body.loops().get(halfedge.parent_loop().unwrap()).unwrap();
    let face = body.faces().get(bound.face()).unwrap();
    for &t in params {
        let expected = spline.at(t);
        let on_curve = edge.curve().evaluate(t).unwrap();
        close(expected, on_curve, eps, &format!("curve at {t}"));
        let uv = halfedge.pcurve().unwrap().evaluate(t).unwrap();
        let on_surface = face.surface().evaluate(uv.u, uv.v).unwrap();
        close(expected, on_surface, eps, &format!("p-curve at {t}"));
    }
}

fn p(x: f64, y: f64) -> [f64; 3] {
    [x, y, 0.0]
}

fn cubic() -> Spline {
    Spline::clamped(
        3,
        &[p(0.0, 0.0), p(0.25, 0.5), p(0.75, 0.5), p(1.0, 0.0)],
        None,
    )
}

fn samples() -> Vec<f64> {
    (0..=16).map(|i| f64::from(i) / 16.0).collect()
}

// A polynomial cubic from vertex to vertex. At 1/2 the point is
// (P0 + 3 P1 + 3 P2 + P3) / 8 = (0.5, 0.375), and at 1/4 the weights
// 27/64, 27/64, 9/64, 1/64 give (0.2265625, 0.28125).
#[test]
fn a_polynomial_cubic_edge_keeps_its_knots_points_and_weights() {
    let import = imported(&sheet_with(&cubic()));
    let record = import.body.record().unwrap();
    let (knots, points, weights) = curve_numbers(spline_edge(&record));
    assert_eq!(knots.degree, 3);
    assert_eq!(knots.values, [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(
        points,
        [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(0.25, 0.5, 0.0),
            Point3::new(0.75, 0.5, 0.0),
            Point3::new(1.0, 0.0, 0.0)
        ]
    );
    assert_eq!(weights, [1.0; 4]);
}

#[test]
fn the_cubic_edge_evaluates_to_the_closed_forms() {
    let spline = cubic();
    for (t, x, y) in [(0.5, 0.5, 0.375), (0.25, 0.2265625, 0.28125)] {
        let q = spline.at(t);
        assert!(
            (q[0] - x).abs() < 1e-15 && (q[1] - y).abs() < 1e-15,
            "{q:?}"
        );
    }
    let import = imported(&sheet_with(&spline));
    assert_agrees(&import, &spline, &[0.25, 0.5], 1e-15);
}

#[test]
fn the_p_curve_on_the_xy_plane_is_the_control_points_x_and_y() {
    let import = imported(&sheet_with(&cubic()));
    let record = import.body.record().unwrap();
    let (knots, points, weights) = pcurve_numbers(&record);
    assert_eq!(knots.degree, 3);
    assert_eq!(knots.values, [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(
        points,
        [
            Point2::new(0.0, 0.0),
            Point2::new(0.25, 0.5),
            Point2::new(0.75, 0.5),
            Point2::new(1.0, 0.0)
        ]
    );
    assert_eq!(weights, [1.0; 4]);
}

// The plane at (0.5, 0.25, 0) with x along +y has y along -x, so a point
// (a, b, 0) has u = b - 0.25 and v = -(a - 0.5).
#[test]
fn the_p_curve_on_a_shifted_and_turned_plane_is_the_planes_map_of_the_points() {
    let text = on_plane(&sheet_with(&cubic()), [0.5, 0.25, 0.0], [0.0, 1.0, 0.0]);
    let import = imported(&text);
    let record = import.body.record().unwrap();
    let (knots, points, weights) = pcurve_numbers(&record);
    assert_eq!(knots.values, [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(
        points,
        [
            Point2::new(-0.25, 0.5),
            Point2::new(0.25, 0.25),
            Point2::new(0.25, -0.25),
            Point2::new(-0.25, -0.5)
        ]
    );
    assert_eq!(weights, [1.0; 4]);
    assert_agrees(&import, &cubic(), &samples(), 1e-14);
}

#[test]
fn the_curve_and_its_p_curve_follow_the_files_numbers_at_every_parameter() {
    let import = imported(&sheet_with(&cubic()));
    assert_agrees(&import, &cubic(), &samples(), 1e-14);
}

// Weights (1, 1/2, 1) on (0,0), (0.5, 0.5), (1,0): the point at 1/2 is
// (P0 + 2 w P1 + P2) / (2 + 2 w) = (0.5, 1/6). The weights come back bit for
// bit.
#[test]
fn a_rational_edge_is_read_from_the_combined_instance_with_its_weights() {
    let spline = Spline::clamped(
        2,
        &[p(0.0, 0.0), p(0.5, 0.5), p(1.0, 0.0)],
        Some(&[1.0, 0.5, 1.0]),
    );
    let import = imported(&sheet_with(&spline));
    let record = import.body.record().unwrap();
    let (knots, points, weights) = curve_numbers(spline_edge(&record));
    assert_eq!(knots.degree, 2);
    assert_eq!(knots.values, [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
    assert_eq!(points.len(), 3);
    assert_eq!(weights, [1.0, 0.5, 1.0]);
    let (_, pcurve_points, pcurve_weights) = pcurve_numbers(&record);
    assert_eq!(pcurve_weights, [1.0, 0.5, 1.0]);
    assert_eq!(pcurve_points[1], Point2::new(0.5, 0.5));
    let mid = spline.at(0.5);
    assert!((mid[0] - 0.5).abs() < 1e-15 && (mid[1] - 1.0 / 6.0).abs() < 1e-15);
    assert_agrees(&import, &spline, &samples(), 1e-14);
}

// The 90 degree arc through (0,0) and (1,0), centre (0.5, 0.5): corner
// (0.5, -0.5) and weight cos 45 degrees. Every point of it is sqrt(2)/2 from
// the centre.
#[test]
fn a_rational_quarter_circle_edge_stays_on_its_circle() {
    let w = std::f64::consts::FRAC_1_SQRT_2;
    let spline = Spline::clamped(
        2,
        &[p(0.0, 0.0), p(0.5, -0.5), p(1.0, 0.0)],
        Some(&[1.0, w, 1.0]),
    );
    let import = imported(&sheet_with(&spline));
    let record = import.body.record().unwrap();
    let (_, _, weights) = curve_numbers(spline_edge(&record));
    assert_eq!(weights, [1.0, w, 1.0]);
    assert_agrees(&import, &spline, &samples(), 1e-14);
    for t in samples() {
        let q = spline.at(t);
        let r = ((q[0] - 0.5).powi(2) + (q[1] - 0.5).powi(2)).sqrt();
        assert!((r - w).abs() < 1e-15, "t = {t}: radius {r}");
    }
}

// Reversed, so the curve runs from (1,0,0) to (0,0,0): the edge keeps the
// curve's direction, with `same_sense` false and the oriented edge reversed.
fn reversed_cubic() -> Spline {
    Spline::clamped(
        3,
        &[p(1.0, 0.0), p(0.75, 0.5), p(0.25, 0.5), p(0.0, 0.0)],
        None,
    )
}

#[test]
fn an_edge_against_its_curve_keeps_the_curves_direction_in_the_curve_and_p_curve() {
    let text = sheet_with(&reversed_cubic());
    let text = edit(
        &text,
        "#23=EDGE_CURVE('rcad:8',#16,#18,#22,.T.);",
        "#23=EDGE_CURVE('rcad:8',#16,#18,#22,.F.);",
    );
    let import = imported(&text);
    let record = import.body.record().unwrap();
    let (_, points, _) = curve_numbers(spline_edge(&record));
    assert_eq!(points[0], Point3::new(1.0, 0.0, 0.0));
    assert_eq!(points[3], Point3::new(0.0, 0.0, 0.0));
    let (_, pcurve_points, _) = pcurve_numbers(&record);
    assert_eq!(pcurve_points[0], Point2::new(1.0, 0.0));
    assert_eq!(pcurve_points[3], Point2::new(0.0, 0.0));
    assert_agrees(&import, &reversed_cubic(), &samples(), 1e-14);
}

#[test]
fn an_oriented_edge_against_its_edge_keeps_the_curves_direction_in_the_p_curve() {
    let text = sheet_with(&reversed_cubic());
    let text = edit(
        &text,
        "#23=EDGE_CURVE('rcad:8',#16,#18,#22,.T.);",
        "#23=EDGE_CURVE('rcad:8',#18,#16,#22,.T.);",
    );
    let text = edit(
        &text,
        "#24=ORIENTED_EDGE('rcad:6',*,*,#23,.T.);",
        "#24=ORIENTED_EDGE('rcad:6',*,*,#23,.F.);",
    );
    let import = imported(&text);
    let record = import.body.record().unwrap();
    let (_, pcurve_points, _) = pcurve_numbers(&record);
    assert_eq!(pcurve_points[0], Point2::new(1.0, 0.0));
    assert_eq!(pcurve_points[3], Point2::new(0.0, 0.0));
}

// The curve is longer than the edge: x = 2t - 1/2 and y = -4 (t - 1/4)(t - 3/4)
// make the vertices (0,0,0) and (1,0,0) the points at t = 1/4 and t = 3/4,
// and (0.5, 0.25, 0) the point at 1/2. The edge takes that part, with the
// curve's own parameters.
fn long_conic() -> Spline {
    let mut spline = Spline::clamped(2, &[p(-0.5, -0.75), p(0.5, 1.25), p(1.5, -0.75)], None);
    spline.multiplicities = vec![3, 3];
    spline
}

#[test]
fn a_curve_longer_than_its_edge_is_restricted_to_the_vertices_at_the_same_parameters() {
    let import = imported(&sheet_with(&long_conic()));
    let record = import.body.record().unwrap();
    let (knots, _, weights) = curve_numbers(spline_edge(&record));
    assert_eq!(knots.degree, 2);
    let [a, b, c, d, e, f] = knots.values[..] else {
        panic!("{:?}", knots.values)
    };
    for (got, want) in [
        (a, 0.25),
        (b, 0.25),
        (c, 0.25),
        (d, 0.75),
        (e, 0.75),
        (f, 0.75),
    ] {
        assert!((got - want).abs() < 1e-12, "{:?}", knots.values);
    }
    assert!(weights.iter().all(|&w| w == 1.0));
    let (pcurve_knots, _, _) = pcurve_numbers(&record);
    assert_eq!(pcurve_knots, knots);
    assert_agrees(&import, &long_conic(), &[0.25, 0.3, 0.5, 0.6, 0.75], 1e-12);
    let mid = long_conic().at(0.5);
    assert!((mid[0] - 0.5).abs() < 1e-15 && (mid[1] - 0.25).abs() < 1e-15);
}

// Uniform knots 0..6, degree 2, four points: not clamped, domain [2, 4], and
// a uniform quadratic passes through the midpoints of consecutive points: at
// 2 it is (P0 + P1) / 2 = (0,0), at 3 (P1 + P2) / 2 = (0.5, 0.5), at 4
// (P2 + P3) / 2 = (1,0). At 2.5 the weights 1/8, 3/4, 1/8 give (0.625, 0.375).
// The knots become clamped, with the parameter kept.
fn uniform() -> Spline {
    Spline {
        degree: 2,
        points: vec![p(-1.0, -0.5), p(1.0, 0.5), p(0.0, 0.5), p(2.0, -0.5)],
        multiplicities: vec![1; 7],
        knots: vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
        weights: None,
        spec: ".UNIFORM_KNOTS.",
        closed: false,
    }
}

#[test]
fn an_unclamped_curve_is_clamped_over_its_domain_with_the_same_shape() {
    let import = imported(&sheet_with(&uniform()));
    let record = import.body.record().unwrap();
    let (knots, _, _) = curve_numbers(spline_edge(&record));
    assert_eq!(knots.degree, 2);
    assert_eq!(knots.values[..3], [2.0, 2.0, 2.0]);
    assert_eq!(knots.values[knots.values.len() - 3..], [4.0, 4.0, 4.0]);
    assert_agrees(&import, &uniform(), &[2.0, 2.25, 2.5, 3.0, 3.5, 4.0], 1e-14);
    let at = uniform().at(2.5);
    assert!((at[0] - 0.625).abs() < 1e-15 && (at[1] - 0.375).abs() < 1e-15);
}

// A closed curve whose only vertex is the seam: a disc with one edge from
// the vertex round to itself.
fn disc(curve: &Spline, vertex: [f64; 3]) -> String {
    let head: Vec<&str> = SHEET.lines().take(21).collect();
    assert!(head.last().unwrap().starts_with("#14="));
    let mut text = head.join("\n");
    text.push_str(&format!(
        "\n#15=CARTESIAN_POINT('',({}));\n#16=VERTEX_POINT('',#15);\n",
        list(&vertex)
    ));
    text.push_str(&curve.entity(17, 40));
    text.push_str(
        "\n#18=EDGE_CURVE('',#16,#16,#17,.T.);\n#19=ORIENTED_EDGE('',*,*,#18,.T.);\n\
         #20=EDGE_LOOP('',(#19));\n#21=FACE_OUTER_BOUND('',#20,.T.);\n\
         #22=CARTESIAN_POINT('',(0.0,0.0,0.0));\n#23=DIRECTION('',(0.0,0.0,1.0));\n\
         #24=DIRECTION('',(1.0,0.0,0.0));\n#25=AXIS2_PLACEMENT_3D('',#22,#23,#24);\n\
         #26=PLANE('',#25);\n#27=ADVANCED_FACE('',(#21),#26,.T.);\n\
         #28=OPEN_SHELL('',(#27));\n#29=SHELL_BASED_SURFACE_MODEL('disc',(#28));\n\
         #30=AXIS2_PLACEMENT_3D('',#22,#23,#24);\n\
         #31=MANIFOLD_SURFACE_SHAPE_REPRESENTATION('disc',(#29,#30),#14);\n\
         #32=SHAPE_DEFINITION_REPRESENTATION(#9,#31);\n",
    );
    text.push_str(&curve.point_entities(40));
    text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    text
}

/// The unit circle as nine points, degree 2, with the knots 0, 1/4, ... 1.
fn circle() -> Spline {
    let w = std::f64::consts::FRAC_1_SQRT_2;
    Spline {
        degree: 2,
        points: vec![
            p(1.0, 0.0),
            p(1.0, 1.0),
            p(0.0, 1.0),
            p(-1.0, 1.0),
            p(-1.0, 0.0),
            p(-1.0, -1.0),
            p(0.0, -1.0),
            p(1.0, -1.0),
            p(1.0, 0.0),
        ],
        multiplicities: vec![3, 2, 2, 2, 3],
        knots: vec![0.0, 0.25, 0.5, 0.75, 1.0],
        weights: Some(vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0]),
        spec: ".UNSPECIFIED.",
        closed: true,
    }
}

/// A closed uniform quadratic over the square (+-1, +-1): its points wrap
/// round, knots 0..8, domain [2, 6], and it passes through (1,0), (0,1),
/// (-1,0), (0,-1) and (1,0) again at 2, 3, 4, 5 and 6.
fn periodic() -> Spline {
    Spline {
        degree: 2,
        points: vec![
            p(1.0, -1.0),
            p(1.0, 1.0),
            p(-1.0, 1.0),
            p(-1.0, -1.0),
            p(1.0, -1.0),
            p(1.0, 1.0),
        ],
        multiplicities: vec![1; 9],
        knots: (0..9).map(f64::from).collect(),
        weights: None,
        spec: ".UNIFORM_KNOTS.",
        closed: true,
    }
}

#[test]
fn a_closed_rational_circle_is_one_closed_edge_on_its_one_vertex() {
    let import = imported(&disc(&circle(), p(1.0, 0.0)));
    let record = import.body.record().unwrap();
    assert_eq!((record.vertices.len(), record.edges.len()), (1, 1));
    let (knots, _, weights) = curve_numbers(spline_edge(&record));
    assert_eq!(knots.values.first(), Some(&0.0));
    assert_eq!(knots.values.last(), Some(&1.0));
    assert_eq!(weights, circle().weights.unwrap());
    let c = circle();
    let at = |t| c.at(t);
    for (t, expected) in [
        (0.0, [1.0, 0.0]),
        (0.25, [0.0, 1.0]),
        (0.5, [-1.0, 0.0]),
        (0.75, [0.0, -1.0]),
        (1.0, [1.0, 0.0]),
    ] {
        let q = at(t);
        assert!(
            (q[0] - expected[0]).abs() < 1e-15 && (q[1] - expected[1]).abs() < 1e-15,
            "t = {t}: {q:?}"
        );
    }
    let eighth = at(0.125);
    assert!((eighth[0].hypot(eighth[1]) - 1.0).abs() < 1e-15);
    assert_agrees(
        &import,
        &c,
        &[0.0, 0.125, 0.25, 0.5, 0.625, 0.75, 1.0],
        1e-14,
    );
}

#[test]
fn a_closed_periodic_curve_is_clamped_and_closed_at_its_seam_vertex() {
    let import = imported(&disc(&periodic(), p(1.0, 0.0)));
    let record = import.body.record().unwrap();
    assert_eq!((record.vertices.len(), record.edges.len()), (1, 1));
    let (knots, _, _) = curve_numbers(spline_edge(&record));
    assert_eq!(knots.values[..3], [2.0, 2.0, 2.0]);
    assert_eq!(knots.values[knots.values.len() - 3..], [6.0, 6.0, 6.0]);
    let c = periodic();
    for (t, expected) in [
        (2.0, [1.0, 0.0]),
        (3.0, [0.0, 1.0]),
        (4.0, [-1.0, 0.0]),
        (5.0, [0.0, -1.0]),
        (6.0, [1.0, 0.0]),
    ] {
        let q = c.at(t);
        assert!(
            (q[0] - expected[0]).abs() < 1e-15 && (q[1] - expected[1]).abs() < 1e-15,
            "t = {t}: {q:?}"
        );
    }
    assert_agrees(&import, &c, &[2.0, 2.5, 3.0, 4.5, 5.0, 6.0], 1e-14);
}

// Degree 25 is the most the spline type holds; 26 is a valid file beyond
// that limit, so it is unsupported by name, not malformed.
fn straight(degree: usize) -> Spline {
    let points: Vec<[f64; 3]> = (0..=degree)
        .map(|i| p(i as f64 / degree as f64, 0.0))
        .collect();
    Spline::clamped(degree, &points, None)
}

#[test]
fn degree_25_is_read() {
    let import = imported(&sheet_with(&straight(25)));
    let record = import.body.record().unwrap();
    let (knots, points, _) = curve_numbers(spline_edge(&record));
    assert_eq!((knots.degree, points.len()), (25, 26));
    let (pcurve_knots, pcurve_points, _) = pcurve_numbers(&record);
    assert_eq!((pcurve_knots.degree, pcurve_points.len()), (25, 26));
    assert_agrees(&import, &straight(25), &[0.0, 0.3, 0.5, 1.0], 1e-12);
}

#[test]
fn degree_26_is_refused_naming_the_curve() {
    match refused(&sheet_with(&straight(26))) {
        ImportError::Unsupported { keyword, instance } => {
            assert_eq!(instance, CURVE);
            assert!(keyword.contains("B_SPLINE_CURVE"), "{keyword}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

// A vertex moved along y off the curve's end by `gap`: on the line of the
// next edge, so only the spline's own end is off by exactly `gap`. A gap is
// accepted strictly under the tolerance (`<`).
fn gap_boundary() -> [(f64, bool); 6] {
    [
        (T.next_down(), true),
        (T, false),
        (T.next_up(), false),
        (-T.next_down(), true),
        (-T, false),
        (-T.next_up(), false),
    ]
}

fn collinear() -> Spline {
    Spline::clamped(2, &[p(0.0, 0.0), p(0.5, 0.0), p(1.0, 0.0)], None)
}

#[test]
fn an_end_vertex_off_the_curve_by_under_the_tolerance_is_accepted_and_at_it_refused() {
    for (gap, ok) in gap_boundary() {
        let text = edit(
            &sheet_with(&collinear()),
            "#17=CARTESIAN_POINT('',(1.0,0.0,0.0));",
            &format!("#17=CARTESIAN_POINT('',(1.0,{},0.0));", real(gap)),
        );
        if ok {
            imported(&text);
        } else {
            assert_eq!(
                refused(&text),
                ImportError::VertexOffCurve {
                    vertex: END_VERTEX,
                    edge: EDGE
                },
                "{gap}"
            );
        }
    }
}

#[test]
fn a_start_vertex_off_the_curve_by_under_the_tolerance_is_accepted_and_at_it_refused() {
    for (gap, ok) in gap_boundary() {
        let text = edit(
            &sheet_with(&collinear()),
            "#15=CARTESIAN_POINT('',(0.0,0.0,0.0));",
            &format!("#15=CARTESIAN_POINT('',(0.0,{},0.0));", real(gap)),
        );
        if ok {
            imported(&text);
        } else {
            assert_eq!(
                refused(&text),
                ImportError::VertexOffCurve {
                    vertex: START_VERTEX,
                    edge: EDGE
                },
                "{gap}"
            );
        }
    }
}

// The middle control point is 0.01 off the plane, so the curve is 0.005 off
// it, fifty times the tolerance.
#[test]
fn a_spline_off_its_plane_is_refused_at_its_edge_and_face() {
    let spline = Spline::clamped(
        2,
        &[[0.0, 0.0, 0.0], [0.5, 0.5, 0.01], [1.0, 0.0, 0.0]],
        None,
    );
    assert_eq!(
        refused(&sheet_with(&spline)),
        ImportError::CurveOffSurface {
            edge: EDGE,
            face: FACE
        }
    );
}

// Forms the importer does not read fail by keyword and instance.
fn simple_form(keyword: &str) -> String {
    edit(
        &sheet_with(&collinear()),
        "#22=B_SPLINE_CURVE_WITH_KNOTS('',2,(#70,#71,#72),.UNSPECIFIED.,.F.,.U.,(3,3),(0.0,1.0),.UNSPECIFIED.);",
        &format!("#22={keyword}('',2,(#70,#71,#72),.UNSPECIFIED.,.F.,.U.);"),
    )
}

#[test]
fn forms_without_their_own_knots_are_unsupported_by_name() {
    for keyword in ["BEZIER_CURVE", "QUASI_UNIFORM_CURVE", "UNIFORM_CURVE"] {
        assert_eq!(
            refused(&simple_form(keyword)),
            ImportError::Unsupported {
                keyword: keyword.to_string(),
                instance: CURVE
            },
            "{keyword}"
        );
    }
}

#[test]
fn a_combined_instance_of_another_form_is_unsupported_and_named() {
    let text = edit(
        &sheet_with(&collinear()),
        "#22=B_SPLINE_CURVE_WITH_KNOTS('',2,(#70,#71,#72),.UNSPECIFIED.,.F.,.U.,(3,3),(0.0,1.0),.UNSPECIFIED.);",
        "#22=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#70,#71,#72),.UNSPECIFIED.,.F.,.U.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() QUASI_UNIFORM_CURVE() RATIONAL_B_SPLINE_CURVE((1.0,2.0,1.0)) REPRESENTATION_ITEM(''));",
    );
    match refused(&text) {
        ImportError::Unsupported { keyword, instance } => {
            assert_eq!(instance, CURVE);
            assert!(keyword.contains("QUASI_UNIFORM_CURVE"), "{keyword}");
        }
        other => panic!("{other:?}"),
    }
}

// Entities that do not make a spline are refused, by name.
#[test]
fn a_spline_the_nurbs_type_would_refuse_is_refused_naming_its_curve() {
    let mut cases: Vec<(&str, Spline)> = Vec::new();

    let mut too_few = collinear();
    too_few.multiplicities = vec![3, 2];
    cases.push(("knot multiplicities that do not add up", too_few));

    let mut backwards = collinear();
    backwards.knots = vec![1.0, 0.0];
    cases.push(("knots decreasing", backwards));

    let mut too_many = collinear();
    too_many.multiplicities = vec![4, 4];
    cases.push(("multiplicity over the degree plus one", too_many));

    for weight in [0.0, -1.0] {
        let spline = Spline::clamped(
            2,
            &[p(0.0, 0.0), p(0.5, 0.0), p(1.0, 0.0)],
            Some(&[1.0, weight, 1.0]),
        );
        cases.push(("a weight that is not positive", spline));
    }

    let short = Spline::clamped(
        2,
        &[p(0.0, 0.0), p(0.5, 0.0), p(1.0, 0.0)],
        Some(&[1.0, 1.0]),
    );
    cases.push(("fewer weights than points", short));

    for (what, spline) in cases {
        assert_malformed(&sheet_with(&spline), what);
    }
}

/// The file is refused as `Malformed`, naming the spline's entity, with the
/// reason in its detail.
fn assert_malformed(text: &str, what: &str) {
    match refused(text) {
        ImportError::Malformed {
            keyword,
            instance,
            detail,
        } => {
            assert_eq!(instance, CURVE, "{what}");
            assert!(keyword.contains("B_SPLINE_CURVE"), "{what}: {keyword}");
            assert!(!detail.is_empty(), "{what}");
        }
        other => panic!("{what}: expected Malformed, got {other:?}"),
    }
}

// A periodic closed curve whose one vertex is at (0, 1, 0), the point at 3
// (not at the seam, 2): the curve is clamped over one period starting there,
// the domain [3, 7]. Its shape is the same, so it passes (0,1), (-1,0),
// (0,-1), (1,0) and (0,1) at 3, 4, 5, 6 and 7.
#[test]
fn a_closed_periodic_curve_with_its_vertex_inside_is_clamped_from_that_vertex() {
    let import = imported(&disc(&periodic(), p(0.0, 1.0)));
    let record = import.body.record().unwrap();
    assert_eq!((record.vertices.len(), record.edges.len()), (1, 1));
    let (knots, _, _) = curve_numbers(spline_edge(&record));
    assert_eq!(knots.values[..3], [3.0, 3.0, 3.0]);
    assert_eq!(knots.values[knots.values.len() - 3..], [7.0, 7.0, 7.0]);
    let id = spline_edge(&record).id;
    let body = &import.body;
    let (_, edge) = body
        .edges()
        .iter()
        .find(|(h, _)| body.edges().id(*h).unwrap() == id)
        .unwrap();
    for (t, expected) in [
        (3.0, [0.0, 1.0]),
        (4.0, [-1.0, 0.0]),
        (5.0, [0.0, -1.0]),
        (6.0, [1.0, 0.0]),
        (7.0, [0.0, 1.0]),
    ] {
        let q = edge.curve().evaluate(t).unwrap();
        assert!(
            (q.x - expected[0]).abs() < 1e-14 && (q.y - expected[1]).abs() < 1e-14,
            "t = {t}: {q:?}"
        );
    }
}

// A clamped closed curve has no seam but its ends, so a single vertex away
// from them is refused for now, naming the curve.
#[test]
fn a_clamped_closed_curve_with_its_vertex_inside_is_unsupported_by_name() {
    match refused(&disc(&circle(), p(0.0, 1.0))) {
        ImportError::Unsupported { keyword, instance } => {
            assert_eq!(instance, 17);
            assert!(keyword.contains("B_SPLINE_CURVE"), "{keyword}");
        }
        other => panic!("{other:?}"),
    }
}

// A knot repeated more than degree + 1 times is refused by the multiplicity
// check itself, not later by the curve's constructor.
#[test]
fn a_multiplicity_over_the_degree_plus_one_is_refused_for_that_reason() {
    let mut too_many = collinear();
    too_many.multiplicities = vec![4, 4];
    match refused(&sheet_with(&too_many)) {
        ImportError::Malformed { detail, .. } => assert!(
            detail.contains("knot multiplicity of 4"),
            "refused for another reason: {detail}"
        ),
        other => panic!("expected Malformed, got {other:?}"),
    }
}

//! A full-turn cylinder face whose seam and rims meet at angles that differ
//! by rounding, or by a gap under the tolerance, imports with a domain of
//! exactly one turn, and its p-curves meet.
//!
//! The span of a face's p-curves may exceed a full turn by an angle strictly
//! under the linear tolerance divided by the cylinder's radius (`<`): the arc
//! by which the face would overlap itself is then under the tolerance, as a
//! gap is. At or over that angle the face is refused.

use geometry::{GeometryError, Point2, Vector3};
use records::{Curve2Record, SurfaceRecord};
use std::f64::consts::TAU;
use step::{ImportError, ImportOptions, ImportedBody, encode_real, import_body};
use topology::{Body, BodyRecord, HalfEdgeRecord, IdSource};

const CYLINDER: &str = include_str!("golden/cylinder.stp");

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), IdSource::new())
}

fn imported(text: &str) -> ImportedBody {
    match import(text) {
        Ok(body) => body,
        Err(e) => panic!("import failed: {e}"),
    }
}

/// `text` with `from` replaced by `to`, which must occur exactly once.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn real(x: f64) -> String {
    encode_real(x).expect("a finite real")
}

fn triple([x, y, z]: [f64; 3]) -> String {
    format!("({},{},{})", real(x), real(y), real(z))
}

/// The golden cylinder with its bottom vertex moved to `point`.
fn bottom_vertex_at(point: [f64; 3]) -> String {
    edit(
        CYLINDER,
        "#15=CARTESIAN_POINT('',(1.0,0.0,0.0));",
        &format!("#15=CARTESIAN_POINT('',{});", triple(point)),
    )
}

/// The golden cylinder at radius `r`, its bottom vertex at angle `bottom`
/// and its top vertex at angle `top` about the axis, the seam line staying
/// at angle zero.
fn cylinder_with_seam_vertices(r: f64, bottom: f64, top: f64) -> String {
    let mut text = CYLINDER.to_string();
    for (from, to) in [
        (
            "#15=CARTESIAN_POINT('',(1.0,0.0,0.0));".to_string(),
            format!(
                "#15=CARTESIAN_POINT('',{});",
                triple([r * bottom.cos(), r * bottom.sin(), 0.0])
            ),
        ),
        (
            "#24=CARTESIAN_POINT('',(1.0,0.0,2.0));".to_string(),
            format!(
                "#24=CARTESIAN_POINT('',{});",
                triple([r * top.cos(), r * top.sin(), 2.0])
            ),
        ),
        (
            "#26=CARTESIAN_POINT('',(1.0,0.0,0.0));".to_string(),
            format!("#26=CARTESIAN_POINT('',{});", triple([r, 0.0, 0.0])),
        ),
        (
            "#21=CIRCLE('',#20,1.0);".to_string(),
            format!("#21=CIRCLE('',#20,{});", real(r)),
        ),
        (
            "#36=CIRCLE('',#35,1.0);".to_string(),
            format!("#36=CIRCLE('',#35,{});", real(r)),
        ),
        (
            "#46=CYLINDRICAL_SURFACE('',#45,1.0);".to_string(),
            format!("#46=CYLINDRICAL_SURFACE('',#45,{});", real(r)),
        ),
    ] {
        text = edit(&text, &from, &to);
    }
    text
}

fn point_at(pcurve: &Curve2Record, t: f64) -> Point2 {
    match *pcurve {
        Curve2Record::Line2 {
            origin, velocity, ..
        } => origin + velocity * t,
        Curve2Record::Circle2 { .. } | Curve2Record::Ellipse2 { .. } => {
            panic!("no circle or ellipse p-curve on a cylinder")
        }
        Curve2Record::NurbsCurve2 { .. } => panic!("no spline p-curve on a cylinder"),
    }
}

/// Where a halfedge's p-curve starts and ends, in the halfedge's direction.
fn pcurve_ends(record: &BodyRecord, h: &HalfEdgeRecord) -> (Point2, Point2) {
    let edge = record.edges.iter().find(|e| e.id == h.edge).unwrap();
    let pcurve = h.pcurve.as_ref().unwrap();
    let domain = match *pcurve {
        Curve2Record::Line2 { domain, .. }
        | Curve2Record::Circle2 { domain, .. }
        | Curve2Record::Ellipse2 { domain, .. } => domain,
        Curve2Record::NurbsCurve2 { .. } => panic!("no spline p-curve on a cylinder"),
    };
    let (a, b) = (point_at(pcurve, domain.start), point_at(pcurve, domain.end));
    if edge.halfedge == h.id {
        (a, b)
    } else {
        (b, a)
    }
}

/// Checks that the body's one cylinder face has a domain of exactly one
/// turn, holds every p-curve of the face, and that each p-curve of its loop
/// starts in `u` within `gap` of where the one before it ends.
fn assert_full_turn(body: &Body, gap: f64) {
    let record = body.record().expect("records");
    let cylinders: Vec<_> = record
        .faces
        .iter()
        .filter_map(|f| match f.surface {
            SurfaceRecord::Cylinder { u_domain, .. } => Some((f, u_domain)),
            _ => None,
        })
        .collect();
    assert_eq!(cylinders.len(), 1);
    let (face, u) = cylinders[0];
    assert_eq!(u.end, u.start + TAU, "the domain is {u:?}");
    let in_face: Vec<_> = record
        .halfedges
        .iter()
        .filter(|h| {
            let bound = record
                .loops
                .iter()
                .find(|l| Some(l.id) == h.parent_loop)
                .unwrap();
            bound.face == face.id
        })
        .collect();
    assert_eq!(in_face.len(), 4);
    for h in &in_face {
        let (start, end) = pcurve_ends(&record, h);
        for p in [start, end] {
            assert!(u.start <= p.u && p.u <= u.end, "{p:?} is outside {u:?}");
        }
        let next = record.halfedges.iter().find(|n| n.id == h.next).unwrap();
        let (next_start, _) = pcurve_ends(&record, next);
        assert!(
            (next_start.u - end.u).abs() <= gap,
            "{:?} ends at {end:?}, {:?} starts at {next_start:?}",
            h.id,
            next.id
        );
    }
    assert_pcurves_inside_surfaces(body);
}

/// Every p-curve's ends lie in its face's surface domain.
fn assert_pcurves_inside_surfaces(body: &Body) {
    for (_, halfedge) in body.halfedges().iter() {
        let bound = body.loops().get(halfedge.parent_loop().unwrap()).unwrap();
        let surface = body.faces().get(bound.face()).unwrap().surface();
        let pcurve = halfedge.pcurve().unwrap();
        for t in [pcurve.domain().start(), pcurve.domain().end()] {
            let p = pcurve.evaluate(t).unwrap();
            assert!(
                surface.evaluate(p.u, p.v).is_ok(),
                "{p:?} is off the surface"
            );
        }
    }
}

/// Imports `text`, validates it, and checks its cylinder face.
fn assert_imports_full_turn(text: &str, gap: f64) {
    let import = imported(text);
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
    assert_full_turn(&import.body, gap);
}

/// How far apart a p-curve's end and the next one's start may be in `u` when
/// they meet at one vertex: rounding only.
const ROUNDING: f64 = 1e-12;

// Repro of the stress test: one vertex off the seam line by rounding noise,
// or by a gap well inside the 1e-4 mm tolerance.
#[test]
fn a_seam_vertex_off_the_line_by_under_the_tolerance_imports() {
    for offset in [1e-15, 1e-9, 1e-6, 5e-5, -1e-15, -5e-5] {
        let text = bottom_vertex_at([1.0, offset, 0.0]);
        assert_imports_full_turn(&text, ROUNDING);
    }
}

#[test]
fn a_flipped_cylinder_axis_with_a_turned_reference_imports() {
    let (sin, cos) = 0.3f64.sin_cos();
    let text = edit(
        CYLINDER,
        "#43=DIRECTION('',(0.0,0.0,1.0));",
        "#43=DIRECTION('',(0.0,0.0,-1.0));",
    );
    let text = edit(
        &text,
        "#44=DIRECTION('',(1.0,0.0,0.0));",
        &format!("#44=DIRECTION('',{});", triple([cos, sin, 0.0])),
    );
    assert_imports_full_turn(&text, ROUNDING);
}

// The span exceeds a full turn by the difference of the two vertices'
// angles, 2e. Each vertex is r * e from the seam line, half the tolerance,
// so only the span decides. The angle allowed is linear / radius: at radius
// 10 that is 1e-5 rad, far above the angular tolerance (1e-11 rad).
#[test]
fn a_span_just_under_a_full_turn_plus_the_tolerance_imports() {
    for r in [1.0, 10.0] {
        let allowed = ImportOptions::default().tolerance.linear() / r;
        let e = allowed / 2.0 * (1.0 - 1e-6);
        let text = cylinder_with_seam_vertices(r, e, -e);
        // The meeting at the seam's far end keeps the 2e gap.
        assert_imports_full_turn(&text, 2.0 * e * (1.0 + 1e-9));
    }
}

#[test]
fn a_span_just_over_a_full_turn_plus_the_tolerance_is_refused() {
    for r in [1.0, 10.0] {
        let allowed = ImportOptions::default().tolerance.linear() / r;
        let e = allowed / 2.0 * (1.0 + 1e-6);
        let text = cylinder_with_seam_vertices(r, e, -e);
        match import(&text) {
            Err(ImportError::Geometry {
                keyword,
                instance,
                error: GeometryError::ExceedsFullTurn { .. },
            }) => assert_eq!((keyword.as_str(), instance), ("CYLINDRICAL_SURFACE", 46)),
            Err(other) => panic!("radius {r}: {other:?}"),
            Ok(_) => panic!("radius {r}: imported"),
        }
    }
}

// A small seeded generator, so the sweep is the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        // xorshift64*, top 53 bits as a number in [0, 1).
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn signed(&mut self) -> f64 {
        2.0 * self.next() - 1.0
    }
}

/// A rotation as its three columns, from a random unit quaternion.
fn rotation(rng: &mut Rng) -> [Vector3; 3] {
    let (a, b, c, d) = loop {
        let q = (rng.signed(), rng.signed(), rng.signed(), rng.signed());
        let n = (q.0 * q.0 + q.1 * q.1 + q.2 * q.2 + q.3 * q.3).sqrt();
        if n > 0.1 && n <= 1.0 {
            break (q.0 / n, q.1 / n, q.2 / n, q.3 / n);
        }
    };
    [
        Vector3::new(
            a * a + b * b - c * c - d * d,
            2.0 * (b * c + a * d),
            2.0 * (b * d - a * c),
        ),
        Vector3::new(
            2.0 * (b * c - a * d),
            a * a - b * b + c * c - d * d,
            2.0 * (c * d + a * b),
        ),
        Vector3::new(
            2.0 * (b * d + a * c),
            2.0 * (c * d - a * b),
            a * a - b * b - c * c + d * d,
        ),
    ]
}

/// The coordinates in `line`, a `CARTESIAN_POINT` or `DIRECTION` written as
/// the golden files write them.
fn coordinates(line: &str) -> Option<(&str, [f64; 3])> {
    let open = line.find("('',(")?;
    let head = &line[..open];
    let body = line[open + 5..].strip_suffix("));")?;
    let mut parts = body.split(',').map(|s| s.parse::<f64>().ok());
    let xyz = [parts.next()??, parts.next()??, parts.next()??];
    Some((head, xyz))
}

/// The golden cylinder moved by `rotate` and then `shift`, every point and
/// direction rewritten with every bit.
fn moved_cylinder(rotate: [Vector3; 3], shift: Vector3) -> String {
    let apply = |[x, y, z]: [f64; 3]| rotate[0] * x + rotate[1] * y + rotate[2] * z;
    CYLINDER
        .lines()
        .map(|line| match coordinates(line) {
            Some((head, xyz)) if head.ends_with("CARTESIAN_POINT") => {
                let p = apply(xyz) + shift;
                format!("{head}('',{});", triple([p.x, p.y, p.z]))
            }
            Some((head, xyz)) if head.ends_with("DIRECTION") => {
                let d = apply(xyz);
                format!("{head}('',{});", triple([d.x, d.y, d.z]))
            }
            _ => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// The stress test found about half of moved cylinders refused. Translations
// reach 1e4 mm; the vertices are then off the seam line by rounding only.
// Each must import, and export and import back to the same body.
#[test]
fn moved_cylinders_import_and_round_trip() {
    let mut rng = Rng(0x5eed_1234_abcd_0001);
    let options = step::ExportOptions {
        product: step::ProductSpec {
            id: "c".to_string(),
            name: "c".to_string(),
            description: String::new(),
        },
        description: String::new(),
        file_name: "c.stp".to_string(),
        time_stamp: "2026-01-02T03:04:05".to_string(),
        length_uncertainty_mm: 1e-5,
    };
    for case in 0..500 {
        let rotate = rotation(&mut rng);
        let scale = 10f64.powf(4.0 * rng.next());
        let shift = Vector3::new(rng.signed(), rng.signed(), rng.signed()) * scale;
        let text = moved_cylinder(rotate, shift);
        let first = match import(&text) {
            Ok(import) => import,
            Err(e) => panic!("case {case}: {e}"),
        };
        assert_eq!(first.body.validate(first.tolerance), Ok(()), "case {case}");
        assert_full_turn(&first.body, ROUNDING);

        let written = step::export_body(&first.body, &options).expect("exports");
        let second = imported(&written);
        assert_eq!(second.ids, step::IdOrigin::Restored, "case {case}");
        assert_eq!(
            second.body.validate(second.tolerance),
            Ok(()),
            "case {case}"
        );
        assert_full_turn(&second.body, ROUNDING);
        let (a, b) = (first.body.record().unwrap(), second.body.record().unwrap());
        for (x, y) in a.vertices.iter().zip(&b.vertices) {
            assert_eq!((x.id, x.position), (y.id, y.position), "case {case}");
        }
        for (x, y) in a.halfedges.iter().zip(&b.halfedges) {
            let links = |h: &HalfEdgeRecord| (h.id, h.origin, h.twin, h.next, h.edge);
            assert_eq!(links(x), links(y), "case {case}");
        }
        // The exporter writes each frame's axes as the kernel normalized
        // them, which may differ from the file's in the last place, so the
        // geometry is compared to within rounding, not bit for bit.
        for (x, y) in a.faces.iter().zip(&b.faces) {
            let frame = |s: &SurfaceRecord| match *s {
                SurfaceRecord::Plane { frame, .. }
                | SurfaceRecord::Cylinder { frame, .. }
                | SurfaceRecord::Cone { frame, .. }
                | SurfaceRecord::Torus { frame, .. } => frame,
                SurfaceRecord::NurbsSurface { .. } => panic!("no spline surface on a cylinder"),
            };
            let (f, g) = (frame(&x.surface), frame(&y.surface));
            assert!((f.origin - g.origin).length() <= 1e-9, "case {case}");
            assert!((f.z_axis - g.z_axis).length() <= 1e-12, "case {case}");
            assert!((f.x_axis - g.x_axis).length() <= 1e-12, "case {case}");
        }
    }
}

/// `text`, a cylinder written as the golden one is, with the side's loop
/// started at its `start`th edge: 0 and 2 are the rims, 1 and 3 the seam.
fn loop_started_at(text: &str, start: usize) -> String {
    let mut edges = ["#23", "#31", "#38", "#39"];
    edges.rotate_left(start);
    edit(
        text,
        "#40=EDGE_LOOP('rcad:2',(#23,#31,#38,#39));",
        &format!("#40=EDGE_LOOP('rcad:2',({}));", edges.join(",")),
    )
}

// A file may start a loop at any of its edges. A loop that starts at the seam
// starts at an angle off the grid, so its rims end a rounding past the turn.
#[test]
fn moved_cylinders_import_whichever_edge_the_loop_starts_at() {
    let mut rng = Rng(0x5eed_1234_abcd_0002);
    for case in 0..500 {
        let rotate = rotation(&mut rng);
        let scale = 10f64.powf(4.0 * rng.next());
        let shift = Vector3::new(rng.signed(), rng.signed(), rng.signed()) * scale;
        let text = moved_cylinder(rotate, shift);
        for start in 0..4 {
            let text = loop_started_at(&text, start);
            let import = match import(&text) {
                Ok(import) => import,
                Err(e) => panic!("case {case}, loop from edge {start}: {e}"),
            };
            assert_eq!(import.body.validate(import.tolerance), Ok(()));
            assert_full_turn(&import.body, ROUNDING);
        }
    }
}

// The span allowed is strictly under a turn plus the tolerance's angle (`<`).
// At radius 1 that angle is the linear tolerance, so the tolerance can be set
// to the very number by which a refused span exceeds a turn.
#[test]
fn a_span_of_exactly_a_turn_plus_the_tolerance_is_refused() {
    let import_at = |linear: f64| {
        let angular = ImportOptions::default().tolerance.angular();
        let tolerance = numeric::Tolerance::new(linear, angular).unwrap();
        let text = cylinder_with_seam_vertices(1.0, 5e-5, -5e-5);
        let file = step::read(text.as_bytes()).unwrap();
        import_body(&file, &ImportOptions { tolerance }, IdSource::new())
    };
    let excess = |result: Result<ImportedBody, ImportError>| match result {
        Err(ImportError::Geometry {
            error: GeometryError::ExceedsFullTurn { domain },
            ..
        }) => domain.end() - (domain.start() + TAU),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("imported"),
    };
    let over = excess(import_at(9e-5));
    assert_eq!(excess(import_at(over)), over);
    assert_full_turn(&import_at(over.next_up()).unwrap().body, 1.1e-4);
}

// A loop's first p-curve starts at the angle of its first vertex, in
// (-π, π]. With the vertex at exactly -π or π, or a rounding or a billionth
// either side, the p-curve's own start can be a turn off that, and the
// domain with it. These are the domains import gave before `place_loops`
// placed the face, which reduces a first p-curve to (-π, π] from its own
// start: `(flip, tilt, start, end)` for a reference direction of
// `(-1, tilt, 0)` and an axis of `(0, 0, flip)`.
#[test]
fn a_loop_starting_on_the_back_of_the_axis_keeps_its_vertex_angle() {
    let cases: [(f64, f64, f64, f64); 8] = [
        (1.0, 0.0, 3.1415926535897967, 9.424777960769383),
        (1.0, 1e-17, -3.1415926535897967, 3.1415926535897896),
        (1.0, 1e-9, -3.141592652589793, 3.141592654589793),
        (1.0, -1e-9, 3.141592652589793, 9.42477795976938),
        (-1.0, 0.0, -3.1415926535897896, 3.1415926535897967),
        (-1.0, 1e-17, -3.1415926535897896, 3.1415926535897967),
        (-1.0, 1e-9, -3.141592654589793, 3.141592652589793),
        (-1.0, -1e-9, -9.42477795976938, -3.141592652589793),
    ];
    for (flip, tilt, start, end) in cases {
        let text = edit(
            CYLINDER,
            "#43=DIRECTION('',(0.0,0.0,1.0));",
            &format!("#43=DIRECTION('',(0.0,0.0,{flip:?}));"),
        );
        let text = edit(
            &text,
            "#44=DIRECTION('',(1.0,0.0,0.0));",
            &format!("#44=DIRECTION('',{});", triple([-1.0, tilt, 0.0])),
        );
        let import = imported(&text);
        let record = import.body.record().expect("records");
        let u = record
            .faces
            .iter()
            .find_map(|f| match f.surface {
                SurfaceRecord::Cylinder { u_domain, .. } => Some(u_domain),
                _ => None,
            })
            .expect("one cylinder");
        assert_eq!(
            (u.start.to_bits(), u.end.to_bits()),
            (start.to_bits(), end.to_bits()),
            "axis {flip}, tilt {tilt:e}: {u:?}"
        );
    }
}

// The seam's slack is the linear tolerance over the cylinder's radius, and
// the tolerance is the caller's: a radius under the kernel's default
// tolerance but over a tighter import one is a real cylinder, and the slack
// is its own. Here the radius is 1e-6 mm and the tolerance 1e-9 mm, so the
// slack is 1e-3 rad; the two vertices are 4e-4 rad either side of the seam
// line, a span 8e-4 rad over a turn, which is an arc of 8e-10 mm.
#[test]
fn a_radius_under_the_default_tolerance_has_its_own_slack_at_a_tighter_import_tolerance() {
    let angular = ImportOptions::default().tolerance.angular();
    let tolerance = numeric::Tolerance::new(1e-9, angular).unwrap();
    let text = cylinder_with_seam_vertices(1e-6, 4e-4, -4e-4);
    let file = step::read(text.as_bytes()).unwrap();
    let import = import_body(&file, &ImportOptions { tolerance }, IdSource::new())
        .unwrap_or_else(|e| panic!("import failed: {e}"));
    assert_full_turn(&import.body, 8e-4 * (1.0 + 1e-9));
}

fn cylinder_with_lone_point(tilt: f64, point_angle: f64) -> String {
    let (st, ct) = tilt.sin_cos();
    let text = edit(
        CYLINDER,
        "#44=DIRECTION('',(1.0,0.0,0.0));",
        &format!("#44=DIRECTION('',{});", triple([ct, st, 0.0])),
    );
    let (s, c) = (tilt + point_angle).sin_cos();
    let text = edit(
        &text,
        "#47=ADVANCED_FACE('rcad:4',(#41),#46,.T.);",
        "#47=ADVANCED_FACE('rcad:4',(#41,#103),#46,.T.);",
    );
    edit(
        &text,
        "#66=CLOSED_SHELL",
        &format!(
            "#100=CARTESIAN_POINT('',{});\n#101=VERTEX_POINT('rcad:90',#100);\n#102=VERTEX_LOOP('rcad:91',#101);\n#103=FACE_BOUND('',#102,.T.);\n#66=CLOSED_SHELL",
            triple([c, s, 1.0])
        ),
    )
}

// A lone vertex (a VERTEX_LOOP) on the cylinder's face is part of the fit to
// one turn. The loop starts at the seam, off the angle grid, so the grid turn
// that starts at or below it ends a few rounding steps before the face's own
// turn; a vertex in that sliver is moved back by a turn, and the face still
// imports with a domain of exactly one turn.
#[test]
fn a_lone_vertex_in_the_sliver_past_the_grid_turn_still_imports_as_one_turn() {
    let tilt = 0.3f64;
    let step = 5.551115123125783e-17;
    let at = |k: f64| loop_started_at(&cylinder_with_lone_point(tilt, -tilt - k * step), 3);
    for k in [-5.0, 0.0, 1.0, 2.0, 49.0] {
        let import = imported(&at(k));
        assert_eq!(import.body.validate(import.tolerance), Ok(()), "{k}");
        assert_full_turn(&import.body, 1e-9);
    }
}

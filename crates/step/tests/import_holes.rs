//! A cylinder face with a hole in it: the golden cylinder with a window cut
//! in its side, and the piece cut out kept as a face of its own.
//!
//! The side's outer loop covers one turn of `u`, and a hole's corners are
//! first placed by their angles in `(-π, π]`, so a hole has to be moved by the
//! whole turns that bring it inside that turn.

use records::SurfaceRecord;
use std::f64::consts::{PI, TAU};
use step::{ImportError, ImportOptions, ImportedBody, encode_real, import_body};
use topology::{Body, IdSource};

const CYLINDER: &str = include_str!("golden/cylinder.stp");

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), IdSource::new())
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn real(x: f64) -> String {
    encode_real(x).expect("a finite real")
}

/// Where the window's lower edge and upper edge are.
const Z: [f64; 2] = [0.5, 1.5];

/// The cylinder of radius 1 and height 2 with a window from angle `from` to
/// `to`. The side's loop starts at its `outer`th edge, and the hole's at its
/// `inner`th.
fn windowed(from: f64, to: f64, outer: usize, inner: usize) -> String {
    let mut added = String::new();
    let mut add = |line: String| {
        added.push_str(&line);
        added.push('\n');
    };
    // Vertices 110 and 112 are at `from`, 114 and 116 at `to`, the lower of
    // each pair first.
    for (i, angle) in [from, to].into_iter().enumerate() {
        for (j, z) in Z.into_iter().enumerate() {
            let (x, y) = (real(angle.cos()), real(angle.sin()));
            let n = 110 + 4 * i + 2 * j;
            add(format!(
                "#{}=CARTESIAN_POINT('',({x},{y},{}));",
                n + 1,
                real(z)
            ));
            add(format!("#{n}=VERTEX_POINT('',#{});", n + 1));
        }
    }
    add("#120=DIRECTION('',(0.0,0.0,1.0));".into());
    add("#121=DIRECTION('',(1.0,0.0,0.0));".into());
    add("#122=VECTOR('',#120,1.0);".into());
    // The arcs, 132 below and 135 above, run from `from` to `to`.
    for (j, (z, ends)) in [(Z[0], "#110,#114"), (Z[1], "#112,#116")]
        .into_iter()
        .enumerate()
    {
        let n = 130 + 4 * j;
        add(format!("#{n}=CARTESIAN_POINT('',(0.0,0.0,{}));", real(z)));
        add(format!("#{}=AXIS2_PLACEMENT_3D('',#{n},#120,#121);", n + 1));
        add(format!("#{}=CIRCLE('',#{},1.0);", n + 2, n + 1));
        add(format!("#{}=EDGE_CURVE('',{ends},#{},.T.);", n + 3, n + 2));
    }
    // The lines, 141 at `from` and 143 at `to`, run up.
    add("#140=LINE('',#111,#122);".into());
    add("#141=EDGE_CURVE('',#110,#112,#140,.T.);".into());
    add("#142=LINE('',#115,#122);".into());
    add("#143=EDGE_CURVE('',#114,#116,#142,.T.);".into());
    // The piece runs anticlockwise seen from outside, the hole clockwise.
    let piece = [("133", "T"), ("143", "T"), ("137", "F"), ("141", "F")];
    let hole = [("141", "T"), ("137", "T"), ("143", "F"), ("133", "F")];
    for (n, edges) in [(150, piece), (160, hole)] {
        for (i, (edge, sense)) in edges.into_iter().enumerate() {
            add(format!(
                "#{}=ORIENTED_EDGE('',*,*,#{edge},.{sense}.);",
                n + i
            ));
        }
    }
    let mut hole = ["#160", "#161", "#162", "#163"];
    hole.rotate_left(inner);
    add("#170=EDGE_LOOP('',(#150,#151,#152,#153));".into());
    add("#171=FACE_OUTER_BOUND('',#170,.T.);".into());
    add("#172=ADVANCED_FACE('',(#171),#46,.T.);".into());
    add(format!("#173=EDGE_LOOP('',({}));", hole.join(",")));
    add("#174=FACE_BOUND('',#173,.T.);".into());

    let mut side = ["#23", "#31", "#38", "#39"];
    side.rotate_left(outer);
    let text = edit(
        CYLINDER,
        "#40=EDGE_LOOP('rcad:2',(#23,#31,#38,#39));",
        &format!("#40=EDGE_LOOP('rcad:2',({}));", side.join(",")),
    );
    let text = edit(
        &text,
        "#47=ADVANCED_FACE('rcad:4',(#41),#46,.T.);",
        "#47=ADVANCED_FACE('rcad:4',(#41,#174),#46,.T.);",
    );
    edit(
        &text,
        "#66=CLOSED_SHELL('rcad:3',(#47,#56,#65));",
        &format!("{added}#66=CLOSED_SHELL('rcad:3',(#47,#56,#65,#172));"),
    )
}

/// Every p-curve, taken through its face's surface, is on its edge's curve.
fn assert_pcurves_follow_edges(body: &Body, what: &str) {
    for (_, halfedge) in body.halfedges().iter() {
        let bound = body.loops().get(halfedge.parent_loop().unwrap()).unwrap();
        let surface = body.faces().get(bound.face()).unwrap().surface();
        let curve = body.edges().get(halfedge.edge()).unwrap().curve();
        let pcurve = halfedge.pcurve().unwrap();
        let domain = pcurve.domain();
        for i in 0..=8 {
            let t = (domain.start() + (domain.end() - domain.start()) * f64::from(i) / 8.0)
                .min(domain.end());
            let p = pcurve.evaluate(t).unwrap();
            let on_surface = surface
                .evaluate(p.u, p.v)
                .unwrap_or_else(|e| panic!("{what}: {p:?} is off the surface: {e}"));
            let gap = (on_surface - curve.evaluate(t).unwrap()).length();
            assert!(gap < 1e-12, "{what}: {gap:e} apart at {t}");
        }
    }
}

/// The side has one hole and a domain of one turn, and the piece has none and
/// covers the window's angle.
fn assert_windowed(import: &ImportedBody, width: f64, what: &str) {
    let body = &import.body;
    assert_eq!(body.validate(import.tolerance), Ok(()), "{what}");
    assert_pcurves_follow_edges(body, what);
    let record = body.record().expect("records");
    assert_eq!(record.faces.len(), 4);
    let mut spans: Vec<(usize, f64)> = record
        .faces
        .iter()
        .filter_map(|f| match f.surface {
            SurfaceRecord::Cylinder { u_domain, .. } => {
                Some((f.inner.len(), u_domain.end - u_domain.start))
            }
            _ => None,
        })
        .collect();
    spans.sort_by_key(|&(holes, _)| holes);
    let [(0, piece), (1, side)] = spans[..] else {
        panic!("{what}: {spans:?}");
    };
    assert!((piece - width).abs() < 1e-12, "{what}: {piece}");
    assert!((side - TAU).abs() < 1e-12, "{what}: {side}");
}

// The seam is at angle 0, so a window from 0.1 to TAU - 0.1 can be anywhere
// but across it. Some start below angle π and end above it, where the angle
// of a point jumps by a turn.
#[test]
fn a_window_anywhere_but_across_the_seam_imports() {
    for width in [0.2, 1.0, 3.5] {
        let last = TAU - 0.1 - width;
        for step in 0..=12 {
            let from = 0.1 + (last - 0.1) * f64::from(step) / 12.0;
            for outer in 0..4 {
                for inner in 0..4 {
                    let what = format!("{width} from {from}, loops from {outer} and {inner}");
                    let text = windowed(from, from + width, outer, inner);
                    match import(&text) {
                        Ok(import) => assert_windowed(&import, width, &what),
                        Err(e) => panic!("{what}: {e}"),
                    }
                }
            }
        }
    }
}

#[test]
fn a_windowed_cylinder_round_trips() {
    let options = step::ExportOptions {
        product: step::ProductSpec {
            id: "w".to_string(),
            name: "w".to_string(),
            description: String::new(),
        },
        description: String::new(),
        file_name: "w.stp".to_string(),
        time_stamp: "2026-01-02T03:04:05".to_string(),
        length_uncertainty_mm: 1e-5,
    };
    for from in [0.5, PI - 0.5, PI + 0.5] {
        let first = import(&windowed(from, from + 1.0, 0, 0)).unwrap();
        let written = step::export_body(&first.body, &options).expect("exports");
        let second = import(&written).unwrap();
        assert_eq!(second.ids, step::IdOrigin::Restored);
        assert_windowed(&second, 1.0, &format!("from {from}, again"));
    }
}

/// The side's domain in `u` and the lowest and highest `u` of its hole's
/// p-curve ends, as bits.
fn side_and_hole(text: &str) -> [u64; 4] {
    let import = import(text).expect("imports");
    let body = &import.body;
    let record = body.record().expect("records");
    let u = record
        .faces
        .iter()
        .find_map(|f| match f.surface {
            SurfaceRecord::Cylinder { u_domain, .. } if !f.inner.is_empty() => Some(u_domain),
            _ => None,
        })
        .expect("the side");
    let (face, _) = body
        .faces()
        .iter()
        .find(|(_, f)| !f.inner_loops().is_empty())
        .expect("a face with a hole");
    let hole = body.faces().get(face).unwrap().inner_loops()[0];
    let ends: Vec<f64> = body
        .halfedges()
        .iter()
        .filter(|(_, h)| h.parent_loop() == Some(hole))
        .flat_map(|(_, h)| {
            let (p, d) = (h.pcurve().unwrap(), h.pcurve().unwrap().domain());
            [d.start(), d.end()].map(|t| p.evaluate(t).unwrap().u)
        })
        .collect();
    let low = ends.iter().copied().fold(f64::INFINITY, f64::min);
    let high = ends.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    [u.start, u.end, low, high].map(f64::to_bits)
}

// A hole whose first p-curve starts at exactly -π or π, or a rounding either
// side, with the hole's loop starting at each of its four edges. The bits of
// the lowest and highest `u` of the hole are those the import gave before
// `place_loops` placed the face (the side's own domain is always `0..TAU`);
// `place_loops` gives the same bits, so a first p-curve at exactly ±π needs no
// correction of its own.
#[test]
fn a_hole_starting_on_the_back_of_the_axis_has_the_bits_the_old_import_gave() {
    let side = [0.0f64, TAU].map(f64::to_bits);
    let cases: [(f64, [[u64; 2]; 4]); 6] = [
        (
            PI,
            [
                [4614256656552045840, 4616349037210244744],
                [4614256656552045856, 4616349037210244752],
                [4614256656552045840, 4616349037210244748],
                [4614256656552045856, 4616349037210244752],
            ],
        ),
        (
            -PI,
            [
                [4614256656552045848, 4616349037210244752],
                [4614256656552045840, 4616349037210244744],
                [4614256656552045856, 4616349037210244752],
                [4614256656552045840, 4616349037210244744],
            ],
        ),
        (
            PI.next_down(),
            [
                [4614256656552045840, 4616349037210244752],
                [4614256656552045840, 4616349037210244752],
                [4614256656552045824, 4616349037210244748],
                [4614256656552045840, 4616349037210244752],
            ],
        ),
        (
            PI.next_up(),
            [
                [4614256656552045848, 4616349037210244752],
                [4614256656552045840, 4616349037210244744],
                [4614256656552045840, 4616349037210244748],
                [4614256656552045840, 4616349037210244744],
            ],
        ),
        (
            -PI.next_down(),
            [
                [4614256656552045849, 4616349037210244752],
                [4614256656552045856, 4616349037210244752],
                [4614256656552045856, 4616349037210244752],
                [4614256656552045856, 4616349037210244752],
            ],
        ),
        (
            -PI.next_up(),
            [
                [4614256656552045840, 4616349037210244744],
                [4614256656552045856, 4616349037210244752],
                [4614256656552045840, 4616349037210244748],
                [4614256656552045856, 4616349037210244752],
            ],
        ),
    ];
    for (from, holes) in cases {
        for (inner, hole) in holes.into_iter().enumerate() {
            let got = side_and_hole(&windowed(from, from + 1.0, 0, inner));
            let want = [side[0], side[1], hole[0], hole[1]];
            assert_eq!(got, want, "from {from:e}, hole from edge {inner}");
        }
    }
}

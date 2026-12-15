//! Task T3, part 1: what an import stores on each vertex and edge, at the
//! boundaries.
//!
//! A vertex stores the smallest `f64` at which it coincides with every curve
//! end it bounds, and `None` when that is no more than the kernel's linear
//! tolerance. An edge stores the next `f64` above its largest curve-to-surface
//! gap, and `None` when that gap is zero in the kernel's tolerance. Both
//! comparisons are strict: `gap < value`, and `|gap| < 1e-5` for zero.
//!
//! Every gap is exact in `f64`: the corner is raised along z from the origin,
//! so its distance to the horizontal edges through it is the raised height
//! (`sqrt(g * g) == g` for these normal numbers), and a plane through the
//! origin is moved along y, so the distance to the y = 0 lines is the offset.
//! The expected values are `next_up` of the gap, worked out by hand: the
//! smallest `s` with `g < s` is `g.next_up()`.

use numeric::Tolerance;
use step::{IMPORT_LINEAR_TOLERANCE_MM, ImportError, ImportOptions, ImportedBody};
use topology::{Fault, IdSource};

const BOX: &str = include_str!("golden/box.stp");

const T: f64 = IMPORT_LINEAR_TOLERANCE_MM;
/// The kernel's linear tolerance, `1e-5`.
const K: f64 = 1e-5;

/// The stable IDs of the four edges of the box's y = 0 face (`#116`), read
/// from the `EDGE_CURVE` names `#63`, `#100`, `#23` and `#107`.
const FACE_EDGES: [u64; 4] = [8, 29, 42, 25];
/// The `EDGE_CURVE` instances of the same four edges.
const FACE_EDGE_INSTANCES: [u32; 4] = [63, 100, 23, 107];
/// The y = 0 face.
const FACE: u32 = 116;
/// The corner at the origin, `#56`, whose stable ID is 1.
const CORNER: u32 = 56;

fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    step::import_body(&file, &ImportOptions::default(), IdSource::new())
}

/// The box with its corner at the origin raised by `gap`. It stays on the
/// vertical edge through it and moves off the two horizontal ones by exactly
/// `gap`.
fn corner_raised(text: &str, gap: f64) -> String {
    edit(
        text,
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        &format!("#55=CARTESIAN_POINT('',(0.0,0.0,{}));", real(gap)),
    )
}

/// The y = 0 face's plane moved along y to `y`, which is also how far the
/// face's four lines are off it.
fn plane_moved(text: &str, y: f64) -> String {
    edit(
        text,
        "#111=CARTESIAN_POINT('',(0.5,0.0,0.5));",
        &format!("#111=CARTESIAN_POINT('',(0.5,{},0.5));", real(y)),
    )
}

/// Stored values by stable ID, in ID order.
type Values = Vec<(u64, Option<f64>)>;

/// Every vertex's and edge's stored value, by stable ID.
fn stored(import: &ImportedBody) -> (Values, Values) {
    let body = &import.body;
    let mut vertices: Vec<_> = body
        .vertices()
        .iter()
        .map(|(h, v)| (body.vertices().id(h).unwrap().get(), v.tolerance()))
        .collect();
    let mut edges: Vec<_> = body
        .edges()
        .iter()
        .map(|(h, e)| (body.edges().id(h).unwrap().get(), e.tolerance()))
        .collect();
    vertices.sort_by_key(|x| x.0);
    edges.sort_by_key(|x| x.0);
    (vertices, edges)
}

/// What the import must do with a gap.
#[derive(Debug, Clone, Copy)]
enum Expect {
    Stored(Option<f64>),
    Refused,
}

/// The gaps at and around both thresholds, with what is stored: the same
/// table for a vertex and for an edge. Worked out as `gap.next_up()`, or
/// `None` when that is `<= 1e-5`.
fn table() -> Vec<(f64, Expect)> {
    use Expect::{Refused, Stored};
    vec![
        (0.0, Stored(None)),
        (K.next_down(), Stored(None)),
        (K, Stored(Some(K.next_up()))),
        (K.next_up(), Stored(Some(K.next_up().next_up()))),
        // The largest gap the import accepts; its stored value is exactly the
        // growth limit of the default tolerance, which `validate` allows.
        (T.next_down(), Stored(Some(T))),
        (T, Refused),
        (T.next_up(), Refused),
    ]
}

/// `gap` and, unless it is zero, `-gap`.
fn both_signs(gap: f64) -> Vec<f64> {
    if gap == 0.0 {
        vec![0.0]
    } else {
        vec![gap, -gap]
    }
}

fn check_validates(import: &ImportedBody, gap: f64) {
    assert_eq!(import.tolerance.linear(), T, "{gap:e}");
    assert_eq!(import.body.validate(import.tolerance), Ok(()), "{gap:e}");
    // Every stored value is at most 1e-4, the growth limit of the default.
    assert_eq!(
        import.body.validate(Tolerance::default()),
        Ok(()),
        "{gap:e} at the default tolerance"
    );
}

#[test]
fn the_growth_limit_of_the_default_is_the_import_tolerance() {
    // The table's `Some(T)` row relies on this, `<=` against it.
    assert_eq!(Tolerance::default().linear(), K);
    assert_eq!(Tolerance::default().max_entity_linear(), T);
}

// Vertices.

#[test]
fn a_vertex_off_its_curves_stores_the_smallest_value_it_coincides_at() {
    for (gap, expect) in table() {
        for g in both_signs(gap) {
            let text = corner_raised(BOX, g);
            match (import(&text), expect) {
                (Ok(import), Expect::Stored(value)) => {
                    let (vertices, edges) = stored(&import);
                    for (id, v) in vertices {
                        let want = if id == 1 { value } else { None };
                        assert_eq!(v, want, "gap {g:e}, vertex {id}");
                    }
                    for (id, e) in edges {
                        assert_eq!(e, None, "gap {g:e}, edge {id}");
                    }
                    check_validates(&import, g);
                }
                (Err(ImportError::VertexOffCurve { vertex, edge }), Expect::Refused) => {
                    assert_eq!(vertex, CORNER, "{g:e}");
                    // The two edges along x and y from the corner.
                    assert!([63, 71].contains(&edge), "{g:e}: #{edge}");
                }
                (other, _) => panic!("gap {g:e}: {:?} for {expect:?}", other.err()),
            }
        }
    }
}

// The stored value is the smallest at which the vertex coincides, so it is
// not enough that it is above the gap: one ulp below it must fail. This is
// the exact predicate the kernel's own checks use.
#[test]
fn a_stored_vertex_value_is_the_smallest_that_still_coincides() {
    for gap in [K, K.next_up(), 3e-5, 5e-5, T.next_down()] {
        let import = import(&corner_raised(BOX, gap)).expect("accepted");
        let (vertices, _) = stored(&import);
        let s = vertices
            .iter()
            .find(|(id, _)| *id == 1)
            .and_then(|(_, v)| *v)
            .expect("a value");
        let origin = [0.0, 0.0, 0.0];
        let corner = [0.0, 0.0, gap];
        let at = |t: f64| {
            numeric::coincident(
                corner,
                origin,
                Tolerance::new(t, Tolerance::default().angular()).unwrap(),
            )
        };
        assert_eq!(at(s), Some(true), "{gap:e}: coincident at {s:e}");
        assert_eq!(
            at(s.next_down()),
            Some(false),
            "{gap:e}: not coincident one ulp below"
        );
        assert_eq!(s, gap.next_up(), "{gap:e}");
    }
}

// Edges.

#[test]
fn an_edge_off_its_plane_stores_the_next_value_above_the_gap() {
    for (gap, expect) in table() {
        for h in both_signs(gap) {
            let text = plane_moved(BOX, h);
            match (import(&text), expect) {
                (Ok(import), Expect::Stored(value)) => {
                    let (vertices, edges) = stored(&import);
                    for (id, v) in vertices {
                        assert_eq!(v, None, "offset {h:e}, vertex {id}");
                    }
                    for (id, e) in edges {
                        let want = if FACE_EDGES.contains(&id) {
                            value
                        } else {
                            None
                        };
                        assert_eq!(e, want, "offset {h:e}, edge {id}");
                    }
                    check_validates(&import, h);
                }
                (Err(ImportError::CurveOffSurface { edge, face }), Expect::Refused) => {
                    assert_eq!(face, FACE, "{h:e}");
                    assert!(FACE_EDGE_INSTANCES.contains(&edge), "{h:e}: #{edge}");
                }
                (other, _) => panic!("offset {h:e}: {:?} for {expect:?}", other.err()),
            }
        }
    }
}

// Which edge a loop starts at does not change what is stored on a plane.
#[test]
fn the_start_of_a_loop_does_not_change_what_an_edge_stores() {
    let h = K;
    let loops = [
        "(#95,#101,#102,#108)",
        "(#101,#102,#108,#95)",
        "(#102,#108,#95,#101)",
        "(#108,#95,#101,#102)",
    ];
    for loop_ in loops {
        let text = edit(
            &plane_moved(BOX, h),
            "#109=EDGE_LOOP('rcad:38',(#95,#101,#102,#108));",
            &format!("#109=EDGE_LOOP('rcad:38',{loop_});"),
        );
        let import = import(&text).expect("accepted");
        let (_, edges) = stored(&import);
        for (id, e) in edges {
            let want = FACE_EDGES.contains(&id).then(|| K.next_up());
            assert_eq!(e, want, "{loop_}, edge {id}");
        }
    }
}

// A vertex gap and a curve gap in the same body each land on their own
// entity: the vertex's is not copied to its edges, nor the edge's to its
// vertices.
#[test]
fn a_vertex_gap_and_an_edge_gap_are_stored_each_on_its_own_entity() {
    let vertex_gap = 2e-5;
    let edge_gap = 3e-5;
    let text = plane_moved(&corner_raised(BOX, vertex_gap), edge_gap);
    let import = import(&text).expect("accepted");
    let (vertices, edges) = stored(&import);
    for (id, v) in vertices {
        let want = (id == 1).then(|| vertex_gap.next_up());
        assert_eq!(v, want, "vertex {id}");
    }
    for (id, e) in edges {
        let want = FACE_EDGES.contains(&id).then(|| edge_gap.next_up());
        assert_eq!(e, want, "edge {id}");
    }
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
}

// Error order is unchanged: vertices are checked before curves on surfaces.
#[test]
fn a_vertex_gap_is_reported_before_a_curve_gap() {
    let text = plane_moved(&corner_raised(BOX, T), T);
    match import(&text) {
        Err(ImportError::VertexOffCurve { vertex, .. }) => assert_eq!(vertex, CORNER),
        other => panic!("{:?}", other.err()),
    }
    // Over on the vertex, just over on the edge, other signs.
    let text = plane_moved(&corner_raised(BOX, -T.next_up()), -T.next_up());
    assert!(matches!(
        import(&text),
        Err(ImportError::VertexOffCurve { vertex: CORNER, .. })
    ));
}

#[test]
fn an_accepted_vertex_gap_does_not_hide_a_curve_gap() {
    for vertex_gap in [K, T.next_down()] {
        let text = plane_moved(&corner_raised(BOX, vertex_gap), T);
        match import(&text) {
            Err(ImportError::CurveOffSurface { edge, face }) => {
                assert_eq!(face, FACE);
                assert!(FACE_EDGE_INSTANCES.contains(&edge), "#{edge}");
            }
            other => panic!("{vertex_gap:e}: {:?}", other.err()),
        }
    }
}

// The boundaries do not move with the import tolerance's use: a body with a
// value at exactly the growth limit validates, and one ulp over does not.
#[test]
fn a_value_at_the_growth_limit_validates_and_one_ulp_over_does_not() {
    let mut import = import(&plane_moved(BOX, T.next_down())).expect("accepted");
    let (_, edges) = stored(&import);
    assert!(edges.iter().any(|(_, e)| *e == Some(T)));
    assert_eq!(import.body.validate(Tolerance::default()), Ok(()));
    let handle = import
        .body
        .edges()
        .iter()
        .find(|(_, e)| e.tolerance() == Some(T))
        .map(|(h, _)| h)
        .unwrap();
    import
        .body
        .set_edge_tolerance(handle, Some(T.next_up()))
        .unwrap();
    let error = import.body.validate(Tolerance::default()).unwrap_err();
    assert_eq!(error.fault, Fault::ToleranceTooLoose);
}

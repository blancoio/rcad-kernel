//! Task T3, part 1: an imported body stores what the import measured.
//!
//! Each vertex stores the smallest value at which it coincides, by
//! `numeric::coincident`, with the point where each of its edges' curves is
//! trimmed for it, when that is over the kernel's linear tolerance. Each edge
//! stores the next `f64` above the farthest its curve is from the surface of
//! a face it bounds, plus the arc its p-curve was moved round a cylinder,
//! when that is over the same. Everything else stores `None`.
//!
//! Where the expected value is a constant it was worked out in exact
//! arithmetic with Python's `fractions`: the vertex and the foot of each of
//! its edges are `f64` values, the squared gap is a rational, and the value
//! is the least `f64` `s` with `s * s` strictly above it. Every case moves a
//! corner along coordinate axes only, so the foot of the perpendicular on an
//! edge is exact. Other cases find the value by bisection on the bits, with
//! `numeric::coincident` itself, which is the definition.

#[path = "../../topology/examples/shared/bodies.rs"]
mod bodies;
#[path = "../examples/shared/corpus.rs"]
mod corpus;

use geometry::Point3;
use numeric::{Tolerance, coincident};
use std::collections::BTreeMap;
use step::{IdOrigin, ImportOptions, ImportedBody, export_body, import_body};
use topology::{Body, Handle, IdSource, Vertex};

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");
const SHEET: &str = include_str!("golden/square_sheet.stp");

/// The kernel's linear tolerance: a measured value at or under it is not
/// stored.
const KERNEL: f64 = 1e-5;
/// The import's.
const T: f64 = step::IMPORT_LINEAR_TOLERANCE_MM;

fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn imported(text: &str) -> ImportedBody {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    match import_body(&file, &ImportOptions::default(), IdSource::new()) {
        Ok(import) => {
            // Every entity in these files is named, so the IDs are the names.
            assert_eq!(import.ids, IdOrigin::Restored);
            import
        }
        Err(e) => panic!("refused: {e}"),
    }
}

/// Each vertex's stored value, by the number in its `rcad:` name.
fn vertex_values(body: &Body) -> BTreeMap<u64, Option<f64>> {
    body.vertices()
        .iter()
        .map(|(h, v)| (body.vertices().id(h).unwrap().get(), v.tolerance()))
        .collect()
}

/// Each edge's stored value, by the number in its `rcad:` name.
fn edge_values(body: &Body) -> BTreeMap<u64, Option<f64>> {
    body.edges()
        .iter()
        .map(|(h, e)| (body.edges().id(h).unwrap().get(), e.tolerance()))
        .collect()
}

fn vertex_handle(body: &Body, id: u64) -> Handle<Vertex> {
    body.vertices()
        .iter()
        .map(|(h, _)| h)
        .find(|h| body.vertices().id(*h).unwrap().get() == id)
        .expect("a vertex of that ID")
}

/// The points where the curves of the edges at `vertex` are trimmed for it:
/// the start of an edge whose first halfedge starts there, the end of one
/// whose twin does; both for a circle that starts and ends there.
fn trim_points(body: &Body, vertex: Handle<Vertex>) -> Vec<Point3> {
    let mut points = Vec::new();
    for (_, edge) in body.edges().iter() {
        let first = body.halfedges().get(edge.halfedge()).unwrap();
        let twin = body.halfedges().get(first.twin()).unwrap();
        let domain = edge.curve().domain();
        if first.origin() == vertex {
            points.push(edge.curve().evaluate(domain.start()).unwrap());
        }
        if twin.origin() == vertex {
            points.push(edge.curve().evaluate(domain.end()).unwrap());
        }
    }
    points
}

fn arr(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

fn tol_at(s: f64) -> Tolerance {
    Tolerance::new(s, Tolerance::default().angular()).unwrap()
}

fn all_coincide(vertex: Point3, points: &[Point3], s: f64) -> bool {
    points
        .iter()
        .all(|p| coincident(arr(vertex), arr(*p), tol_at(s)) == Some(true))
}

/// The smallest `f64` `s` at which `vertex` coincides, strictly, with every
/// one of `points`: bisection on the bits, as coincidence is monotone in `s`.
fn smallest_coincident(vertex: Point3, points: &[Point3]) -> f64 {
    let (mut lo, mut hi) = (f64::MIN_POSITIVE.to_bits(), 1e-3_f64.to_bits());
    assert!(!all_coincide(vertex, points, f64::from_bits(lo)), "no gap");
    assert!(
        all_coincide(vertex, points, f64::from_bits(hi)),
        "a huge gap"
    );
    // Not coincident at `lo`, coincident at `hi`.
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if all_coincide(vertex, points, f64::from_bits(mid)) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    f64::from_bits(hi)
}

/// What `body` should store at the vertex numbered `id`, by the definition,
/// or `None` if that is not over the kernel's tolerance.
fn measured_vertex(body: &Body, id: u64) -> Option<f64> {
    let handle = vertex_handle(body, id);
    let position = body.vertices().get(handle).unwrap().position();
    let points = trim_points(body, handle);
    assert!(!points.is_empty());
    if all_coincide(position, &points, KERNEL) {
        return None;
    }
    Some(smallest_coincident(position, &points))
}

/// The vertex numbered `id` stores `expected`, and that is what the
/// definition gives: coincident at it with every trim point, and apart from
/// at least one just under it.
fn assert_vertex_is(body: &Body, id: u64, expected: f64) {
    let stored = vertex_values(body)[&id];
    assert_eq!(stored, Some(expected), "vertex {id}");
    let handle = vertex_handle(body, id);
    let position = body.vertices().get(handle).unwrap().position();
    let points = trim_points(body, handle);
    assert!(all_coincide(position, &points, expected), "vertex {id}");
    assert!(
        !all_coincide(position, &points, expected.next_down()),
        "vertex {id}"
    );
    assert_eq!(measured_vertex(body, id), Some(expected));
}

fn assert_none_except(values: &BTreeMap<u64, Option<f64>>, some: &[u64], what: &str) {
    for (id, value) in values {
        if !some.contains(id) {
            assert_eq!(*value, None, "{what} {id}");
        }
    }
    for id in some {
        assert!(values.contains_key(id), "{what} {id} is not in the body");
    }
}

// The box's vertex at the origin is `rcad:1`; its edges are `rcad:8` (along
// x), `rcad:21` (along y) and `rcad:25` (along z). The corner at (1, 1, 1) is
// `rcad:30`, with edges `rcad:47`, `rcad:52` and `rcad:33`.
const ORIGIN_CORNER: u64 = 1;

fn box_with_origin_moved(dx: f64, dy: f64, dz: f64) -> String {
    edit(
        BOX,
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        &format!(
            "#55=CARTESIAN_POINT('',({},{},{}));",
            real(dx),
            real(dy),
            real(dz)
        ),
    )
}

fn assert_only_corner(import: &ImportedBody, id: u64, value: f64) {
    assert_vertex_is(&import.body, id, value);
    assert_none_except(&vertex_values(&import.body), &[id], "vertex");
    assert_none_except(&edge_values(&import.body), &[], "edge");
}

// Oracle 1.

// Raised along its vertical edge, the corner is off the two horizontal edges
// by exactly the height and on the vertical one: the value is the next `f64`.
#[test]
fn a_corner_raised_along_its_edge_stores_the_next_f64_above_the_gap() {
    for gap in [KERNEL.next_up(), 1.5e-5, 3e-5, 5e-5, 9e-5, T.next_down()] {
        let import = imported(&box_with_origin_moved(0.0, 0.0, gap));
        assert_only_corner(&import, ORIGIN_CORNER, gap.next_up());
    }
}

// Constants from exact arithmetic: (dx, dy, dz, value). The farthest end is
// the edge square to the move's larger part.
#[test]
fn a_corner_moved_off_its_edges_stores_the_smallest_value_that_coincides_with_all_three() {
    let cases: [(f64, f64, f64, f64); 7] = [
        (0.0, 0.0, 3e-5, 3.0000000000000004e-05),
        (3e-5, 4e-5, 0.0, 5.000000000000001e-05),
        (0.0, 3e-5, 4e-5, 5.000000000000001e-05),
        (2e-5, 3e-5, 6e-5, 6.708203932499369e-05),
        (-2e-5, 3e-5, -6e-5, 6.708203932499369e-05),
        (1e-5, 0.0, 0.0, 1.0000000000000003e-05),
        (0.0, 0.0, 2e-5, 2.0000000000000005e-05),
    ];
    for (dx, dy, dz, value) in cases {
        let import = imported(&box_with_origin_moved(dx, dy, dz));
        assert_only_corner(&import, ORIGIN_CORNER, value);
    }
}

// The same, at the far corner, where the coordinates are not zero and the
// moved vertex is rounded to the grid of numbers near 1. Constants from
// exact arithmetic on the rounded coordinates.
#[test]
fn a_far_corner_moved_diagonally_stores_the_value_for_its_rounded_position() {
    let cases = [
        ((0.99997, 1.00002, 1.00004), 5.00000000000167e-05),
        ((1.00002, 0.99997, 0.99996), 5.00000000000167e-05),
    ];
    for ((x, y, z), value) in cases {
        let text = edit(
            BOX,
            "#25=CARTESIAN_POINT('',(1.0,1.0,1.0));",
            &format!(
                "#25=CARTESIAN_POINT('',({},{},{}));",
                real(x),
                real(y),
                real(z)
            ),
        );
        let import = imported(&text);
        assert_only_corner(&import, 30, value);
    }
}

// Under the kernel's tolerance, nothing is stored; at it, the value just
// above it is.
#[test]
fn a_gap_under_the_kernel_tolerance_stores_nothing() {
    for gap in [0.0, 1e-9, 1e-6, KERNEL.next_down()] {
        let import = imported(&box_with_origin_moved(0.0, 0.0, gap));
        assert_none_except(&vertex_values(&import.body), &[], "vertex");
        assert_none_except(&edge_values(&import.body), &[], "edge");
    }
    // Exactly at the kernel's tolerance: the least value that coincides is
    // the next one up, which is over it.
    let import = imported(&box_with_origin_moved(0.0, 0.0, KERNEL));
    assert_only_corner(&import, ORIGIN_CORNER, KERNEL.next_up());
}

// Oracle 2: a plane moved along its normal.

/// The box with the plane of the face whose placement is at `#{point}`, which
/// is at `(x, y, z)` before the move, moved by `delta` along `axis`.
fn box_with_plane_moved(point: u32, at: (f64, f64, f64), axis: usize, delta: f64) -> String {
    let old = format!(
        "#{point}=CARTESIAN_POINT('',({:?},{:?},{:?}));",
        at.0, at.1, at.2
    );
    let mut c = [at.0, at.1, at.2];
    c[axis] += delta;
    let new = format!(
        "#{point}=CARTESIAN_POINT('',({},{},{}));",
        real(c[0]),
        real(c[1]),
        real(c[2])
    );
    edit(BOX, &old, &new)
}

/// A face of the box: its placement's point's instance, that point, the axis
/// of its normal, and the numbers of its four edges.
type BoxFace = (u32, (f64, f64, f64), usize, [u64; 4]);

const BOX_FACES: [BoxFace; 6] = [
    (49, (0.5, 0.5, 1.0), 2, [42, 47, 52, 57]),  // top
    (89, (0.5, 0.5, 0.0), 2, [8, 21, 16, 12]),   // bottom
    (111, (0.5, 0.0, 0.5), 1, [8, 29, 42, 25]),  // front
    (128, (1.0, 0.5, 0.5), 0, [12, 33, 47, 29]), // right
    (145, (0.5, 1.0, 0.5), 1, [16, 37, 52, 33]), // back
    (157, (0.0, 0.5, 0.5), 0, [21, 25, 57, 37]), // left
];

#[test]
fn a_plane_moved_along_its_normal_gives_its_edges_the_gap_next_up() {
    for (point, place, axis, edges) in BOX_FACES {
        // Multiples of 2^-16, so that 1 + h and 1 - h are exact and so is the
        // distance from an edge at 1.
        for h in [1.0 / 65536.0, 1.0 / 32768.0, 3.0 / 32768.0] {
            for delta in [h, -h] {
                let text = box_with_plane_moved(point, place, axis, delta);
                let import = imported(&text);
                let body = &import.body;
                let values = edge_values(body);
                for id in edges {
                    assert_eq!(
                        values[&id],
                        Some(h.next_up()),
                        "face #{point} edge {id} by {delta}"
                    );
                }
                assert_none_except(&values, &edges, "edge");
                // The vertices are where they were and on their curves.
                assert_none_except(&vertex_values(body), &[], "vertex");
            }
        }
    }
}

#[test]
fn a_plane_under_the_kernel_tolerance_off_stores_nothing_and_at_it_the_next_value() {
    for delta in [1e-9, -1e-6, KERNEL.next_down(), -KERNEL.next_down()] {
        let import = imported(&box_with_plane_moved(89, (0.5, 0.5, 0.0), 2, delta));
        assert_none_except(&edge_values(&import.body), &[], "edge");
    }
    for delta in [KERNEL, -KERNEL] {
        let import = imported(&box_with_plane_moved(89, (0.5, 0.5, 0.0), 2, delta));
        let values = edge_values(&import.body);
        for id in [8, 21, 16, 12] {
            assert_eq!(values[&id], Some(KERNEL.next_up()), "edge {id}");
        }
    }
}

#[test]
fn the_sheets_front_plane_moved_gives_all_four_edges_the_gap_next_up() {
    let h = 4e-5_f64;
    for delta in [h, -h] {
        let text = edit(
            SHEET,
            "#61=CARTESIAN_POINT('',(0.0,0.0,0.0));",
            &format!("#61=CARTESIAN_POINT('',(0.0,0.0,{}));", real(delta)),
        );
        let import = imported(&text);
        let values = edge_values(&import.body);
        for id in [8, 12, 16, 21] {
            assert_eq!(values[&id], Some(h.next_up()), "edge {id} by {delta}");
        }
        assert_none_except(&values, &[8, 12, 16, 21], "edge");
        assert_none_except(&vertex_values(&import.body), &[], "vertex");
    }
}

// A vertex move and a plane move together: each stores its own. The edges at
// the moved vertex are not given the vertex's gap, and the vertices on the
// moved plane are not given the plane's.
#[test]
fn a_vertex_gap_is_not_stored_on_its_edges_and_a_plane_gap_not_on_vertices() {
    let text = edit(
        &box_with_plane_moved(89, (0.5, 0.5, 0.0), 2, 3e-5),
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        &format!("#55=CARTESIAN_POINT('',(0.0,0.0,{}));", real(5e-5)),
    );
    let import = imported(&text);
    let body = &import.body;
    assert_vertex_is(body, ORIGIN_CORNER, 5e-5_f64.next_up());
    assert_none_except(&vertex_values(body), &[ORIGIN_CORNER], "vertex");
    let values = edge_values(body);
    for id in [8, 21, 16, 12] {
        assert_eq!(values[&id], Some(3e-5_f64.next_up()), "edge {id}");
    }
    assert_none_except(&values, &[8, 21, 16, 12], "edge");
}

// Oracle 3: bodies that are tight stay tight.

fn assert_tight(body: &Body, what: &str) {
    for (id, value) in vertex_values(body) {
        assert_eq!(value, None, "{what}: vertex {id}");
    }
    for (id, value) in edge_values(body) {
        assert_eq!(value, None, "{what}: edge {id}");
    }
}

#[test]
fn the_golden_files_carry_no_tolerance() {
    for (name, text) in [("box", BOX), ("cylinder", CYLINDER), ("sheet", SHEET)] {
        assert_tight(&imported(text).body, name);
    }
}

#[test]
fn a_body_we_wrote_comes_back_as_tight_as_it_left() {
    for (name, build) in bodies::ALL {
        let body = build().unwrap();
        let text = export_body(&body, &corpus::options(name)).unwrap();
        let import = imported(&text);
        assert_tight(&import.body, name);
    }
}

// Oracle 4: the cylinder's seam vertex, `rcad:1` at (1, 0, 0), turned about
// the axis by `d` radians. Its edges are the bottom rim `rcad:9` and the
// seam `rcad:13`; the top rim `rcad:18` is not at it.
//
// The cylinder's loop is the bottom rim, the seam up, the top rim and the
// seam down. The first p-curve of a loop is laid at its vertex's angle, so
// the bottom rim's starts where its curve is trimmed and is not moved: it
// stores nothing. Each p-curve after it is slid round to start where the one
// before it ended: the seam's by `d`, and so the top rim's too. Those two
// store the arc, `|d|` at radius 1, to within the rounding of working it out
// from angles near a whole turn: a few units in the last place of `2π`.
fn cylinder_with_seam_vertex_at(x: f64, y: f64) -> String {
    edit(
        CYLINDER,
        "#15=CARTESIAN_POINT('',(1.0,0.0,0.0));",
        &format!("#15=CARTESIAN_POINT('',({},{},0.0));", real(x), real(y)),
    )
}

fn assert_cylinder_turn(x: f64, y: f64, expected: Option<f64>) {
    let import = imported(&cylinder_with_seam_vertex_at(x, y));
    let body = &import.body;
    match expected {
        Some(value) => assert_vertex_is(body, 1, value),
        None => assert_eq!(vertex_values(body)[&1], None),
    }
    assert_none_except(
        &vertex_values(body),
        if expected.is_some() { &[1] } else { &[] },
        "vertex",
    );
    let edges = edge_values(body);
    let arc = y.atan2(x).abs();
    assert_eq!(edges[&9], None, "the bottom rim");
    for id in [13, 18] {
        if arc > KERNEL {
            let v = edges[&id].unwrap_or_else(|| panic!("edge {id} has no value"));
            let rounding = 64.0 * f64::EPSILON;
            assert!(v >= arc - rounding, "edge {id}: {v} is under the arc {arc}");
            assert!(v <= arc + rounding, "edge {id}: {v} is over the arc {arc}");
        } else {
            assert_eq!(edges[&id], None, "edge {id}");
        }
    }
}

#[test]
fn a_cylinder_seam_vertex_turned_stores_a_value_on_it_and_the_moved_p_curves_edges() {
    // cos and sin of 4e-5, as Python's `math` gives them, and the least
    // value that coincides with the seam's foot (1, 0, 0), from exact
    // arithmetic on those two numbers.
    let (x, y) = (0.9999999992, 3.999999998933334e-05);
    let value = 3.999999999733334e-05;
    assert_cylinder_turn(x, y, Some(value));
    // The other way round is the same.
    assert_cylinder_turn(x, -y, Some(value));
}

#[test]
fn a_cylinder_seam_vertex_turned_by_under_the_kernel_tolerance_stores_nothing() {
    let d = 5e-6_f64;
    assert_cylinder_turn(d.cos(), d.sin(), None);
}

// Oracle 5: the body is valid at the tolerance it came at, and at the kernel's
// own when every value is within the growth limit of it.
#[test]
fn an_imported_body_validates_at_its_tolerance_and_at_the_kernels() {
    let texts = [
        BOX.to_string(),
        CYLINDER.to_string(),
        SHEET.to_string(),
        box_with_origin_moved(2e-5, 3e-5, 6e-5),
        box_with_origin_moved(0.0, 0.0, T.next_down()),
        box_with_plane_moved(89, (0.5, 0.5, 0.0), 2, -T.next_down()),
        cylinder_with_seam_vertex_at(0.9999999992, 3.999999998933334e-05),
    ];
    for text in &texts {
        let import = imported(text);
        assert_eq!(import.tolerance, ImportOptions::default().tolerance);
        assert_eq!(import.body.validate(import.tolerance), Ok(()));
        let largest = vertex_values(&import.body)
            .into_values()
            .chain(edge_values(&import.body).into_values())
            .flatten()
            .fold(0.0, f64::max);
        assert!(largest <= T, "{largest}");
        assert_eq!(import.body.validate(Tolerance::default()), Ok(()));
    }
}

// Oracle 6: which edge a loop starts at in the file changes nothing stored.

/// `text` with the edges of each `EDGE_LOOP` rotated by `by` places.
fn with_loops_rotated(text: &str, by: usize) -> String {
    let mut out = String::new();
    for line in text.lines() {
        match line.find("=EDGE_LOOP(") {
            Some(at) => {
                let open = line.find(",(").expect("a list") + 2;
                let close = line.rfind("));").expect("the end");
                let items: Vec<&str> = line[open..close].split(',').collect();
                let k = by % items.len();
                let rotated: Vec<&str> = items[k..].iter().chain(&items[..k]).copied().collect();
                assert!(at > 0);
                out.push_str(&format!("{}{}));\n", &line[..open], rotated.join(",")));
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

#[test]
fn rotating_which_edge_a_loop_starts_at_changes_no_stored_value_on_planes() {
    let texts = [
        box_with_origin_moved(2e-5, 3e-5, 6e-5),
        box_with_plane_moved(89, (0.5, 0.5, 0.0), 2, -4e-5),
        box_with_plane_moved(111, (0.5, 0.0, 0.5), 1, 7e-5),
        edit(
            &box_with_origin_moved(0.0, 0.0, 3e-5),
            "#89=CARTESIAN_POINT('',(0.5,0.5,0.0));",
            &format!("#89=CARTESIAN_POINT('',(0.5,0.5,{}));", real(2e-5)),
        ),
    ];
    for text in &texts {
        let base = imported(text);
        let vertices = vertex_values(&base.body);
        let edges = edge_values(&base.body);
        assert!(vertices.values().chain(edges.values()).any(|v| v.is_some()));
        for by in 1..4 {
            let rotated = with_loops_rotated(text, by);
            assert_ne!(&rotated, text);
            let again = imported(&rotated);
            assert_eq!(vertex_values(&again.body), vertices, "rotated by {by}");
            assert_eq!(edge_values(&again.body), edges, "rotated by {by}");
        }
    }
}

// A body is imported at the tolerance it is given; the values it stores do
// not depend on it while the gaps are accepted.
#[test]
fn the_stored_values_do_not_depend_on_how_loose_the_import_is() {
    let text = box_with_origin_moved(2e-5, 3e-5, 6e-5);
    let file = step::read(text.as_bytes()).unwrap();
    let loose = ImportOptions::default()
        .with_tolerance(Tolerance::new(1e-3, Tolerance::default().angular()).unwrap());
    let at_default = imported(&text);
    let at_loose = import_body(&file, &loose, IdSource::new()).unwrap();
    assert_eq!(
        vertex_values(&at_default.body),
        vertex_values(&at_loose.body)
    );
    assert_eq!(edge_values(&at_default.body), edge_values(&at_loose.body));
    assert_eq!(at_loose.body.validate(at_loose.tolerance), Ok(()));
}

// The definition used above, by bisection with `numeric::coincident`, gives
// the constants worked out in exact arithmetic. This does not look at what
// the import stored, so it checks the tests, not the import.
#[test]
fn the_bisection_oracle_agrees_with_the_exact_constants() {
    let cases = [
        (
            box_with_origin_moved(0.0, 0.0, 3e-5),
            1,
            3.0000000000000004e-05,
        ),
        (
            box_with_origin_moved(3e-5, 4e-5, 0.0),
            1,
            5.000000000000001e-05,
        ),
        (
            box_with_origin_moved(2e-5, 3e-5, 6e-5),
            1,
            6.708203932499369e-05,
        ),
        (
            cylinder_with_seam_vertex_at(0.9999999992, 3.999999998933334e-05),
            1,
            3.999999999733334e-05,
        ),
    ];
    for (text, id, value) in cases {
        let import = imported(&text);
        assert_eq!(measured_vertex(&import.body, id), Some(value));
    }
}

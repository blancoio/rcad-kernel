//! An imported body whose edges store a value passes the kernel's own check of
//! its shapes, `Body::validate_geometry`, at the kernel's tolerance: the bodies
//! of `import_tolerance_fit.rs`, checked by the kernel instead of by the test.
//!
//! The stored value is the next `f64` above a bound worked out in `f64`, and
//! the check measures the same distance in `f64` another way. On a plane
//! square to no axis, and on a cylinder whose p-curves the import moved, the
//! two differ by a few units in the last place of the coordinates, which the
//! check allows for.

use numeric::Tolerance;
use step::{ImportOptions, ImportedBody, import_body};
use topology::IdSource;

const CYLINDER: &str = include_str!("golden/cylinder.stp");
const BOX: &str = include_str!("golden/box.stp");

fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn imported(text: &str) -> ImportedBody {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    match import_body(&file, &ImportOptions::default(), IdSource::new()) {
        Ok(import) => import,
        Err(e) => panic!("refused: {e}"),
    }
}

fn assert_valid_at_kernel(import: &ImportedBody, what: &str) {
    assert_eq!(
        import.body.validate_geometry(Tolerance::default()),
        Ok(()),
        "{what}"
    );
}

/// The text with the point at `#instance` replaced by `p`.
fn set_point(text: &str, instance: u32, p: [f64; 3]) -> String {
    let start = format!("#{instance}=CARTESIAN_POINT('',(");
    let at = text.find(&start).expect("the point is in the file");
    let end = at + text[at..].find(";\n").expect("the instance ends");
    format!(
        "{}{}{},{},{}));{}",
        &text[..at],
        start,
        real(p[0]),
        real(p[1]),
        real(p[2]),
        &text[end + 1..]
    )
}

/// Every point of the file mapped by `point`, and every direction by
/// `direction`.
fn mapped(
    text: &str,
    point: impl Fn([f64; 3]) -> [f64; 3],
    direction: impl Fn([f64; 3]) -> [f64; 3],
) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let keys = [("=CARTESIAN_POINT('',(", true), ("=DIRECTION('',(", false)];
        let found = keys
            .into_iter()
            .find_map(|(k, is_point)| line.find(k).map(|at| (at + k.len(), is_point)));
        let Some((open, is_point)) = found else {
            out.push_str(line);
            continue;
        };
        let close = open + line[open..].find(')').expect("the list closes");
        let c: Vec<f64> = line[open..close]
            .split(',')
            .map(|c| c.parse().expect("a coordinate"))
            .collect();
        let p = [c[0], c[1], c[2]];
        let q = if is_point { point(p) } else { direction(p) };
        out.push_str(&format!(
            "{}{},{},{}{}",
            &line[..open],
            real(q[0]),
            real(q[1]),
            real(q[2]),
            &line[close..]
        ));
    }
    out
}

fn translated(text: &str, by: [f64; 3]) -> String {
    mapped(text, |p| [p[0] + by[0], p[1] + by[1], p[2] + by[2]], |d| d)
}

fn rotated(text: &str, angle: f64) -> String {
    let (c, s) = (angle.cos(), angle.sin());
    let turn = move |p: [f64; 3]| [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]];
    mapped(text, turn, turn)
}

/// The bottom seam vertex (`#15`, at (1, 0, 0)) or the top one (`#24`, at
/// (1, 0, 2)) turned by `d` about the axis of the cylinder moved by `by`.
fn turned(instance: u32, d: f64, by: [f64; 3]) -> String {
    let z = if instance == 15 { 0.0 } else { 2.0 };
    set_point(
        &translated(CYLINDER, by),
        instance,
        [by[0] + d.cos(), by[1] + d.sin(), by[2] + z],
    )
}

#[test]
fn a_cylinder_with_a_seam_vertex_turned_is_valid_at_the_kernel_tolerance() {
    let turns = [
        5e-6, 9.9e-6, 1e-5, 1.01e-5, 1.1e-5, 1.5e-5, 2e-5, 3.3e-5, 5e-5, 7.7e-5, 9e-5, 9.9e-5,
    ];
    for by in [[0.0; 3], [1000.0, -250.0, 37.0], [-3.5e4, 1.25e4, -7.0e3]] {
        assert_valid_at_kernel(&imported(&translated(CYLINDER, by)), &format!("{by:?}"));
        for instance in [15, 24] {
            for d in turns {
                for d in [d, -d] {
                    let import = imported(&turned(instance, d, by));
                    assert_valid_at_kernel(&import, &format!("#{instance} by {d} at {by:?}"));
                }
            }
        }
    }
}

#[test]
fn a_turned_box_with_a_plane_moved_is_valid_at_the_kernel_tolerance() {
    for angle in [0.3, 1.0, -2.2] {
        let (c, s) = (f64::cos(angle), f64::sin(angle));
        for h in [9.9e-6, 1e-5, 1.1e-5, 3e-5, 9.9e-5, -1.1e-5, -9.9e-5] {
            let text = set_point(
                &rotated(BOX, angle),
                111,
                [c * 0.5 - s * h, s * 0.5 + c * h, 0.5],
            );
            let import = imported(&text);
            assert_valid_at_kernel(&import, &format!("plane by {h}, turned by {angle}"));
        }
    }
}

#[test]
fn a_box_away_from_the_origin_with_a_plane_moved_is_valid_at_the_kernel_tolerance() {
    for by in [
        [1000.3, -250.7, 37.1],
        [-3.5e4 + 0.1, 1.25e4 + 0.3, -7.0e3 + 0.7],
    ] {
        for h in [9.9e-6, 1e-5, 1.1e-5, 3e-5, 9.9e-5, -1.1e-5, -9.9e-5] {
            let text = set_point(
                &translated(BOX, by),
                111,
                [by[0] + 0.5, by[1] + h, by[2] + 0.5],
            );
            let import = imported(&text);
            assert_valid_at_kernel(&import, &format!("plane by {h}, moved by {by:?}"));
        }
    }
}

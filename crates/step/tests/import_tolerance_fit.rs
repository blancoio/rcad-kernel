//! Task T3, part 1: what a cylinder whose p-curves the import moved stores is
//! enough for the shapes to fit at the kernel's tolerance.
//!
//! The import moves a cylinder's p-curves round its axis so that each starts
//! where the one before it ended. An edge whose p-curve was moved then has
//! its surface at the p-curve off its curve by about the arc it was moved.
//! The edge's stored value must cover that: at every sample, the surface at
//! the p-curve coincides with the curve, by `numeric::coincident`, at the
//! larger of the kernel's tolerance and the edge's value, plus the rounding
//! of evaluating the two points (`ROUNDINGS` units in the last place of the
//! largest coordinate). Each vertex coincides with the ends of its curves at
//! the larger of its own and the edge's, exactly. This is the check of the
//! shapes against one another that task S3 adds to the kernel, written out
//! here through the public API so that it does not depend on that task.
//!
//! The rounding is allowed for because the stored value is the next `f64`
//! above a bound worked out in `f64` one way, and the sample measures the
//! same distance in `f64` another way. The two can differ by a few units in
//! the last place of the coordinates, on a plane square to no axis as on a
//! cylinder. The kernel's own check, `Body::validate_geometry`, allows the
//! same 64 units in the last place, and `import_validate_geometry.rs` runs it
//! on these bodies.

use geometry::Point3;
use numeric::{Tolerance, coincident};
use step::{ImportOptions, ImportedBody, import_body};
use topology::{Body, IdSource, LoopBoundary};

const CYLINDER: &str = include_str!("golden/cylinder.stp");

/// The kernel's linear tolerance.
const KERNEL: f64 = 1e-5;

/// Samples along each edge, ends included.
const SAMPLES: usize = 64;

/// How many units in the last place of the largest coordinate two `f64`
/// evaluations of the same distance may differ by.
const ROUNDINGS: f64 = 64.0;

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

/// Every `CARTESIAN_POINT` of the file moved by `by`. Directions are left
/// alone, so the shape is the same, away from the origin.
fn translated(text: &str, by: [f64; 3]) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let Some(at) = line.find("=CARTESIAN_POINT('',(") else {
            out.push_str(line);
            continue;
        };
        let open = at + "=CARTESIAN_POINT('',(".len();
        let close = open + line[open..].find(')').expect("the list closes");
        let p: Vec<f64> = line[open..close]
            .split(',')
            .map(|c| c.parse().expect("a coordinate"))
            .collect();
        out.push_str(&format!(
            "{}{},{},{}{}",
            &line[..open],
            real(p[0] + by[0]),
            real(p[1] + by[1]),
            real(p[2] + by[2]),
            &line[close..]
        ));
    }
    out
}

fn arr(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

fn at(s: f64) -> Tolerance {
    Tolerance::new(s, Tolerance::default().angular()).unwrap()
}

/// The kernel's tolerance, widened to a stored value if that is larger.
fn effective(stored: Option<f64>) -> f64 {
    stored.map_or(KERNEL, |s| s.max(KERNEL))
}

/// Checks that the shapes of `body` fit at the kernel's tolerance, widened on
/// each entity to its stored value, and panics naming the first that does
/// not.
fn assert_fits_at_kernel(body: &Body, what: &str) {
    assert_eq!(body.validate(Tolerance::default()), Ok(()), "{what}");
    for (_, edge) in body.edges().iter() {
        let curve = edge.curve();
        let domain = curve.domain();
        let first = body.halfedges().get(edge.halfedge()).unwrap();
        let twin = body.halfedges().get(first.twin()).unwrap();
        // Each vertex against the end of the curve it bounds.
        for (vertex, t) in [
            (first.origin(), domain.start()),
            (twin.origin(), domain.end()),
        ] {
            let vertex = body.vertices().get(vertex).unwrap();
            let s = effective(vertex.tolerance()).max(effective(edge.tolerance()));
            let end = curve.evaluate(t).unwrap();
            assert_eq!(
                coincident(arr(vertex.position()), arr(end), at(s)),
                Some(true),
                "{what}: a vertex is off its curve's end by {}",
                (vertex.position() - end).length()
            );
        }
        // Each side's surface at its p-curve against the curve.
        let s = effective(edge.tolerance());
        for side in [first, twin] {
            let (Some(pcurve), Some(parent)) = (side.pcurve(), side.parent_loop()) else {
                continue;
            };
            let face = body.loops().get(parent).unwrap().face();
            let surface = body.faces().get(face).unwrap().surface();
            for i in 0..SAMPLES {
                let t = if i + 1 == SAMPLES {
                    domain.end()
                } else {
                    domain.start()
                        + (domain.end() - domain.start()) * (i as f64) / ((SAMPLES - 1) as f64)
                };
                let uv = pcurve.evaluate(t).unwrap();
                let on_surface = surface.evaluate(uv.u, uv.v).unwrap();
                let on_curve = curve.evaluate(t).unwrap();
                let size = [on_curve.x, on_curve.y, on_curve.z]
                    .iter()
                    .fold(1.0_f64, |m, c| m.max(c.abs()));
                let rounding = ROUNDINGS * f64::EPSILON * size;
                assert_eq!(
                    coincident(arr(on_surface), arr(on_curve), at(s + rounding)),
                    Some(true),
                    "{what}: the surface at a p-curve is off its curve by {} at {t}, \
                     and the edge stores {:?}",
                    (on_surface - on_curve).length(),
                    edge.tolerance()
                );
            }
        }
    }
    for (_, bound) in body.loops().iter() {
        // Every loop with edges has a p-curve on each side.
        if let LoopBoundary::HalfEdges(h) = bound.boundary() {
            assert!(body.halfedges().get(h).unwrap().pcurve().is_some());
        }
    }
}

/// Turns about the axis, in radians, around the kernel's tolerance and up to
/// just under the import's. The cylinder's radius is 1, so a turn is also
/// the arc in millimetres.
const TURNS: [f64; 12] = [
    5e-6, 9.9e-6, 1e-5, 1.01e-5, 1.1e-5, 1.5e-5, 2e-5, 3.3e-5, 5e-5, 7.7e-5, 9e-5, 9.9e-5,
];

/// The bottom seam vertex (`#15`, at (1, 0, 0)) or the top one (`#24`, at
/// (1, 0, 2)) turned by `d` about the axis of a cylinder whose points are all
/// moved by `by`.
fn turned(instance: u32, d: f64, by: [f64; 3]) -> String {
    let z = if instance == 15 { 0.0 } else { 2.0 };
    set_point(
        &translated(CYLINDER, by),
        instance,
        [by[0] + d.cos(), by[1] + d.sin(), by[2] + z],
    )
}

#[test]
fn a_cylinder_with_a_seam_vertex_turned_fits_at_the_kernel_tolerance() {
    for instance in [15, 24] {
        for d in TURNS {
            for d in [d, -d] {
                let import = imported(&turned(instance, d, [0.0; 3]));
                assert_fits_at_kernel(&import.body, &format!("#{instance} by {d}"));
            }
        }
    }
}

// Away from the origin the coordinates are larger, and so is their rounding.
#[test]
fn a_cylinder_away_from_the_origin_fits_at_the_kernel_tolerance() {
    for by in [[1000.0, -250.0, 37.0], [-3.5e4, 1.25e4, -7.0e3]] {
        let tight = imported(&translated(CYLINDER, by));
        assert_fits_at_kernel(&tight.body, &format!("moved by {by:?}"));
        for instance in [15, 24] {
            for d in [1e-5, 1.1e-5, 2e-5, -5e-5, 9.9e-5] {
                let import = imported(&turned(instance, d, by));
                assert_fits_at_kernel(
                    &import.body,
                    &format!("#{instance} by {d}, moved by {by:?}"),
                );
            }
        }
    }
}

// The seam's line moved out from the axis by `g`: its curve is off the
// cylinder by `g`, and so are both its vertices.
#[test]
fn a_seam_line_off_the_cylinder_fits_at_the_kernel_tolerance() {
    for g in [9.9e-6, 1e-5, 1.1e-5, 4e-5, 9.9e-5, -9.9e-5, -1.1e-5] {
        let text = set_point(CYLINDER, 26, [1.0 + g, 0.0, 0.0]);
        let import = imported(&text);
        assert_fits_at_kernel(&import.body, &format!("seam out by {g}"));
    }
}

const BOX: &str = include_str!("golden/box.stp");

// A plane of the box moved along its normal by `h`, with the box away from
// the origin, where coordinates do not add up exactly.
#[test]
fn a_box_with_a_plane_moved_fits_at_the_kernel_tolerance() {
    for by in [
        [0.0; 3],
        [1000.3, -250.7, 37.1],
        [-3.5e4 + 0.1, 1.25e4 + 0.3, -7.0e3 + 0.7],
    ] {
        for h in [9.9e-6, 1e-5, 1.1e-5, 3e-5, 9.9e-5, -1e-5, -1.1e-5, -9.9e-5] {
            let text = set_point(
                &translated(BOX, by),
                111,
                [by[0] + 0.5, by[1] + h, by[2] + 0.5],
            );
            let import = imported(&text);
            assert_fits_at_kernel(&import.body, &format!("plane by {h}, moved by {by:?}"));
        }
    }
}

/// Every point and direction of the file turned by `angle` about the z axis.
fn rotated(text: &str, angle: f64) -> String {
    let (c, s) = (angle.cos(), angle.sin());
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let key = ["=CARTESIAN_POINT('',(", "=DIRECTION('',("]
            .into_iter()
            .find_map(|k| line.find(k).map(|at| at + k.len()));
        let Some(open) = key else {
            out.push_str(line);
            continue;
        };
        let close = open + line[open..].find(')').expect("the list closes");
        let p: Vec<f64> = line[open..close]
            .split(',')
            .map(|c| c.parse().expect("a coordinate"))
            .collect();
        out.push_str(&format!(
            "{}{},{},{}{}",
            &line[..open],
            real(c * p[0] - s * p[1]),
            real(s * p[0] + c * p[1]),
            real(p[2]),
            &line[close..]
        ));
    }
    out
}

// The same on a box turned about z, so that its side planes are not square
// to the axes and every distance is rounded.
#[test]
fn a_turned_box_with_a_plane_moved_fits_at_the_kernel_tolerance() {
    for angle in [0.3, 1.0, -2.2] {
        let (c, s) = (f64::cos(angle), f64::sin(angle));
        for h in [9.9e-6, 1e-5, 1.1e-5, 3e-5, 9.9e-5, -1.1e-5, -9.9e-5] {
            let text = set_point(
                &rotated(BOX, angle),
                111,
                [c * 0.5 - s * h, s * 0.5 + c * h, 0.5],
            );
            let import = imported(&text);
            assert_fits_at_kernel(&import.body, &format!("plane by {h}, turned by {angle}"));
        }
    }
}

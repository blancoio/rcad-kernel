//! The known-hard corpus: what `validate()` says about the test bodies that
//! have curved loops (half cylinders, cylinders, blocks with a blind hole), in
//! three placements. Every one is a finished solid, so every one must pass,
//! including the loops of lines and arcs that `validate()` judges by their
//! signed area (S8, part 2). The table of loops by row is printed with
//! `--nocapture`, to see which rule judged each loop.
//!
//! `construct` makes extruded surfaces, not bodies, so there are no
//! extrusions with arcs here. If a builder appears that makes a solid from
//! one, add it to `corpus()`.

use geometry::{Frame, Point3, Vector3};
use numeric::Tolerance;
use records::Curve2Record;
use test_bodies::{BlindHole, block, block_with_blind_hole, cylinder, half_cylinder, world};
use topology::{Body, LoopBoundary};

fn tolerance() -> Tolerance {
    Tolerance::default()
}

/// Placements: the world frame, one turned upside down (which reverses the
/// (u, v) winding of every planar face's p-curves) and one far off.
fn frames() -> Vec<(&'static str, Frame)> {
    let flipped = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, -1.0),
        Vector3::new(1.0, 0.0, 0.0),
        tolerance(),
    )
    .unwrap();
    let far = Frame::new(
        Point3::new(9e5, -9e5, 9e5),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        tolerance(),
    )
    .unwrap();
    vec![("world", world()), ("flipped", flipped), ("far", far)]
}

fn corpus() -> Vec<(String, Body)> {
    let t = tolerance();
    let mut bodies = Vec::new();
    for (place, frame) in frames() {
        let mut add = |name: &str, body: Body| bodies.push((format!("{name} @ {place}"), body));
        add(
            "half cylinder r1 h2",
            half_cylinder(1.0, 2.0, &frame, t).unwrap().body,
        );
        add(
            "half cylinder r1e-3 h1e3",
            half_cylinder(1e-3, 1e3, &frame, t).unwrap().body,
        );
        add(
            "cylinder r1 h2",
            cylinder(1.0, 2.0, &frame, t).unwrap().body,
        );
        add(
            "block 1 2 3",
            block([1.0, 2.0, 3.0], &frame, t).unwrap().body,
        );
        let hole = BlindHole {
            centre: [0.5, 0.5],
            radius: 0.25,
            depth: 0.5,
        };
        add(
            "blind hole",
            block_with_blind_hole([1.0, 1.0, 1.0], hole, &frame, t)
                .unwrap()
                .body,
        );
    }
    bodies
}

/// The row of spec 1's table a loop falls in, from its p-curves' records.
fn row(body: &Body, first: topology::Handle<topology::HalfEdge>) -> &'static str {
    let (mut n, mut lines, mut splines, mut unknown) = (0, 0, 0, 0);
    let mut at = first;
    loop {
        let halfedge = body.halfedges().get(at).unwrap();
        n += 1;
        match halfedge.pcurve().and_then(|c| Curve2Record::of(c)) {
            Some(Curve2Record::Line2 { .. }) => lines += 1,
            Some(Curve2Record::Circle2 { .. }) | Some(Curve2Record::Ellipse2 { .. }) => {}
            Some(Curve2Record::NurbsCurve2 { .. }) => splines += 1,
            _ => unknown += 1,
        }
        at = halfedge.next();
        if at == first {
            break;
        }
    }
    match () {
        _ if unknown > 0 => "2 (no record)",
        _ if splines > 0 => "2 (spline: skipped)",
        _ if lines == n => "3 (straight, exact)",
        _ if n == 1 => "4 (one arc, exact)",
        _ => "5 (area rule)",
    }
}

#[test]
fn record_the_known_hard_corpus() {
    let mut changed_rows = 0;
    for (name, body) in corpus() {
        let verdict = body.validate(tolerance());
        println!("{name}: validate = {verdict:?}");
        for (_, face) in body.faces().iter() {
            let loops =
                std::iter::once(face.outer_loop()).chain(face.inner_loops().iter().copied());
            for bound in loops {
                let kind = match body.loops().get(bound).unwrap().boundary() {
                    LoopBoundary::Vertex(_) => "1 (lone vertex)",
                    LoopBoundary::HalfEdges(first) => row(&body, first),
                };
                if kind.starts_with('5') {
                    changed_rows += 1;
                }
                println!("    {bound:?} sense {}: row {kind}", face.same_sense());
            }
        }
        // test-bodies promises a body that passes `validate()`. A failure here
        // is a finding to fix, not a test to loosen.
        assert_eq!(verdict, Ok(()), "{name}");
    }
    println!("loops in row 5 (judged by area): {changed_rows}");
}

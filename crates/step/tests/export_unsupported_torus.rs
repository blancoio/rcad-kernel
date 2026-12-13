//! Export of a torus (G7 part 4).
//!
//! A torus has a record, so export does not call it "no record"; it cannot
//! write one yet either (that is G10), and says so by name with the existing
//! `ExportError::Unsupported`. This file is its own so that G6 and G7 do not
//! edit G5's `export_unsupported.rs`. The expected texts are written out by
//! hand from `ExportError`'s `Display` (`the {what} of {holder} {id} is of
//! type {shape}, which export cannot write yet`), not taken from the code.

#[path = "../examples/shared/corpus.rs"]
mod corpus;

use geometry::{Frame, ParameterRange, Point3, Surface, Torus, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use step::{ExportError, ShapeKind, export_body};
use topology::{Body, IdSource};

/// A body of one face on `torus` and a lone vertex on its outer equator.
fn one_face_on(torus: Torus) -> (Body, topology::StableId) {
    let start = torus.evaluate(0.0, 0.0).unwrap();
    let mut body = Body::new(IdSource::new());
    let lone = body.make_vertex_face_shell(start, Arc::new(torus)).unwrap();
    let face = body
        .faces()
        .id(body.loops().get(lone).unwrap().face())
        .unwrap();
    (body, face)
}

fn torus(major: f64, minor: f64, v: ParameterRange) -> Torus {
    let t = Tolerance::default();
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    Torus::new(frame, major, minor, ParameterRange::FULL_TURN, v, t).unwrap()
}

#[test]
fn a_torus_face_is_unsupported_and_names_the_face() {
    let whole = torus(3.0, 1.0, ParameterRange::FULL_TURN);
    let (body, face) = one_face_on(whole);
    assert_eq!(
        export_body(&body, &corpus::options("t")),
        Err(ExportError::Unsupported {
            kind: ShapeKind::Surface,
            shape: "Torus",
            id: face,
        })
    );
}

#[test]
fn the_outer_part_of_a_fat_tube_is_unsupported_the_same_way() {
    let fat = torus(1.0, 2.0, ParameterRange::new(-1.8, 1.8).unwrap());
    let (body, face) = one_face_on(fat);
    assert_eq!(
        export_body(&body, &corpus::options("t")),
        Err(ExportError::Unsupported {
            kind: ShapeKind::Surface,
            shape: "Torus",
            id: face,
        })
    );
}

#[test]
fn the_message_names_the_shape_the_holder_and_its_id() {
    let (body, face) = one_face_on(torus(3.0, 1.0, ParameterRange::FULL_TURN));
    let text = export_body(&body, &corpus::options("t"))
        .unwrap_err()
        .to_string();
    // "of face {id}", not just "face" (G5 checker finding 2).
    assert_eq!(
        text,
        format!(
            "the surface of face {} is of type Torus, which export cannot write yet",
            face.get()
        )
    );
    assert!(text.contains(&format!("of face {}", face.get())), "{text}");
    assert!(!text.contains("no record"), "{text}");
}

#[test]
fn a_torus_is_refused_whichever_domain_it_has() {
    // The refusal is by type, before any geometry is read.
    for v in [
        ParameterRange::FULL_TURN,
        ParameterRange::new(-1.8, 1.8).unwrap(),
        ParameterRange::new(0.0, 1.0).unwrap(),
    ] {
        let (body, face) = one_face_on(torus(3.0, 1.0, v));
        assert_eq!(
            export_body(&body, &corpus::options("t")),
            Err(ExportError::Unsupported {
                kind: ShapeKind::Surface,
                shape: "Torus",
                id: face,
            }),
            "{v:?}"
        );
    }
}

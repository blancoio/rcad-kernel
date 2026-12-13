//! A shape that has a record but no STEP entity yet is refused by name, and
//! the error says which shape and which face or edge holds it.

#[path = "../examples/shared/corpus.rs"]
mod corpus;

use geometry::{Cone, Frame, ParameterRange, Point3, Surface, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use step::{ExportError, ShapeKind, export_body};
use topology::{Body, IdSource};

fn cone() -> Arc<dyn Surface + Send + Sync> {
    let t = Tolerance::default();
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    let v = ParameterRange::new(0.0, 3.0).unwrap();
    Arc::new(Cone::new(frame, 1.0, 0.5, ParameterRange::FULL_TURN, v, t).unwrap())
}

/// A body of one face, on a cone, with its id.
fn body_with_a_cone_face() -> (Body, topology::StableId) {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(Point3::new(1.0, 0.0, 0.0), cone())
        .unwrap();
    let face = body
        .faces()
        .id(body.loops().get(lone).unwrap().face())
        .unwrap();
    (body, face)
}

#[test]
fn a_cone_face_is_unsupported_and_names_the_face() {
    let (body, face) = body_with_a_cone_face();
    let error = export_body(&body, &corpus::options("t")).unwrap_err();
    assert_eq!(
        error,
        ExportError::Unsupported {
            kind: ShapeKind::Surface,
            shape: "Cone",
            id: face
        }
    );
}

#[test]
fn the_message_names_the_shape_the_holder_and_its_id() {
    let (body, face) = body_with_a_cone_face();
    let message = export_body(&body, &corpus::options("t"))
        .unwrap_err()
        .to_string();
    // The whole sentence, so that the holder ("face", not "edge") is checked:
    // "surface" already contains "face".
    let id = face.get();
    for part in [
        format!("the surface of face {id} is of type Cone"),
        "cannot write".to_string(),
    ] {
        assert!(message.contains(&part), "{part} not in {message}");
    }
    // Not the message of a shape with no record at all.
    assert!(!message.contains("no record"), "{message}");
}

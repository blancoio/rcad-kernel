//! A sphere has a record but no STEP entity yet (G11 adds `SPHERICAL_SURFACE`),
//! so export refuses it by name and says which face holds it.
//!
//! Status: written before the `Sphere` record arm exists. Its own file, as
//! `export_unsupported.rs` is the cone's; G6 and G7 then do not edit the
//! same file.
//!
//! Import is unchanged by G6 and keeps refusing `SPHERICAL_SURFACE` by name;
//! the existing `import.rs::a_sphere_and_a_cone_are_unsupported` is that
//! test, and must pass unchanged (spec section 2.6). The refusal on this
//! side, the export, is what the tests below pin.

#[path = "../examples/shared/corpus.rs"]
mod corpus;

use geometry::{Frame, ParameterRange, Point3, Sphere, Surface, Vector3};
use numeric::Tolerance;
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;
use step::{ExportError, ShapeKind, export_body};
use topology::{Body, IdSource};

fn sphere() -> Arc<dyn Surface + Send + Sync> {
    let t = Tolerance::default();
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    let v = ParameterRange::new(-FRAC_PI_2, FRAC_PI_2).unwrap();
    Arc::new(Sphere::new(frame, 1.0, ParameterRange::FULL_TURN, v, t).unwrap())
}

/// A body of one face, on a sphere, with its id.
fn body_with_a_sphere_face() -> (Body, topology::StableId) {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(Point3::new(1.0, 0.0, 0.0), sphere())
        .unwrap();
    let face = body
        .faces()
        .id(body.loops().get(lone).unwrap().face())
        .unwrap();
    (body, face)
}

#[test]
fn a_sphere_face_is_unsupported_and_names_the_face() {
    let (body, face) = body_with_a_sphere_face();
    let error = export_body(&body, &corpus::options("t")).unwrap_err();
    assert_eq!(
        error,
        ExportError::Unsupported {
            kind: ShapeKind::Surface,
            shape: "Sphere",
            id: face
        }
    );
}

#[test]
fn the_message_names_the_shape_the_holder_and_its_id() {
    let (body, face) = body_with_a_sphere_face();
    let message = export_body(&body, &corpus::options("t"))
        .unwrap_err()
        .to_string();
    // The whole sentence, so that the holder ("face", not "edge") is checked:
    // "surface" already contains "face".
    let id = face.get();
    for part in [
        format!("the surface of face {id} is of type Sphere"),
        "cannot write".to_string(),
    ] {
        assert!(message.contains(&part), "{part} not in {message}");
    }
    // Not the message of a shape with no record at all.
    assert!(!message.contains("no record"), "{message}");
}

//! Export refuses a spline by name, and does not read p-curves at all.

use crate::corpus;

use geometry::{
    Curve, Curve2, Frame, Line, Line2, ParameterRange, Plane, Point2, Point3, Surface, Vector2,
    Vector3,
};
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2, NurbsSurface};
use std::sync::Arc;
use step::{ExportError, ShapeKind, export_body};
use topology::{Body, BodyKind, Corner, EdgeGeometry, IdSource, StableId};

fn plane() -> Arc<dyn Surface + Send + Sync> {
    let t = Tolerance::default();
    let frame = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t,
    )
    .unwrap();
    let range = ParameterRange::new(-10.0, 10.0).unwrap();
    Arc::new(Plane::new(frame, range, range, t).unwrap())
}

fn end() -> Point3 {
    Point3::new(4.0, 0.0, 0.0)
}

/// A degree 1 spline from the origin to `end()`.
fn spline() -> NurbsCurve {
    NurbsCurve::new(
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        vec![Point3::new(0.0, 0.0, 0.0), end()],
        vec![1.0, 1.0],
    )
    .unwrap()
}

fn spline2() -> NurbsCurve2 {
    NurbsCurve2::new(
        KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
        vec![Point2::new(0.0, 0.0), Point2::new(4.0, 0.0)],
        vec![1.0, 1.0],
    )
    .unwrap()
}

fn line() -> Line {
    Line::between(Point3::new(0.0, 0.0, 0.0), end(), Tolerance::default()).unwrap()
}

fn line2() -> Line2 {
    Line2::new(
        Point2::new(0.0, 0.0),
        Vector2::new(4.0, 0.0),
        ParameterRange::new(0.0, 1.0).unwrap(),
    )
    .unwrap()
}

/// A lone vertex at the origin and one edge to `end()`, on the plane z = 0.
/// Returns the body and the ID of the edge.
fn body(
    curve: Arc<dyn Curve + Send + Sync>,
    pcurve: Arc<dyn Curve2 + Send + Sync>,
) -> (Body, StableId) {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), plane())
        .unwrap();
    let geometry = EdgeGeometry {
        curve,
        along: pcurve.clone(),
        against: pcurve,
    };
    let made = body
        .make_edge_vertex(Corner::LoneVertex(lone), end(), geometry)
        .unwrap();
    let edge = body.halfedges().get(made).unwrap().edge();
    let id = body.edges().id(edge).unwrap();
    (body, id)
}

#[test]
fn a_nurbs_curve_edge_is_unsupported_and_named() {
    let (body, edge) = body(Arc::new(spline()), Arc::new(spline2()));
    let error = export_body(&body, &corpus::options("t")).unwrap_err();
    assert_eq!(
        error,
        ExportError::Unsupported {
            kind: ShapeKind::Curve,
            shape: "NurbsCurve",
            id: edge
        }
    );
    let text = error.to_string();
    for part in ["curve", "edge", "NurbsCurve", &edge.get().to_string()] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }
}

#[test]
fn spline_p_curves_are_not_written_and_change_nothing() {
    let options = corpus::options("t");
    let (mut splines, _) = body(Arc::new(line()), Arc::new(spline2()));
    let (mut lines, _) = body(Arc::new(line()), Arc::new(line2()));
    splines.set_kind(BodyKind::Sheet);
    lines.set_kind(BodyKind::Sheet);
    let text = export_body(&splines, &options).unwrap();
    assert_eq!(text, export_body(&lines, &options).unwrap());
    assert!(!text.contains("NurbsCurve"));
}

/// A degree (1, 1) spline surface over `[-10, 10]` squared in the plane z = 0.
fn spline_surface() -> NurbsSurface {
    let knots = || KnotVector::new(1, vec![-10.0, -10.0, 10.0, 10.0]).unwrap();
    let corner = |x: f64, y: f64| Point3::new(x, y, 0.0);
    NurbsSurface::new(
        knots(),
        knots(),
        vec![
            corner(-10.0, -10.0),
            corner(-10.0, 10.0),
            corner(10.0, -10.0),
            corner(10.0, 10.0),
        ],
        vec![1.0; 4],
    )
    .unwrap()
}

/// A lone vertex at the origin on the spline surface, and the ID of its face.
fn sheet_on_spline() -> (Body, StableId) {
    let mut body = Body::new(IdSource::new());
    body.make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), Arc::new(spline_surface()))
        .unwrap();
    let (handle, _) = body.faces().iter().next().unwrap();
    let id = body.faces().id(handle).unwrap();
    (body, id)
}

#[test]
fn a_nurbs_surface_face_is_unsupported_and_named() {
    let (body, face) = sheet_on_spline();
    let error = export_body(&body, &corpus::options("t")).unwrap_err();
    assert_eq!(
        error,
        ExportError::Unsupported {
            kind: ShapeKind::Surface,
            shape: "NurbsSurface",
            id: face
        }
    );
    let text = error.to_string();
    for part in ["surface of face", "NurbsSurface", &face.get().to_string()] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }
}

#[test]
fn a_body_with_a_spline_edge_and_surface_names_the_face() {
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), Arc::new(spline_surface()))
        .unwrap();
    let side = Arc::new(spline2());
    let geometry = EdgeGeometry {
        curve: Arc::new(spline()),
        along: side.clone(),
        against: side,
    };
    body.make_edge_vertex(Corner::LoneVertex(lone), end(), geometry)
        .unwrap();
    let (handle, _) = body.faces().iter().next().unwrap();
    let face = body.faces().id(handle).unwrap();
    assert_eq!(
        export_body(&body, &corpus::options("t")).unwrap_err(),
        ExportError::Unsupported {
            kind: ShapeKind::Surface,
            shape: "NurbsSurface",
            id: face
        }
    );
}

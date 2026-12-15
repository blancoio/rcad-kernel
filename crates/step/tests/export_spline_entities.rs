//! Task S4 follow-up: the attribute order of the spline entities in export.
//!
//! The golden file of S4 was written by the writer under test, and its readback
//! test uses the writer's own attribute positions, so neither would notice a
//! wrong order. The expected lines here are typed by hand from the attribute
//! order of `b_spline_curve_with_knots`, `b_spline_surface_with_knots` and the
//! rational entities (see docs/decisions/PR-259.md for the source). Every
//! control point is replaced by its coordinates before the comparison, so the
//! order of the points is checked too, and every other token is literal.
//!
//! The fixtures are asymmetric on purpose: different degrees, knot lists and
//! sizes along `u` and `v`, so that swapping two attributes changes the line.

use crate::corpus;

use geometry::{Line2, ParameterRange, Point2, Point3, Vector2};
use nurbs::{KnotVector, NurbsCurve, NurbsSurface};
use std::sync::Arc;
use step::export_body;
use topology::{Body, Corner, EdgeGeometry, IdSource};

fn knots(degree: usize, values: &[f64]) -> KnotVector {
    KnotVector::new(degree, values.to_vec()).unwrap()
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn curve(degree: usize, k: &[f64], points: Vec<Point3>, weights: Vec<f64>) -> NurbsCurve {
    NurbsCurve::new(knots(degree, k), points, weights).unwrap()
}

/// Degree 2 along `u` with 3 rows, degree 1 along `v` with 2 columns; the
/// rows are listed along `u`.
fn polynomial_surface() -> NurbsSurface {
    NurbsSurface::new(
        knots(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
        knots(1, &[0.0, 0.0, 2.0, 2.0]),
        vec![
            p(0.0, 0.0, 0.0),
            p(0.0, 1.0, 0.5),
            p(1.0, 0.0, 1.0),
            p(1.0, 1.0, 1.5),
            p(2.0, 0.0, 2.0),
            p(2.0, 1.0, 2.5),
        ],
        vec![1.0; 6],
    )
    .unwrap()
}

/// Degree 1 along `u` with 2 rows, degree 2 along `v` with 3 columns.
fn rational_surface() -> NurbsSurface {
    NurbsSurface::new(
        knots(1, &[0.0, 0.0, 1.0, 1.0]),
        knots(2, &[0.0, 0.0, 0.0, 3.0, 3.0, 3.0]),
        vec![
            p(0.0, 0.0, 0.0),
            p(0.0, 1.0, 1.0),
            p(0.0, 2.0, 0.0),
            p(5.0, 0.0, 0.0),
            p(5.0, 1.0, 1.0),
            p(5.0, 2.0, 0.0),
        ],
        vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
    )
    .unwrap()
}

fn geometry(curve: NurbsCurve) -> EdgeGeometry {
    let range = ParameterRange::new(0.0, 2.0).unwrap();
    let line = Arc::new(Line2::new(Point2::new(0.0, 0.0), Vector2::new(0.5, 0.0), range).unwrap());
    EdgeGeometry {
        curve: Arc::new(curve),
        along: line.clone(),
        against: line,
    }
}

/// A one-face body on `surface` with a polynomial edge and a rational edge
/// leaving its lone vertex one after the other.
fn body(surface: NurbsSurface) -> Body {
    let polynomial = curve(
        2,
        &[0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0],
        vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 2.0, 0.0),
            p(3.0, 2.0, 1.0),
            p(4.0, 0.0, 1.0),
        ],
        vec![1.0; 4],
    );
    let rational = curve(
        1,
        &[0.0, 0.0, 1.0, 2.0, 2.0],
        vec![p(4.0, 0.0, 1.0), p(5.0, 1.0, 2.0), p(6.0, 3.0, 2.0)],
        vec![1.0, 2.0, 3.0],
    );
    let mut body = Body::new(IdSource::new());
    let lone = body
        .make_vertex_face_shell(p(0.0, 0.0, 0.0), Arc::new(surface))
        .unwrap();
    let first = body
        .make_edge_vertex(
            Corner::LoneVertex(lone),
            p(4.0, 0.0, 1.0),
            geometry(polynomial),
        )
        .unwrap();
    let twin = body.halfedges().get(first).unwrap().twin();
    body.make_edge_vertex(Corner::Before(twin), p(6.0, 3.0, 2.0), geometry(rational))
        .unwrap();
    body
}

/// The spline entities of the file, with each point reference replaced by the
/// point's coordinates and the `#n=` prefix dropped.
fn entities(file: &str) -> Vec<String> {
    let lines: Vec<(&str, &str)> = file
        .lines()
        .filter_map(|l| l.strip_prefix('#')?.split_once('='))
        .collect();
    let coordinates = |id: &str| -> String {
        let (_, body) = lines
            .iter()
            .find(|(n, _)| *n == id)
            .unwrap_or_else(|| panic!("no instance #{id}"));
        let inner = body
            .strip_prefix("CARTESIAN_POINT('',")
            .unwrap_or_else(|| panic!("#{id} is not a point: {body}"));
        inner.strip_suffix(");").unwrap().to_string()
    };
    lines
        .iter()
        .filter(|(_, b)| b.contains("B_SPLINE"))
        .map(|(_, b)| {
            let mut out = String::new();
            let mut rest = *b;
            while let Some(at) = rest.find('#') {
                out.push_str(&rest[..at]);
                let tail = &rest[at + 1..];
                let digits = tail
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(tail.len());
                out.push_str(&coordinates(&tail[..digits]));
                rest = &tail[digits..];
            }
            out.push_str(rest);
            out
        })
        .collect()
}

fn written(surface: NurbsSurface, name: &str) -> Vec<String> {
    entities(&export_body(&body(surface), &corpus::options(name)).unwrap())
}

#[test]
fn a_polynomial_spline_curve_is_written_in_the_schema_order() {
    let lines = written(polynomial_surface(), "spline_entities_polynomial");
    let expected = "B_SPLINE_CURVE_WITH_KNOTS('',2,\
((0.0,0.0,0.0),(1.0,2.0,0.0),(3.0,2.0,1.0),(4.0,0.0,1.0)),\
.UNSPECIFIED.,.F.,.U.,(3,1,3),(0.0,1.0,2.0),.UNSPECIFIED.);";
    assert!(
        lines.iter().any(|l| l == expected),
        "{expected}\nnot among\n{lines:#?}"
    );
}

#[test]
fn a_rational_spline_curve_is_written_in_the_schema_order() {
    let lines = written(polynomial_surface(), "spline_entities_rational_curve");
    let expected = "(BOUNDED_CURVE() \
B_SPLINE_CURVE(1,((4.0,0.0,1.0),(5.0,1.0,2.0),(6.0,3.0,2.0)),.UNSPECIFIED.,.F.,.U.) \
B_SPLINE_CURVE_WITH_KNOTS((2,1,2),(0.0,1.0,2.0),.UNSPECIFIED.) \
CURVE() GEOMETRIC_REPRESENTATION_ITEM() \
RATIONAL_B_SPLINE_CURVE((1.0,2.0,3.0)) REPRESENTATION_ITEM(''));";
    assert!(
        lines.iter().any(|l| l == expected),
        "{expected}\nnot among\n{lines:#?}"
    );
}

#[test]
fn a_polynomial_spline_surface_is_written_in_the_schema_order() {
    let lines = written(polynomial_surface(), "spline_entities_polynomial_surface");
    let expected = "B_SPLINE_SURFACE_WITH_KNOTS('',2,1,\
(((0.0,0.0,0.0),(0.0,1.0,0.5)),((1.0,0.0,1.0),(1.0,1.0,1.5)),((2.0,0.0,2.0),(2.0,1.0,2.5))),\
.UNSPECIFIED.,.F.,.F.,.U.,(3,3),(2,2),(0.0,1.0),(0.0,2.0),.UNSPECIFIED.);";
    assert!(
        lines.iter().any(|l| l == expected),
        "{expected}\nnot among\n{lines:#?}"
    );
}

#[test]
fn a_rational_spline_surface_is_written_in_the_schema_order() {
    let lines = written(rational_surface(), "spline_entities_rational_surface");
    let expected = "(BOUNDED_SURFACE() \
B_SPLINE_SURFACE(1,2,(((0.0,0.0,0.0),(0.0,1.0,1.0),(0.0,2.0,0.0)),\
((5.0,0.0,0.0),(5.0,1.0,1.0),(5.0,2.0,0.0))),.UNSPECIFIED.,.F.,.F.,.U.) \
B_SPLINE_SURFACE_WITH_KNOTS((2,2),(3,3),(0.0,1.0),(0.0,3.0),.UNSPECIFIED.) \
GEOMETRIC_REPRESENTATION_ITEM() \
RATIONAL_B_SPLINE_SURFACE(((1.0,2.0,3.0),(4.0,5.0,6.0))) REPRESENTATION_ITEM('') SURFACE());";
    assert!(
        lines.iter().any(|l| l == expected),
        "{expected}\nnot among\n{lines:#?}"
    );
}

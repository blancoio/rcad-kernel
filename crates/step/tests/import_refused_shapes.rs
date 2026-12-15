//! Files whose shapes a curve's or surface's constructor refuses, or that the
//! import tolerance makes too small, fail with the error they failed with
//! before the p-curves came from `geometry::closed_form_pcurve`: working out
//! the p-curves refuses none of them, so the gaps, and then the record of
//! each curve and surface in turn, decide which error is reported.

use geometry::GeometryError;
use numeric::Tolerance;
use step::{ImportError, ImportOptions, ImportedBody};
use topology::IdSource;

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");

fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn refused_at(text: &str, linear: Option<f64>) -> ImportError {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    let options = match linear {
        None => ImportOptions::default(),
        Some(linear) => ImportOptions {
            tolerance: Tolerance::new(linear, Tolerance::default().angular()).unwrap(),
        },
    };
    match step::import_body(&file, &options, IdSource::new()) {
        Ok(_) => panic!("accepted"),
        Err(e) => e,
    }
}

fn accepted_at(text: &str, linear: f64) -> ImportedBody {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    let options = ImportOptions {
        tolerance: Tolerance::new(linear, Tolerance::default().angular()).unwrap(),
    };
    step::import_body(&file, &options, IdSource::new()).expect("imports")
}

/// Radii a circle's constructor refuses: negative, zero, and under the
/// tolerance.
const BAD_RADII: [f64; 4] = [-1.0, 0.0, 1e-9, 1e-30];

#[test]
fn a_circle_of_a_refused_radius_on_a_cylinder_and_a_plane_is_off_its_vertex() {
    for r in BAD_RADII {
        let text = edit(
            CYLINDER,
            "#21=CIRCLE('',#20,1.0);",
            &format!("#21=CIRCLE('',#20,{});", real(r)),
        );
        assert_eq!(
            refused_at(&text, None),
            ImportError::VertexOffCurve {
                vertex: 16,
                edge: 22
            },
            "radius {r}"
        );
    }
}

// The gap check and a p-curve refused for the radius would both name this
// pair, so this pins the outcome, not which of them finds it.
#[test]
fn a_cylinder_of_a_refused_radius_is_off_its_curves() {
    for r in BAD_RADII {
        let text = edit(
            CYLINDER,
            "#46=CYLINDRICAL_SURFACE('',#45,1.0);",
            &format!("#46=CYLINDRICAL_SURFACE('',#45,{});", real(r)),
        );
        assert_eq!(
            refused_at(&text, None),
            ImportError::CurveOffSurface { edge: 22, face: 47 },
            "radius {r}"
        );
    }
}

// The golden shapes are 1 mm in radius and side. Up to that tolerance they
// import; from just over it the first curve record is refused, with the
// error its constructor gives, not as a curve off its surface.
#[test]
fn shapes_at_or_under_a_loose_tolerance_are_refused_by_their_records() {
    for linear in [0.5, 1.0] {
        accepted_at(CYLINDER, linear);
        accepted_at(BOX, linear);
    }
    for linear in [1f64.next_up(), 2.0, 7.0, 100.0] {
        assert_eq!(
            refused_at(CYLINDER, Some(linear)),
            ImportError::Geometry {
                keyword: "CIRCLE".to_string(),
                instance: 21,
                error: GeometryError::ExtentBelowTolerance { extent: 1.0 },
            },
            "{linear}"
        );
        assert_eq!(
            refused_at(BOX, Some(linear)),
            ImportError::Geometry {
                keyword: "LINE".to_string(),
                instance: 22,
                error: GeometryError::ExtentBelowTolerance { extent: 1.0 },
            },
            "{linear}"
        );
    }
}

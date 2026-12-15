//! Two refusals that moved when import began to take its p-curves from
//! `geometry::closed_form_pcurve`. The function gives no p-curve for a line
//! or circle whose p-curve on a plane would have an origin or centre past
//! the range of `f64`, nor for a circle whose start on a plane would be zero.
//! Import reports either as a curve off its surface, before the gaps are
//! measured. Before, it made the p-curve, and a later check refused the file
//! with another error, noted at each test.

use step::{ImportError, ImportOptions};
use topology::IdSource;

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn refused(text: &str) -> ImportError {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    match step::import_body(&file, &ImportOptions::default(), IdSource::new()) {
        Ok(_) => panic!("accepted"),
        Err(e) => e,
    }
}

/// The plane's origin moved far along a diagonal of the plane, and its x
/// axis turned onto that diagonal: every offset to it is finite, but its
/// length along the x axis is not.
fn far_plane(text: &str, origin: (&str, &str), axis: &str) -> String {
    let text = edit(text, origin.0, origin.1);
    let id = &axis[..axis.find('=').expect("an instance")];
    edit(&text, axis, &format!("{id}=DIRECTION('',(1.0,1.0,0.0));"))
}

// Before: `Geometry { keyword: "ORIENTED_EDGE", instance: 24, error:
// NonFinitePoint }`, from the halfedge's record.
#[test]
fn a_line_whose_pcurve_origin_overflows_is_off_its_plane() {
    let text = far_plane(
        BOX,
        (
            "#49=CARTESIAN_POINT('',(0.5,0.5,1.0));",
            "#49=CARTESIAN_POINT('',(-1.5E308,-1.5E308,1.0));",
        ),
        "#51=DIRECTION('',(1.0,0.0,0.0));",
    );
    assert_eq!(
        refused(&text),
        ImportError::CurveOffSurface { edge: 23, face: 54 }
    );
}

// Before: `Geometry { keyword: "ORIENTED_EDGE", instance: 57, error:
// NonFinitePoint }`, from the halfedge's record.
#[test]
fn a_circle_whose_pcurve_centre_overflows_is_off_its_plane() {
    let text = far_plane(
        CYLINDER,
        (
            "#60=CARTESIAN_POINT('',(0.0,0.0,2.0));",
            "#60=CARTESIAN_POINT('',(-1.5E308,-1.5E308,2.0));",
        ),
        "#62=DIRECTION('',(1.0,0.0,0.0));",
    );
    assert_eq!(
        refused(&text),
        ImportError::CurveOffSurface { edge: 37, face: 65 }
    );
}

// The top circle turned until its x axis, built from a hint along the cap's
// normal, is square to both of the cap's axes in `f64`, while its own axis
// is not square to the normal. Its start on the cap is zero. Before:
// `VertexOffCurve { vertex: 25, edge: 37 }`, from the gaps, which check every
// edge's vertices before any halfedge. Such a circle is never within the
// tolerance of the plane, so the gaps refused it either way.
#[test]
fn a_circle_whose_start_on_its_plane_is_zero_is_off_it() {
    let text = edit(
        CYLINDER,
        "#61=DIRECTION('',(0.0,0.0,1.0));",
        "#61=DIRECTION('',(3.0,2.0,-3.0));",
    );
    let text = edit(
        &text,
        "#62=DIRECTION('',(1.0,0.0,0.0));",
        "#62=DIRECTION('',(-1.0,1.0,2.0));",
    );
    let text = edit(
        &text,
        "#33=DIRECTION('',(0.0,0.0,1.0));",
        "#33=DIRECTION('',(-2.7272727272727275,-0.8181818181818182,-3.2727272727272725));",
    );
    let text = edit(
        &text,
        "#34=DIRECTION('',(1.0,0.0,0.0));",
        "#34=DIRECTION('',(0.6396021490668312,0.4264014327112208,-0.6396021490668312));",
    );
    assert_eq!(
        refused(&text),
        ImportError::CurveOffSurface { edge: 37, face: 65 }
    );
}

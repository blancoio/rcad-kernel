//! Task B7: a solid whose faces all lie on one plane has no volume, and export
//! refuses it, saying to set its kind.
//!
//! Two planes are one when each is within the file's length uncertainty of the
//! first, with `<`: a gap equal to the uncertainty is a gap.

use crate::bodies;
use crate::corpus;

use numeric::Tolerance;
use records::SurfaceRecord;
use step::{ExportError, export_body};
use topology::{Body, BodyKind, IdSource};

const UNCERTAINTY: f64 = 1e-3;

/// The back plane's offset in the boundary tests: inside the body's own linear
/// tolerance, so that the body loads.
const GAP: f64 = 5e-6;

fn export(body: &Body, uncertainty: f64) -> Result<String, ExportError> {
    let mut options = corpus::options("flat");
    options.length_uncertainty_mm = uncertainty;
    export_body(body, &options)
}

/// The two-sided square, solid, with its back plane `gap` above the front.
/// The bodies stay valid for a gap of the kernel's own linear tolerance.
fn two_planes(gap: f64) -> Body {
    let mut record = bodies::two_sided_square().unwrap().record().unwrap();
    for face in &mut record.faces {
        if !face.same_sense {
            let SurfaceRecord::Plane { frame, .. } = &mut face.surface else {
                panic!("the back is a plane");
            };
            frame.origin.z += gap;
        }
    }
    Body::from_record(&record, IdSource::new(), Tolerance::default()).unwrap()
}

#[test]
fn a_solid_square_on_one_plane_is_refused() {
    let body = bodies::two_sided_square().unwrap();
    assert_eq!(body.kind(), BodyKind::Solid);
    assert_eq!(
        export(&body, UNCERTAINTY),
        Err(ExportError::SolidWithoutVolume)
    );
}

#[test]
fn a_solid_of_one_face_on_one_plane_is_refused() {
    let mut body = bodies::square_sheet().unwrap();
    body.set_kind(BodyKind::Solid);
    assert_eq!(
        export(&body, UNCERTAINTY),
        Err(ExportError::SolidWithoutVolume)
    );
}

#[test]
fn the_same_square_as_a_sheet_is_written() {
    let mut body = bodies::two_sided_square().unwrap();
    body.set_kind(BodyKind::Sheet);
    assert!(export(&body, UNCERTAINTY).is_ok());
    assert!(export(&bodies::square_sheet().unwrap(), UNCERTAINTY).is_ok());
}

#[test]
fn a_box_is_written_as_a_solid() {
    assert!(export(&bodies::unit_box().unwrap(), UNCERTAINTY).is_ok());
}

#[test]
fn planes_closer_than_the_uncertainty_are_one_plane() {
    assert_eq!(
        export(&two_planes(GAP), GAP * 2.0),
        Err(ExportError::SolidWithoutVolume)
    );
}

#[test]
fn planes_a_distance_equal_to_the_uncertainty_apart_are_two() {
    assert!(export(&two_planes(GAP), GAP).is_ok());
}

#[test]
fn planes_further_apart_than_the_uncertainty_are_two() {
    assert!(export(&two_planes(GAP), GAP / 2.0).is_ok());
}

#[test]
fn the_planes_agree_whichever_side_the_gap_is() {
    assert_eq!(
        export(&two_planes(-GAP), GAP * 2.0),
        Err(ExportError::SolidWithoutVolume)
    );
    assert!(export(&two_planes(-GAP), GAP).is_ok());
}

#[test]
fn a_bad_uncertainty_is_still_the_uncertainty_error() {
    let body = bodies::two_sided_square().unwrap();
    assert!(matches!(
        export(&body, 0.0),
        Err(ExportError::Step(
            step::StepError::InvalidUncertainty { .. }
        ))
    ));
}

#[test]
fn the_message_says_what_to_do() {
    assert_eq!(
        ExportError::SolidWithoutVolume.to_string(),
        "the body is a solid with no volume, since all its faces lie on one plane; \
         set the body's kind to Sheet to export it"
    );
}

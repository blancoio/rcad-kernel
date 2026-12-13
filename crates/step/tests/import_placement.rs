//! `AXIS2_PLACEMENT_3D` with its optional axis or reference direction left
//! out (`$`). A missing axis is +z. A missing reference direction is the
//! kernel's own choice: the cross product of the coordinate axis least aligned
//! with the axis (the last of equals) and the axis. On a plane, cylinder or
//! circle it only sets where parameters start, so the shape is the same.

use geometry::{Point3, Vector3};
use records::{FrameRecord, SurfaceRecord};
use step::{ImportError, ImportOptions, ImportedBody, import_body};
use topology::IdSource;

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions::default(), IdSource::new())
}

fn imported(text: &str) -> ImportedBody {
    match import(text) {
        Ok(body) => body,
        Err(e) => panic!("import failed: {e}"),
    }
}

/// `text` with `from` replaced by `to`, which must occur exactly once.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

/// The frame of the plane whose placement is at `origin`.
fn plane_frame(import: &ImportedBody, origin: Point3) -> FrameRecord {
    let record = import.body.record().expect("records");
    let frames: Vec<_> = record
        .faces
        .iter()
        .filter_map(|f| match f.surface {
            SurfaceRecord::Plane { frame, .. } if frame.origin == origin => Some(frame),
            _ => None,
        })
        .collect();
    assert_eq!(frames.len(), 1, "planes at {origin:?}");
    frames[0]
}

fn assert_valid(import: &ImportedBody) {
    assert_eq!(import.body.validate(import.tolerance), Ok(()));
}

const X: Vector3 = Vector3::new(1.0, 0.0, 0.0);
const Y: Vector3 = Vector3::new(0.0, 1.0, 0.0);
const Z: Vector3 = Vector3::new(0.0, 0.0, 1.0);
const MINUS_X: Vector3 = Vector3::new(-1.0, 0.0, 0.0);
const MINUS_Y: Vector3 = Vector3::new(0.0, -1.0, 0.0);
const MINUS_Z: Vector3 = Vector3::new(0.0, 0.0, -1.0);

// The cylinder's top plane is at z = 2, facing +z with +x as its reference:
// the default frame, so both may be left out.
const TOP: &str = "#63=AXIS2_PLACEMENT_3D('',#60,#61,#62);";
const TOP_ORIGIN: Point3 = Point3::new(0.0, 0.0, 2.0);

#[test]
fn a_placement_with_neither_axis_imports_with_the_default_frame() {
    let import = imported(&edit(CYLINDER, TOP, "#63=AXIS2_PLACEMENT_3D('',#60,$,$);"));
    assert_valid(&import);
    let frame = plane_frame(&import, TOP_ORIGIN);
    assert_eq!((frame.z_axis, frame.x_axis), (Z, X));
}

#[test]
fn a_placement_with_no_reference_direction_imports() {
    let import = imported(&edit(
        CYLINDER,
        TOP,
        "#63=AXIS2_PLACEMENT_3D('',#60,#61,$);",
    ));
    assert_valid(&import);
    let frame = plane_frame(&import, TOP_ORIGIN);
    assert_eq!((frame.z_axis, frame.x_axis), (Z, X));
}

#[test]
fn a_placement_with_no_axis_and_a_reference_direction_imports() {
    let import = imported(&edit(
        CYLINDER,
        TOP,
        "#63=AXIS2_PLACEMENT_3D('',#60,$,#62);",
    ));
    assert_valid(&import);
    let frame = plane_frame(&import, TOP_ORIGIN);
    assert_eq!((frame.z_axis, frame.x_axis), (Z, X));
}

// The bottom plane faces -z: x and y are equally far from it, so the choice
// is y, and y cross -z is -x.
#[test]
fn a_downward_axis_with_no_reference_direction_takes_minus_x() {
    let text = edit(
        CYLINDER,
        "#54=AXIS2_PLACEMENT_3D('',#51,#52,#53);",
        "#54=AXIS2_PLACEMENT_3D('',#51,#52,$);",
    );
    let import = imported(&text);
    assert_valid(&import);
    let frame = plane_frame(&import, Point3::new(0.0, 0.0, 0.0));
    assert_eq!((frame.z_axis, frame.x_axis), (MINUS_Z, MINUS_X));
}

// The box's plane at x = 1 faces +x: z cross x is +y. The file gives +y too, so
// the body is unchanged.
#[test]
fn an_axis_along_x_with_no_reference_direction_takes_y() {
    let text = edit(
        BOX,
        "#131=AXIS2_PLACEMENT_3D('',#128,#129,#130);",
        "#131=AXIS2_PLACEMENT_3D('',#128,#129,$);",
    );
    let import = imported(&text);
    assert_valid(&import);
    let record = import.body.record().unwrap();
    let frames: Vec<_> = record
        .faces
        .iter()
        .filter_map(|f| match f.surface {
            SurfaceRecord::Plane { frame, .. } if frame.z_axis == X => Some(frame),
            _ => None,
        })
        .collect();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].x_axis, Y);
}

// The box's plane facing -y gives +z as its reference; left out, it is z cross
// -y, or +x, which turns the plane's parameters but not the body.
#[test]
fn an_axis_along_minus_y_with_no_reference_direction_takes_x() {
    let text = edit(
        BOX,
        "#114=AXIS2_PLACEMENT_3D('',#111,#112,#113);",
        "#114=AXIS2_PLACEMENT_3D('',#111,#112,$);",
    );
    let import = imported(&text);
    assert_valid(&import);
    let record = import.body.record().unwrap();
    let frames: Vec<_> = record
        .faces
        .iter()
        .filter_map(|f| match f.surface {
            SurfaceRecord::Plane { frame, .. } if frame.z_axis == MINUS_Y => Some(frame),
            _ => None,
        })
        .collect();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].x_axis, X);
}

/// The choice changes where two components of the axis are equally small:
/// checked at that point and just to either side, on a top plane tilted by far
/// less than the tolerance.
#[test]
fn the_least_aligned_axis_is_chosen_at_and_beside_a_tie() {
    let e = 1e-9_f64;
    for (x, y, want) in [
        (e, e, X),
        (-e, e, X),
        (e.next_up(), e, X),
        (e, e.next_down(), X),
        (e, e.next_up(), MINUS_Y),
        (e.next_down(), -e, MINUS_Y),
    ] {
        let axis = format!("#61=DIRECTION('',({x:.40},{y:.40},1.0));");
        let text = edit(CYLINDER, "#61=DIRECTION('',(0.0,0.0,1.0));", &axis);
        let text = edit(&text, TOP, "#63=AXIS2_PLACEMENT_3D('',#60,#61,$);");
        let import = imported(&text);
        assert_valid(&import);
        let frame = plane_frame(&import, TOP_ORIGIN);
        assert!(
            frame.x_axis.dot(want) > 1.0 - 1e-12,
            "({x:e}, {y:e}): {:?}",
            frame.x_axis
        );
        assert!(frame.x_axis.dot(frame.z_axis).abs() < 1e-15);
    }
}

fn assert_malformed(text: &str, want_keyword: &str, want_instance: u32, want_detail: &str) {
    match import(text) {
        Err(ImportError::Malformed {
            keyword,
            instance,
            detail,
        }) => assert_eq!(
            (keyword.as_str(), instance, detail.as_str()),
            (want_keyword, want_instance, want_detail)
        ),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("imported"),
    }
}

// The location is not optional.
#[test]
fn a_placement_with_no_location_is_refused_by_name() {
    let text = edit(CYLINDER, TOP, "#63=AXIS2_PLACEMENT_3D('',$,#61,#62);");
    assert_malformed(
        &text,
        "AXIS2_PLACEMENT_3D",
        63,
        "parameter 2 is not a reference",
    );
}

// Nor is a line's direction.
#[test]
fn a_line_with_no_direction_is_refused_by_name() {
    let text = edit(CYLINDER, "#29=LINE('',#26,#28);", "#29=LINE('',#26,$);");
    assert_malformed(&text, "LINE", 29, "parameter 3 is not a reference");
}

//! Task 37: gaps in an imported body, checked at the import tolerance, and
//! the file's length unit.
//!
//! A gap is accepted when it is strictly under the tolerance, as two
//! vertices are coincident when strictly closer than it: `gap < tolerance`.
//! A gap exactly at the tolerance is refused. The boundary cases move one
//! coordinate along an axis, so the gap is computed without rounding and is
//! exactly the value written.

use geometry::{Frame, GeometryError, Point3, Vector3};
use numeric::Tolerance;
use step::{IMPORT_LINEAR_TOLERANCE_MM, ImportError, ImportOptions, ImportedBody};
use topology::IdSource;

const BOX: &str = include_str!("golden/box.stp");
const CYLINDER: &str = include_str!("golden/cylinder.stp");
const SHEET: &str = include_str!("golden/square_sheet.stp");

const T: f64 = IMPORT_LINEAR_TOLERANCE_MM;

/// `x` as the file writes it, every bit kept.
fn real(x: f64) -> String {
    step::encode_real(x).expect("a finite real")
}

fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replace(from, to)
}

fn import_at(text: &str, options: &ImportOptions) -> Result<ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    step::import_body(&file, options, IdSource::new())
}

fn import(text: &str) -> Result<ImportedBody, ImportError> {
    import_at(text, &ImportOptions::default())
}

fn accepted(text: &str) {
    match import(text) {
        Ok(import) => assert_eq!(import.body.validate(import.tolerance), Ok(())),
        Err(e) => panic!("refused: {e}"),
    }
}

fn refused(text: &str) -> ImportError {
    match import(text) {
        Ok(_) => panic!("accepted"),
        Err(e) => e,
    }
}

/// Just under, exactly at, and just over the tolerance, each way.
fn boundary() -> [(f64, bool); 6] {
    [
        (T.next_down(), true),
        (T, false),
        (T.next_up(), false),
        (-T.next_down(), true),
        (-T, false),
        (-T.next_up(), false),
    ]
}

// Vertices off their curves.

/// The box with its corner at the origin raised by `gap`. It stays on the
/// vertical edge through it and moves off the two horizontal ones by exactly
/// `gap`.
fn box_with_corner_raised(gap: f64) -> String {
    edit(
        BOX,
        "#55=CARTESIAN_POINT('',(0.0,0.0,0.0));",
        &format!("#55=CARTESIAN_POINT('',(0.0,0.0,{}));", real(gap)),
    )
}

#[test]
fn a_vertex_off_its_curve_by_under_the_tolerance_is_accepted_and_at_it_refused() {
    for (gap, ok) in boundary() {
        let text = box_with_corner_raised(gap);
        if ok {
            accepted(&text);
        } else {
            match refused(&text) {
                ImportError::VertexOffCurve { vertex, edge } => {
                    assert_eq!(vertex, 56, "{gap}");
                    // The two edges along x and y from the corner.
                    assert!([63, 71].contains(&edge), "{gap}: #{edge}");
                }
                other => panic!("{gap}: {other:?}"),
            }
        }
    }
}

// The vertex stays where the file puts it, and the curve is trimmed where it
// projects, so an accepted gap is kept, not closed.
#[test]
fn an_accepted_gap_is_kept() {
    let gap = T.next_down();
    let Ok(import) = import(&box_with_corner_raised(gap)) else {
        panic!("the box imports");
    };
    let body = &import.body;
    let corner = body
        .vertices()
        .iter()
        .find(|(h, _)| body.vertices().id(*h).unwrap().get() == 1)
        .map(|(_, v)| v.position())
        .unwrap();
    assert_eq!(corner.z, gap);
}

#[test]
fn the_gap_is_checked_at_the_tolerance_the_import_is_given() {
    let text = box_with_corner_raised(5e-4);
    assert!(matches!(
        import(&text),
        Err(ImportError::VertexOffCurve { vertex: 56, .. })
    ));
    let loose = ImportOptions {
        tolerance: Tolerance::new(1e-3, Tolerance::default().angular()).unwrap(),
        ..ImportOptions::default()
    };
    assert!(import_at(&text, &loose).is_ok());
}

// Curves off their surfaces.

#[test]
fn a_line_off_its_plane_by_under_the_tolerance_is_accepted_and_at_it_refused() {
    for (gap, ok) in boundary() {
        // The front face's plane, moved along its normal.
        let text = edit(
            SHEET,
            "#61=CARTESIAN_POINT('',(0.0,0.0,0.0));",
            &format!("#61=CARTESIAN_POINT('',(0.0,0.0,{}));", real(gap)),
        );
        if ok {
            accepted(&text);
        } else {
            assert_eq!(
                refused(&text),
                ImportError::CurveOffSurface { edge: 23, face: 66 },
                "{gap}"
            );
        }
    }
}

#[test]
fn a_circle_off_its_plane_by_under_the_tolerance_is_accepted_and_at_it_refused() {
    for (gap, ok) in boundary() {
        // The bottom cap's plane, moved along its axis.
        let text = edit(
            CYLINDER,
            "#51=CARTESIAN_POINT('',(0.0,0.0,0.0));",
            &format!("#51=CARTESIAN_POINT('',(0.0,0.0,{}));", real(gap)),
        );
        if ok {
            accepted(&text);
        } else {
            assert_eq!(
                refused(&text),
                ImportError::CurveOffSurface { edge: 22, face: 56 },
                "{gap}"
            );
        }
    }
}

// A circle tilted out of its plane is off it by its radius times the sine of
// the tilt, at its farthest.
#[test]
fn a_tilted_circle_is_off_its_plane() {
    let text = edit(
        CYLINDER,
        "#18=DIRECTION('',(0.0,0.0,-1.0));",
        "#18=DIRECTION('',(0.0,0.001,-1.0));",
    );
    // The side is checked first, and the circle is off it too.
    assert_eq!(
        refused(&text),
        ImportError::CurveOffSurface { edge: 22, face: 47 }
    );
}

// The same circle with its flat face checked first. The circle's centre is in
// the plane, so only its tilt takes it off: by 0.001 at radius 1.
#[test]
fn a_circle_centred_in_its_plane_is_off_it_by_its_tilt() {
    let text = edit(
        CYLINDER,
        "#18=DIRECTION('',(0.0,0.0,-1.0));",
        "#18=DIRECTION('',(0.0,0.001,-1.0));",
    );
    let text = edit(
        &text,
        "#66=CLOSED_SHELL('rcad:3',(#47,#56,#65));",
        "#66=CLOSED_SHELL('rcad:3',(#56,#47,#65));",
    );
    assert_eq!(
        refused(&text),
        ImportError::CurveOffSurface { edge: 22, face: 56 }
    );
}

// A circle both off its plane's height and tilted is off by the sum of the
// two, whichever side of the plane its centre is on. Each part is under the
// tolerance, so only the sum can be refused. The tilt is over half the
// tolerance, so the height that brings the sum to a given value is computed
// without rounding, and so is the sum.
#[test]
fn a_tilted_circle_either_side_of_its_plane_is_off_by_height_and_tilt_together() {
    let axis = Vector3::new(0.0, 0.6 * T, -1.0);
    let x = Vector3::new(1.0, 0.0, 0.0);
    let origin = Point3::new(0.0, 0.0, 0.0);
    let circle = Frame::new(origin, axis, x, Tolerance::default()).unwrap();
    // The radius is 1.
    let tilt = circle.z_axis().y;
    let tilted = edit(
        CYLINDER,
        "#18=DIRECTION('',(0.0,0.0,-1.0));",
        &format!("#18=DIRECTION('',(0.0,{},-1.0));", real(axis.y)),
    );
    for (gap, ok) in [(T.next_down(), true), (T, false), (T.next_up(), false)] {
        let height = gap - tilt;
        assert_eq!(height + tilt, gap);
        for z in [height, -height] {
            let text = edit(
                &tilted,
                "#51=CARTESIAN_POINT('',(0.0,0.0,0.0));",
                &format!("#51=CARTESIAN_POINT('',(0.0,0.0,{}));", real(z)),
            );
            if ok {
                accepted(&text);
            } else {
                assert_eq!(
                    refused(&text),
                    ImportError::CurveOffSurface { edge: 22, face: 56 },
                    "{gap} with the plane at {z}"
                );
            }
        }
    }
}

/// The cylinder with its radius changed by `gap`, and the side's loop
/// started at the seam if `seam_first`, so that the seam is checked against
/// the cylinder before the rims are.
fn cylinder_with_radius_off(gap: f64, seam_first: bool) -> String {
    let text = edit(
        CYLINDER,
        "#46=CYLINDRICAL_SURFACE('',#45,1.0);",
        &format!("#46=CYLINDRICAL_SURFACE('',#45,{});", real(1.0 + gap)),
    );
    if seam_first {
        edit(
            &text,
            "#40=EDGE_LOOP('rcad:2',(#23,#31,#38,#39));",
            "#40=EDGE_LOOP('rcad:2',(#31,#38,#39,#23));",
        )
    } else {
        text
    }
}

// A cylinder's radius is not a value the file holds bit for bit once a gap
// is added to it, so these cases are near the tolerance, not at it: 1 + gap
// rounds by up to 1.1e-16, a millionth of the tolerance. The rims are
// circles on the cylinder, the seam a line on it.
#[test]
fn curves_off_a_cylinder_by_under_the_tolerance_are_accepted_and_over_it_refused() {
    for (gap, ok) in [
        (0.99 * T, true),
        (1.01 * T, false),
        (-0.99 * T, true),
        (-1.01 * T, false),
    ] {
        for (seam_first, edge) in [(false, 22), (true, 30)] {
            let text = cylinder_with_radius_off(gap, seam_first);
            if ok {
                accepted(&text);
            } else {
                assert_eq!(
                    refused(&text),
                    ImportError::CurveOffSurface { edge, face: 47 },
                    "{gap}"
                );
            }
        }
    }
}

// Units.

#[test]
fn a_file_in_metres_is_unsupported_by_its_unit() {
    let text = edit(BOX, "SI_UNIT(.MILLI.,.METRE.)", "SI_UNIT($,.METRE.)");
    assert_eq!(
        refused(&text),
        ImportError::Unsupported {
            keyword: "LENGTH_UNIT NAMED_UNIT SI_UNIT".to_string(),
            instance: 10
        }
    );
}

#[test]
fn a_body_in_no_representation_has_no_unit_and_fails() {
    let text = edit(
        BOX,
        "#169=ADVANCED_BREP_SHAPE_REPRESENTATION('box',(#164,#168),#14);",
        "#169=ADVANCED_BREP_SHAPE_REPRESENTATION('box',(#168),#14);",
    );
    match refused(&text) {
        ImportError::Malformed { instance, .. } => assert_eq!(instance, 164),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_context_with_no_length_unit_fails() {
    let text = edit(
        BOX,
        "GLOBAL_UNIT_ASSIGNED_CONTEXT((#10,#11,#12))",
        "GLOBAL_UNIT_ASSIGNED_CONTEXT((#11,#12))",
    );
    match refused(&text) {
        ImportError::Malformed { instance, .. } => assert_eq!(instance, 14),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_refused_edge_curve_is_named_by_keyword_and_instance() {
    // The sheet squeezed until two of its sides are far under the tolerance.
    let squeezed = SHEET.replace(",1.0,0.0));", ",1.E-9,0.0));");
    match refused(&squeezed) {
        ImportError::Geometry {
            keyword,
            instance,
            error: GeometryError::ExtentBelowTolerance { .. },
        } => assert_eq!((keyword.as_str(), instance), ("LINE", 30)),
        other => panic!("{other:?}"),
    }
}

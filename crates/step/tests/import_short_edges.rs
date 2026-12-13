//! A line edge too short for the import tolerance. Import works out each
//! p-curve from `geometry`'s own shapes, and builds each edge's curve with
//! the edge's domain first, so a line too short for the tolerance is refused
//! there, and the error names the line's own entity.
//!
//! The import tolerance is 1e-4 mm and the kernel's 1e-5 mm, so a block
//! 5e-5 mm thick is a valid body that exports but does not read back at the
//! default tolerance (docs/enhancements.md, "Short edges the exporter writes
//! and import refuses"). At the kernel's tolerance it reads.

use geometry::{Frame, Point3, Vector3};
use numeric::Tolerance;
use step::{ExportOptions, ImportError, ImportOptions, ProductSpec, export_body, import_body};
use topology::IdSource;

fn kernel() -> Tolerance {
    Tolerance::default()
}

fn options() -> ExportOptions {
    ExportOptions {
        product: ProductSpec {
            id: "thin".to_string(),
            name: "thin".to_string(),
            description: String::new(),
        },
        description: String::new(),
        file_name: "thin.stp".to_string(),
        time_stamp: "2026-01-02T03:04:05".to_string(),
        length_uncertainty_mm: 1e-5,
    }
}

/// A block 1 by 1 by `thickness` mm at the origin, written to STEP.
fn thin_block(thickness: f64) -> String {
    let world = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        kernel(),
    )
    .unwrap();
    let block = test_bodies::block([1.0, 1.0, thickness], &world, kernel()).unwrap();
    export_body(&block.body, &options()).unwrap()
}

fn import_at(text: &str, tolerance: Tolerance) -> Result<step::ImportedBody, ImportError> {
    let file = step::read(text.as_bytes()).expect("the test file reads");
    import_body(&file, &ImportOptions { tolerance }, IdSource::new())
}

#[test]
fn a_line_shorter_than_the_tolerance_is_refused_by_its_own_name() {
    let text = thin_block(5e-5);
    match import_at(&text, ImportOptions::default().tolerance) {
        Err(ImportError::Geometry {
            keyword, instance, ..
        }) => {
            assert_eq!(keyword, "LINE");
            assert!(
                text.contains(&format!("#{instance}=LINE(")),
                "#{instance} is not a LINE in the file"
            );
        }
        Err(other) => panic!("expected the line to be refused, got {other:?}"),
        Ok(_) => panic!("expected the line to be refused, and it was read"),
    }
}

#[test]
fn the_same_block_reads_at_the_kernels_tolerance() {
    let text = thin_block(5e-5);
    let imported = import_at(&text, kernel()).unwrap();
    assert_eq!(imported.body.validate(kernel()), Ok(()));
}

#[test]
fn a_line_well_over_the_tolerance_reads_at_the_default() {
    let text = thin_block(2e-4);
    let imported = import_at(&text, ImportOptions::default().tolerance).unwrap();
    assert_eq!(imported.body.validate(imported.tolerance), Ok(()));
}

//! Task T3: building the import and export options from outside the crate.
//!
//! `ImportOptions` and `ExportOptions` are `#[non_exhaustive]`, so a caller
//! cannot write them as struct literals. It starts from
//! `ImportOptions::default()` or `ExportOptions::new` and changes what it
//! needs with the `with_` setters. Each setter changes its own field and no
//! other, and the fields stay readable.

#[path = "../../topology/examples/shared/bodies.rs"]
mod bodies;
#[path = "../examples/shared/corpus.rs"]
mod corpus;

use numeric::Tolerance;
use step::{
    ExportOptions, IMPORT_LINEAR_TOLERANCE_MM, ImportOptions, ProductSpec, export_body, import_body,
};
use topology::IdSource;

fn product(name: &str) -> ProductSpec {
    ProductSpec {
        id: name.to_string(),
        name: name.to_string(),
        description: String::new(),
    }
}

#[test]
fn the_default_import_options_are_the_import_tolerance_and_the_kernels_angle() {
    let options = ImportOptions::default();
    assert_eq!(options.tolerance.linear(), IMPORT_LINEAR_TOLERANCE_MM);
    assert_eq!(options.tolerance.angular(), Tolerance::default().angular());
}

#[test]
fn with_tolerance_sets_the_import_tolerance() {
    let tolerance = Tolerance::new(1e-3, 1e-9).unwrap();
    let options = ImportOptions::default().with_tolerance(tolerance);
    assert_eq!(options.tolerance, tolerance);
    // The last call wins.
    let again = options.with_tolerance(Tolerance::default());
    assert_eq!(again.tolerance, Tolerance::default());
}

// Options built with the setter import as the tolerance they name.
#[test]
fn an_import_uses_the_tolerance_set_on_its_options() {
    let text = include_str!("golden/box.stp");
    let file = step::read(text.as_bytes()).unwrap();
    let tolerance = Tolerance::new(2e-4, Tolerance::default().angular()).unwrap();
    let options = ImportOptions::default().with_tolerance(tolerance);
    let import = import_body(&file, &options, IdSource::new()).unwrap();
    assert_eq!(import.tolerance, tolerance);
}

#[test]
fn new_export_options_have_no_descriptions_and_the_kernels_uncertainty() {
    let options = ExportOptions::new(product("p"), "2026-01-02T03:04:05");
    assert_eq!(options.product, product("p"));
    assert_eq!(options.time_stamp, "2026-01-02T03:04:05");
    assert_eq!(options.description, "");
    assert_eq!(options.file_name, "");
    assert_eq!(options.length_uncertainty_mm, Tolerance::default().linear());
}

/// Every field of the options, to compare two of them field by field.
type Fields = (ProductSpec, String, String, String, u64);

fn fields(options: &ExportOptions) -> Fields {
    (
        options.product.clone(),
        options.description.clone(),
        options.file_name.clone(),
        options.time_stamp.clone(),
        options.length_uncertainty_mm.to_bits(),
    )
}

#[test]
fn each_export_setter_sets_its_own_field_only() {
    let base = ExportOptions::new(product("p"), "2026-01-02T03:04:05");
    let (p, description, file_name, time_stamp, uncertainty) = fields(&base);

    let described = base.clone().with_description("a part");
    assert_eq!(
        fields(&described),
        (
            p.clone(),
            "a part".to_string(),
            file_name.clone(),
            time_stamp.clone(),
            uncertainty
        )
    );

    let named = base.clone().with_file_name("p.stp");
    assert_eq!(
        fields(&named),
        (
            p.clone(),
            description.clone(),
            "p.stp".to_string(),
            time_stamp.clone(),
            uncertainty
        )
    );

    let loose = base.clone().with_length_uncertainty_mm(1e-4);
    assert_eq!(
        fields(&loose),
        (p, description, file_name, time_stamp, 1e-4_f64.to_bits())
    );
}

// The setters do not check their values: export does, as it always has.
#[test]
fn a_bad_uncertainty_set_on_the_options_is_refused_by_export() {
    let body = bodies::ALL[0].1().unwrap();
    for bad in [0.0, -1e-5, f64::NAN, f64::INFINITY] {
        let options =
            ExportOptions::new(product("p"), "2026-01-02T03:04:05").with_length_uncertainty_mm(bad);
        assert!(
            matches!(
                export_body(&body, &options),
                Err(step::ExportError::Step(
                    step::StepError::InvalidUncertainty { .. }
                ))
            ),
            "{bad}"
        );
    }
}

// The corpus options are built with the setters, and give the golden files.
#[test]
fn options_built_with_the_setters_write_the_golden_box() {
    let (name, build) = bodies::ALL
        .iter()
        .find(|(name, _)| *name == "box")
        .expect("the corpus has a box");
    let written = export_body(&build().unwrap(), &corpus::options(name)).unwrap();
    assert_eq!(written, include_str!("golden/box.stp"));
}

#[test]
fn with_use_file_uncertainty_sets_the_flag_and_nothing_else() {
    let off = ImportOptions::default();
    assert!(!off.use_file_uncertainty);
    let on = off.with_use_file_uncertainty(true);
    assert!(on.use_file_uncertainty);
    assert_eq!(on.tolerance, off.tolerance);
    assert_eq!(on.with_use_file_uncertainty(false), off);
    // The two setters, in either order, give the same options.
    let t = Tolerance::new(2e-4, 1e-9).unwrap();
    assert_eq!(
        off.with_tolerance(t).with_use_file_uncertainty(true),
        off.with_use_file_uncertainty(true).with_tolerance(t)
    );
}

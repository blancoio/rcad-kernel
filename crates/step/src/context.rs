use crate::StepError;
use crate::value::{InstanceId, Value};
use crate::writer::{Header, Part21Writer};

/// The schema name used in `FILE_SCHEMA`.
pub const AP242_SCHEMA_NAME: &str = "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF";

/// The object identifier that follows the schema name. It names the long-form
/// schema of ISO 10303-442 Edition 4, and was taken from the schema
/// source published by ISO at
/// `https://standards.iso.org/iso/ts/10303/-442/ed-7/tech/express/mim_lf.exp`.
/// The project owner chose to write it in full so readers can tell editions
/// apart.
pub const AP242_ED4_OBJECT_ID: &str = "{ 1 0 10303 442 7 1 4 }";

/// The schema name and Edition 4 identifier, as one `FILE_SCHEMA` string.
pub const AP242_FILE_SCHEMA: &str =
    "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 7 1 4 }";

/// The year written in `APPLICATION_PROTOCOL_DEFINITION`.
///
/// Unverified: public sources do not state which year AP242 files should
/// carry here, so 2014 is a best guess. Check it against a real consumer
/// before relying on it.
pub const AP242_APPLICATION_PROTOCOL_YEAR: i64 = 2014;

const APPLICATION: &str = "ap242_managed_model_based_3d_engineering";

/// The product the file describes.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductSpec {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// Ids that later shape instances need to refer to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextIds {
    pub product_definition: InstanceId,
    pub product_definition_shape: InstanceId,
    pub length_unit: InstanceId,
    pub representation_context: InstanceId,
}

/// The largest of `tolerances_mm`, for use as the context's uncertainty.
///
/// The largest is taken because the context's single value must cover the
/// loosest geometry in the file. An empty input gives `NoTolerances`; a value
/// that is not finite or not above zero gives `InvalidUncertainty`.
pub fn context_uncertainty(tolerances_mm: impl IntoIterator<Item = f64>) -> Result<f64, StepError> {
    let mut largest: Option<f64> = None;
    for t in tolerances_mm {
        if !(t.is_finite() && t > 0.0) {
            return Err(StepError::InvalidUncertainty { value: t });
        }
        largest = Some(largest.map_or(t, |m| m.max(t)));
    }
    largest.ok_or(StepError::NoTolerances)
}

fn reference(id: InstanceId) -> Value {
    Value::Reference(id)
}

fn enumeration(name: &str) -> Value {
    Value::Enumeration(name.to_string())
}

/// Starts an AP242 file: the header, the product structure and the
/// millimetre, radian and steradian units with a 3D representation context.
/// Shapes are left for the caller to add to the returned writer.
pub fn write_ap242_header_and_context(
    header: Header,
    product: &ProductSpec,
    length_uncertainty_mm: f64,
) -> Result<(Part21Writer, ContextIds), StepError> {
    if !(length_uncertainty_mm.is_finite() && length_uncertainty_mm > 0.0) {
        return Err(StepError::InvalidUncertainty {
            value: length_uncertainty_mm,
        });
    }
    let mut w = Part21Writer::new(header)?;
    let app = w.add("APPLICATION_CONTEXT", &[Value::string(APPLICATION)])?;
    w.add(
        "APPLICATION_PROTOCOL_DEFINITION",
        &[
            Value::string("international standard"),
            Value::string(APPLICATION),
            Value::Integer(AP242_APPLICATION_PROTOCOL_YEAR),
            reference(app),
        ],
    )?;
    let pc = w.add(
        "PRODUCT_CONTEXT",
        &[
            Value::string(""),
            reference(app),
            Value::string("mechanical"),
        ],
    )?;
    let prod = w.add(
        "PRODUCT",
        &[
            Value::string(product.id.as_str()),
            Value::string(product.name.as_str()),
            Value::string(product.description.as_str()),
            Value::List(vec![reference(pc)]),
        ],
    )?;
    w.add(
        "PRODUCT_RELATED_PRODUCT_CATEGORY",
        &[
            Value::string("part"),
            Value::string(""),
            Value::List(vec![reference(prod)]),
        ],
    )?;
    let formation = w.add(
        "PRODUCT_DEFINITION_FORMATION",
        &[Value::string("1"), Value::string(""), reference(prod)],
    )?;
    let pdc = w.add(
        "PRODUCT_DEFINITION_CONTEXT",
        &[
            Value::string("part definition"),
            reference(app),
            Value::string("design"),
        ],
    )?;
    let product_definition = w.add(
        "PRODUCT_DEFINITION",
        &[
            Value::string("design"),
            Value::string(""),
            reference(formation),
            reference(pdc),
        ],
    )?;
    let product_definition_shape = w.add(
        "PRODUCT_DEFINITION_SHAPE",
        &[
            Value::string(""),
            Value::string(""),
            reference(product_definition),
        ],
    )?;
    let none: &[Value] = &[];
    let derived: &[Value] = &[Value::Derived];
    let length_unit = w.add_complex(&[
        ("LENGTH_UNIT", none),
        ("NAMED_UNIT", derived),
        ("SI_UNIT", &[enumeration("MILLI"), enumeration("METRE")]),
    ])?;
    let angle_unit = w.add_complex(&[
        ("NAMED_UNIT", derived),
        ("PLANE_ANGLE_UNIT", none),
        ("SI_UNIT", &[Value::Unset, enumeration("RADIAN")]),
    ])?;
    let solid_angle_unit = w.add_complex(&[
        ("NAMED_UNIT", derived),
        ("SI_UNIT", &[Value::Unset, enumeration("STERADIAN")]),
        ("SOLID_ANGLE_UNIT", none),
    ])?;
    let uncertainty = w.add(
        "UNCERTAINTY_MEASURE_WITH_UNIT",
        &[
            Value::typed("LENGTH_MEASURE", Value::Real(length_uncertainty_mm)),
            reference(length_unit),
            Value::string("distance_accuracy_value"),
            Value::string("confusion accuracy"),
        ],
    )?;
    let representation_context = w.add_complex(&[
        ("GEOMETRIC_REPRESENTATION_CONTEXT", &[Value::Integer(3)]),
        (
            "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT",
            &[Value::List(vec![reference(uncertainty)])],
        ),
        (
            "GLOBAL_UNIT_ASSIGNED_CONTEXT",
            &[Value::List(vec![
                reference(length_unit),
                reference(angle_unit),
                reference(solid_angle_unit),
            ])],
        ),
        (
            "REPRESENTATION_CONTEXT",
            &[Value::string(""), Value::string("3D")],
        ),
    ])?;
    Ok((
        w,
        ContextIds {
            product_definition,
            product_definition_shape,
            length_unit,
            representation_context,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLDEN: &str = "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('rcad golden'),'2;1');
FILE_NAME('golden.stp','2026-01-02T03:04:05',(''),(''),'','','');
FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 7 1 4 }'));
ENDSEC;
DATA;
#1=APPLICATION_CONTEXT('ap242_managed_model_based_3d_engineering');
#2=APPLICATION_PROTOCOL_DEFINITION('international standard','ap242_managed_model_based_3d_engineering',2014,#1);
#3=PRODUCT_CONTEXT('',#1,'mechanical');
#4=PRODUCT('P1','Part','',(#3));
#5=PRODUCT_RELATED_PRODUCT_CATEGORY('part','',(#4));
#6=PRODUCT_DEFINITION_FORMATION('1','',#4);
#7=PRODUCT_DEFINITION_CONTEXT('part definition',#1,'design');
#8=PRODUCT_DEFINITION('design','',#6,#7);
#9=PRODUCT_DEFINITION_SHAPE('','',#8);
#10=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));
#11=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));
#12=(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT());
#13=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-5),#10,'distance_accuracy_value','confusion accuracy');
#14=(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#13)) GLOBAL_UNIT_ASSIGNED_CONTEXT((#10,#11,#12)) REPRESENTATION_CONTEXT('','3D'));
ENDSEC;
END-ISO-10303-21;
";

    #[test]
    fn golden() {
        let product = ProductSpec {
            id: "P1".into(),
            name: "Part".into(),
            description: String::new(),
        };
        let header = Header::ap242("rcad golden", "golden.stp", "2026-01-02T03:04:05");
        let (w, ids) = write_ap242_header_and_context(header, &product, 1e-5).unwrap();
        assert_eq!(ids.product_definition.get(), 8);
        assert_eq!(ids.product_definition_shape.get(), 9);
        assert_eq!(ids.length_unit.get(), 10);
        assert_eq!(ids.representation_context.get(), 14);
        assert_eq!(w.next_id().get(), 15);
        assert_eq!(w.finish(), GOLDEN);
    }

    #[test]
    fn largest_tolerance() {
        assert_eq!(context_uncertainty([1.0, 3.0, 2.0]), Ok(3.0));
        assert_eq!(context_uncertainty([]), Err(StepError::NoTolerances));
        assert!(context_uncertainty([1.0, 0.0]).is_err());
    }
}

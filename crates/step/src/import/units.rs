//! The length and plane angle units of the representation that holds the
//! body. Lengths are scaled to millimetres once, as they are read.

use super::file::{Inst, instance, simple};
use crate::{ImportError, Part21File, RawInstance, Value};
use std::collections::HashSet;

/// What a value in a file's unit is multiplied and divided by. At least one
/// of the two is 1, so a power of ten is applied exactly and the result
/// rounds once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scale {
    multiply: f64,
    divide: f64,
}

impl Scale {
    fn power_of_ten(exponent: i32) -> Scale {
        let power = 10_f64.powi(exponent.abs());
        if exponent >= 0 {
            Scale {
                multiply: power,
                divide: 1.0,
            }
        } else {
            Scale {
                multiply: 1.0,
                divide: power,
            }
        }
    }

    /// `x` in the kernel's unit. May overflow: the caller checks.
    pub fn apply(self, x: f64) -> f64 {
        x * self.multiply / self.divide
    }
}

/// The units a body's representation gives its measures in. Two contexts
/// must agree on both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Units {
    /// To millimetres.
    pub length: Scale,
    /// To radians, if the context lists a plane angle unit. No entity the
    /// importer reads holds an angle yet, so it is checked and kept, not used.
    angle: Option<Scale>,
}

/// The power of ten of each SI prefix.
const PREFIXES: [(&str, i32); 16] = [
    ("EXA", 18),
    ("PETA", 15),
    ("TERA", 12),
    ("GIGA", 9),
    ("HECTO", 2),
    ("MEGA", 6),
    ("KILO", 3),
    ("DECA", 1),
    ("DECI", -1),
    ("CENTI", -2),
    ("MILLI", -3),
    ("MICRO", -6),
    ("NANO", -9),
    ("PICO", -12),
    ("FEMTO", -15),
    ("ATTO", -18),
];

/// Which measure a unit is for.
#[derive(Clone, Copy)]
struct Kind {
    /// The part that says what the unit measures.
    part: &'static str,
    /// The SI unit's name.
    name: &'static str,
    /// The power of ten from the SI unit to the kernel's: metre to
    /// millimetre is 3, radian to radian 0.
    shift: i32,
    /// The entity that holds a conversion factor, and the typed number in it.
    with_unit: &'static str,
    measure: &'static str,
}

const LENGTH: Kind = Kind {
    part: "LENGTH_UNIT",
    name: "METRE",
    shift: 3,
    with_unit: "LENGTH_MEASURE_WITH_UNIT",
    measure: "LENGTH_MEASURE",
};

// The measure's name is the entity's without `_WITH_UNIT`, as the length's
// is; it is inferred, not taken from a file.
const ANGLE: Kind = Kind {
    part: "PLANE_ANGLE_UNIT",
    name: "RADIAN",
    shift: 0,
    with_unit: "PLANE_ANGLE_MEASURE_WITH_UNIT",
    measure: "PLANE_ANGLE_MEASURE",
};

fn has_part(raw: &RawInstance, keyword: &str) -> bool {
    raw.parts.iter().any(|p| p.keyword == keyword)
}

fn names(raw: &RawInstance) -> String {
    raw.parts
        .iter()
        .map(|p| p.keyword.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn unsupported(raw: &RawInstance) -> ImportError {
    ImportError::Unsupported {
        keyword: names(raw),
        instance: raw.id.get(),
    }
}

fn malformed(raw: &RawInstance, detail: &str) -> ImportError {
    ImportError::Malformed {
        keyword: names(raw),
        instance: raw.id.get(),
        detail: detail.to_string(),
    }
}

/// The units of the representation that holds `root`. Several
/// representations may hold it; their contexts must agree.
pub(crate) fn read_units(file: &Part21File, root: &Inst<'_>) -> Result<Units, ImportError> {
    let holds_root = |params: &[Value]| match params {
        [_, Value::List(items), Value::Reference(_)] => items
            .iter()
            .any(|v| matches!(v, Value::Reference(id) if id.get() == root.id)),
        _ => false,
    };
    let mut found: Option<Units> = None;
    let mut first_context = None;
    let mut seen = HashSet::new();
    let mut any = false;
    for raw in &file.instances {
        let [only] = raw.parts.as_slice() else {
            continue;
        };
        if raw.complex || !holds_root(&only.params) {
            continue;
        }
        any = true;
        let representation = simple(raw)?;
        let context_id = representation.reference(2)?;
        first_context.get_or_insert(context_id);
        // The same context gives the same units.
        if !seen.insert(context_id.get()) {
            continue;
        }
        let context = file
            .instance(context_id.get())
            .ok_or_else(|| representation.malformed("its context is not in the file"))?;
        let Some(part) = context
            .parts
            .iter()
            .find(|p| p.keyword == "GLOBAL_UNIT_ASSIGNED_CONTEXT")
        else {
            continue;
        };
        let units = context_units(file, context, &part.params)?;
        match found {
            Some(earlier) if earlier != units => {
                return Err(root.malformed("is in representations with different units"));
            }
            _ => found = Some(units),
        }
    }
    if !any {
        return Err(root.malformed("is in no representation, so its length unit is unknown"));
    }
    found.ok_or_else(|| {
        let context = first_context.map_or(0, |c| c.get());
        no_length_unit(context, "gives no length unit")
    })
}

fn no_length_unit(context: u32, detail: &str) -> ImportError {
    ImportError::Malformed {
        keyword: "GLOBAL_UNIT_ASSIGNED_CONTEXT".to_string(),
        instance: context,
        detail: detail.to_string(),
    }
}

fn context_units(
    file: &Part21File,
    context: &RawInstance,
    params: &[Value],
) -> Result<Units, ImportError> {
    let id = context.id.get();
    let [Value::List(listed)] = params else {
        return Err(no_length_unit(id, "does not give a list of units"));
    };
    let mut length = None;
    let mut angle = None;
    let (mut lengths, mut angles) = (0_usize, 0_usize);
    for unit in listed {
        let raw = match unit {
            Value::Reference(unit) => file.instance(unit.get()),
            _ => None,
        }
        .ok_or_else(|| no_length_unit(id, "lists a unit that is not an instance"))?;
        if has_part(raw, LENGTH.part) {
            lengths += 1;
            length = Some(raw);
        }
        if has_part(raw, ANGLE.part) {
            angles += 1;
            angle = Some(raw);
        }
    }
    let length = match (lengths, length) {
        (1, Some(raw)) => raw,
        (0, _) => return Err(no_length_unit(id, "gives no length unit")),
        _ => return Err(no_length_unit(id, "gives several length units")),
    };
    if angles > 1 {
        return Err(no_length_unit(id, "gives several plane angle units"));
    }
    let length = unit_scale(file, length, LENGTH)?;
    let angle = angle.map(|raw| unit_scale(file, raw, ANGLE)).transpose()?;
    Ok(Units { length, angle })
}

/// The scale of one unit: an SI unit with or without a prefix, or a unit
/// converted from one.
fn unit_scale(file: &Part21File, raw: &RawInstance, kind: Kind) -> Result<Scale, ImportError> {
    match (
        has_part(raw, "SI_UNIT"),
        has_part(raw, "CONVERSION_BASED_UNIT"),
    ) {
        (true, false) => si_scale(raw, kind),
        (false, true) => converted_scale(file, raw, kind),
        _ => Err(unsupported(raw)),
    }
}

fn si_scale(raw: &RawInstance, kind: Kind) -> Result<Scale, ImportError> {
    let part = raw.parts.iter().find(|p| p.keyword == "SI_UNIT");
    let (prefix, name) = match part.map(|p| p.params.as_slice()) {
        Some(
            [
                prefix @ (Value::Unset | Value::Enumeration(_)),
                Value::Enumeration(name),
            ],
        ) => (prefix, name),
        _ => return Err(malformed(raw, "has no prefix and name")),
    };
    if name != kind.name {
        return Err(malformed(raw, "is not a unit of this measure"));
    }
    let power = match prefix {
        Value::Enumeration(p) => PREFIXES
            .iter()
            .find(|(known, _)| known == p)
            .map(|(_, power)| *power)
            .ok_or_else(|| unsupported(raw))?,
        _ => 0,
    };
    Ok(Scale::power_of_ten(power + kind.shift))
}

fn converted_scale(file: &Part21File, raw: &RawInstance, kind: Kind) -> Result<Scale, ImportError> {
    let part = raw
        .parts
        .iter()
        .find(|p| p.keyword == "CONVERSION_BASED_UNIT");
    let measure = match part.map(|p| p.params.as_slice()) {
        Some([Value::String(_), Value::Reference(measure)]) => *measure,
        _ => return Err(malformed(raw, "has no name and conversion")),
    };
    let factor = instance(file, measure)?
        .one_of(&[kind.with_unit])?
        .arity(2)?;
    let x = factor.measure(0, kind.measure)?;
    let base = file
        .instance(factor.reference(1)?.get())
        .ok_or_else(|| factor.malformed("its unit is not in the file"))?;
    if !(has_part(base, kind.part)
        && has_part(base, "SI_UNIT")
        && !has_part(base, "CONVERSION_BASED_UNIT"))
    {
        return Err(unsupported(base));
    }
    let scale = Scale {
        multiply: si_scale(base, kind)?.apply(x),
        divide: 1.0,
    };
    if scale.multiply.is_finite() && scale.multiply > 0.0 {
        Ok(scale)
    } else {
        Err(factor.malformed("conversion factor is not above zero and finite"))
    }
}

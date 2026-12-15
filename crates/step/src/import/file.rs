//! Typed access to the instances of a [`Part21File`]: an instance's keyword,
//! and its parameters as the kinds an entity's schema says they are. Every
//! failure names the instance.

use super::units::Scale;
use crate::{ImportError, InstanceId, Part21File, RawInstance, Value};
use geometry::{Point3, Vector3};

/// A simple instance of the file.
#[derive(Clone, Copy)]
pub(crate) struct Inst<'a> {
    pub keyword: &'a str,
    pub id: u32,
    params: &'a [Value],
}

/// The instance numbered `id`, which must be simple.
pub(crate) fn instance(file: &Part21File, id: InstanceId) -> Result<Inst<'_>, ImportError> {
    // The reader refuses a dangling reference, so this is only for a file
    // built some other way.
    let raw = file
        .instance(id.get())
        .ok_or_else(|| ImportError::Malformed {
            keyword: String::new(),
            instance: id.get(),
            detail: "no such instance".to_string(),
        })?;
    simple(raw)
}

/// The parts of `raw`, simple or complex, each as an instance of its own
/// keyword.
pub(crate) fn parts(raw: &RawInstance) -> Vec<Inst<'_>> {
    raw.parts
        .iter()
        .map(|part| Inst {
            keyword: &part.keyword,
            id: raw.id.get(),
            params: &part.params,
        })
        .collect()
}

/// `raw` as a simple instance, or unsupported if it is complex.
pub(crate) fn simple(raw: &RawInstance) -> Result<Inst<'_>, ImportError> {
    match (raw.complex, raw.parts.as_slice()) {
        (false, [only]) => Ok(Inst {
            keyword: &only.keyword,
            id: raw.id.get(),
            params: &only.params,
        }),
        _ => Err(ImportError::Unsupported {
            keyword: raw
                .parts
                .iter()
                .map(|p| p.keyword.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            instance: raw.id.get(),
        }),
    }
}

impl<'a> Inst<'a> {
    pub fn malformed(&self, detail: impl Into<String>) -> ImportError {
        ImportError::Malformed {
            keyword: self.keyword.to_string(),
            instance: self.id,
            detail: detail.into(),
        }
    }

    pub fn unsupported(&self) -> ImportError {
        ImportError::Unsupported {
            keyword: self.keyword.to_string(),
            instance: self.id,
        }
    }

    /// Fails as unsupported unless the keyword is one of `allowed`.
    pub fn one_of(self, allowed: &[&str]) -> Result<Self, ImportError> {
        if allowed.contains(&self.keyword) {
            Ok(self)
        } else {
            Err(self.unsupported())
        }
    }

    /// Fails unless there are exactly `n` parameters.
    pub fn arity(self, n: usize) -> Result<Self, ImportError> {
        if self.params.len() == n {
            Ok(self)
        } else {
            Err(self.malformed(format!("has {} parameters, not {n}", self.params.len())))
        }
    }

    fn param(&self, i: usize) -> Result<&'a Value, ImportError> {
        self.params
            .get(i)
            .ok_or_else(|| self.malformed(format!("has no parameter {}", i + 1)))
    }

    pub fn string(&self, i: usize) -> Result<&'a str, ImportError> {
        match self.param(i)? {
            Value::String(s) => Ok(s),
            _ => Err(self.malformed(format!("parameter {} is not a string", i + 1))),
        }
    }

    pub fn reference(&self, i: usize) -> Result<InstanceId, ImportError> {
        as_reference(self.param(i)?)
            .ok_or_else(|| self.malformed(format!("parameter {} is not a reference", i + 1)))
    }

    /// A reference, or `None` for `$`, for a parameter the schema makes
    /// optional.
    pub fn optional_reference(&self, i: usize) -> Result<Option<InstanceId>, ImportError> {
        match self.param(i)? {
            Value::Unset => Ok(None),
            _ => self.reference(i).map(Some),
        }
    }

    pub fn references(&self, i: usize) -> Result<Vec<InstanceId>, ImportError> {
        let not = || self.malformed(format!("parameter {} is not a list of references", i + 1));
        match self.param(i)? {
            Value::List(items) => items
                .iter()
                .map(|v| as_reference(v).ok_or_else(not))
                .collect(),
            _ => Err(not()),
        }
    }

    pub fn real(&self, i: usize) -> Result<f64, ImportError> {
        as_real(self.param(i)?)
            .ok_or_else(|| self.malformed(format!("parameter {} is not a number", i + 1)))
    }

    pub fn integer(&self, i: usize) -> Result<i64, ImportError> {
        match self.param(i)? {
            Value::Integer(n) => Ok(*n),
            _ => Err(self.malformed(format!("parameter {} is not an integer", i + 1))),
        }
    }

    pub fn integers(&self, i: usize) -> Result<Vec<i64>, ImportError> {
        let not = || self.malformed(format!("parameter {} is not a list of integers", i + 1));
        match self.param(i)? {
            Value::List(items) => items
                .iter()
                .map(|v| match v {
                    Value::Integer(n) => Ok(*n),
                    _ => Err(not()),
                })
                .collect(),
            _ => Err(not()),
        }
    }

    /// A list of numbers.
    pub fn reals(&self, i: usize) -> Result<Vec<f64>, ImportError> {
        let not = || self.malformed(format!("parameter {} is not a list of numbers", i + 1));
        match self.param(i)? {
            Value::List(items) => items.iter().map(|v| as_real(v).ok_or_else(not)).collect(),
            _ => Err(not()),
        }
    }

    /// A number written as `keyword(number)`.
    pub fn measure(&self, i: usize, keyword: &str) -> Result<f64, ImportError> {
        match self.param(i)? {
            Value::Typed { keyword: k, value } if k == keyword => as_real(value),
            _ => None,
        }
        .ok_or_else(|| self.malformed(format!("parameter {} is not a {keyword}", i + 1)))
    }

    /// A length in the file's unit, in millimetres.
    pub fn length(&self, i: usize, unit: Scale) -> Result<f64, ImportError> {
        self.scaled(unit, self.real(i)?)
    }

    fn scaled(&self, unit: Scale, x: f64) -> Result<f64, ImportError> {
        let mm = unit.apply(x);
        if mm.is_finite() {
            Ok(mm)
        } else {
            Err(self.malformed("is a length that overflows in millimetres"))
        }
    }

    pub fn boolean(&self, i: usize) -> Result<bool, ImportError> {
        match self.param(i)? {
            Value::Enumeration(e) if e == "T" => Ok(true),
            Value::Enumeration(e) if e == "F" => Ok(false),
            _ => Err(self.malformed(format!("parameter {} is not .T. or .F.", i + 1))),
        }
    }

    /// Three numbers in a list.
    pub fn triple(&self, i: usize) -> Result<[f64; 3], ImportError> {
        let not = || self.malformed(format!("parameter {} is not three numbers", i + 1));
        match self.param(i)? {
            Value::List(items) => match items.as_slice() {
                [x, y, z] => Ok([
                    as_real(x).ok_or_else(not)?,
                    as_real(y).ok_or_else(not)?,
                    as_real(z).ok_or_else(not)?,
                ]),
                _ => Err(not()),
            },
            _ => Err(not()),
        }
    }
}

fn as_reference(v: &Value) -> Option<InstanceId> {
    match v {
        Value::Reference(id) => Some(*id),
        _ => None,
    }
}

/// A number. Part 21 writes an integer where a real is meant without a
/// decimal point, and some writers do.
fn as_real(v: &Value) -> Option<f64> {
    match v {
        Value::Real(x) => Some(*x),
        // Exact up to 2^53, and rounded like any decimal above it.
        Value::Integer(n) => Some(*n as f64),
        _ => None,
    }
}

/// A `CARTESIAN_POINT` in three dimensions, in millimetres.
pub(crate) fn point(file: &Part21File, id: InstanceId, unit: Scale) -> Result<Point3, ImportError> {
    let p = instance(file, id)?.one_of(&["CARTESIAN_POINT"])?.arity(2)?;
    let [x, y, z] = p.triple(1)?;
    Ok(Point3::new(
        p.scaled(unit, x)?,
        p.scaled(unit, y)?,
        p.scaled(unit, z)?,
    ))
}

/// A `DIRECTION` in three dimensions, not yet normalized.
pub(crate) fn direction(file: &Part21File, id: InstanceId) -> Result<Vector3, ImportError> {
    let d = instance(file, id)?.one_of(&["DIRECTION"])?.arity(2)?;
    let [x, y, z] = d.triple(1)?;
    Ok(Vector3::new(x, y, z))
}

/// An entity's name as a stable ID: `rcad:` and a number above zero in
/// decimal digits, or `None` for any other name.
pub(crate) fn stable_number(name: &str) -> Option<u64> {
    let digits = name.strip_prefix("rcad:")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&n| n > 0)
}

/// The number of an instance in a file, as in `#12`.
///
/// Only a writer hands these out, so the first one is 1 and a value from one
/// writer is checked against that writer's own count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InstanceId(u32);

impl InstanceId {
    pub(crate) fn new(n: u32) -> Self {
        Self(n)
    }

    /// The number after the `#`.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// A parameter of an instance.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Integer(i64),
    Real(f64),
    String(String),
    /// An enumeration name, written without the dots.
    Enumeration(String),
    Reference(InstanceId),
    List(Vec<Value>),
    /// Written `$`: no value given.
    Unset,
    /// Written `*`: the value is derived.
    Derived,
    /// Written `KEYWORD(value)`.
    Typed {
        keyword: String,
        value: Box<Value>,
    },
}

impl Value {
    /// A boolean, which Part 21 writes as the logical enumeration `.T.` or `.F.`.
    pub fn bool(b: bool) -> Value {
        Value::Enumeration(if b { "T" } else { "F" }.to_string())
    }

    pub fn string(s: impl Into<String>) -> Value {
        Value::String(s.into())
    }

    pub fn typed(keyword: impl Into<String>, v: Value) -> Value {
        Value::Typed {
            keyword: keyword.into(),
            value: Box::new(v),
        }
    }
}

//! A reader for Part 21 files that stops at untyped instances.
//!
//! The reader knows the syntax of the exchange structure and nothing of any
//! application protocol: a file becomes a header of entities and a list of
//! instances, each a keyword (or several, for a complex instance) with
//! parameters in the same [`Value`] the writer takes. Meaning is for the
//! importer to add.

mod error;
mod parse;
mod string;

pub use error::{ReadError, ReadErrorKind};

use crate::value::{InstanceId, Value};
use std::collections::HashMap;

/// A keyword with its parameters, as in `FILE_NAME(...)` or one part of a
/// complex instance.
#[derive(Debug, Clone, PartialEq)]
pub struct RawEntity {
    pub keyword: String,
    pub params: Vec<Value>,
}

/// One `#n=...;` of the DATA section.
#[derive(Debug, Clone, PartialEq)]
pub struct RawInstance {
    pub id: InstanceId,
    /// One entity for a simple instance; the parts in file order for a
    /// complex one.
    pub parts: Vec<RawEntity>,
    /// Written `#n=(A() B());`. A complex instance may have one part, so this
    /// is not the same as `parts.len() > 1`.
    pub complex: bool,
    /// Where the `#` is, counted from 1; the column counts bytes.
    pub line: usize,
    pub column: usize,
}

/// A Part 21 file read as far as its syntax goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Part21File {
    /// The header entities in file order, whatever their keywords.
    pub header: Vec<RawEntity>,
    /// The instances in file order. Numbers need not ascend.
    pub instances: Vec<RawInstance>,
    index: HashMap<u32, usize>,
}

impl Part21File {
    /// The instance numbered `n`, if the file defines one.
    pub fn instance(&self, n: u32) -> Option<&RawInstance> {
        self.index.get(&n).map(|&i| &self.instances[i])
    }

    /// The first header entity with this keyword.
    pub fn header_entity(&self, keyword: &str) -> Option<&RawEntity> {
        self.header.iter().find(|e| e.keyword == keyword)
    }
}

/// Bounds on what the reader will accept, so hostile input cannot use more
/// time or memory than a caller has agreed to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadLimits {
    /// The longest input in bytes. A file of exactly this length is read.
    pub max_input_bytes: usize,
    /// The most lists and typed values that may enclose a value, counting the
    /// value's own list or typed wrapper: the parameter list of an instance is not
    /// counted, so in `A((1))` the list `(1)` is at depth 1 and in `A(((1)))`
    /// the innermost list is at depth 2. A value past the limit is
    /// an error, one at it is not. A limit above 128 is lowered to 128: each
    /// level takes several kilobytes of stack in a debug build, so a hard
    /// cap keeps the parser inside a small thread stack whatever is passed.
    pub max_nesting_depth: usize,
}

impl Default for ReadLimits {
    fn default() -> Self {
        ReadLimits {
            max_input_bytes: 256 * 1024 * 1024,
            max_nesting_depth: 64,
        }
    }
}

/// Reads a Part 21 file with the default [`ReadLimits`].
pub fn read(input: &[u8]) -> Result<Part21File, ReadError> {
    read_with_limits(input, &ReadLimits::default())
}

/// Reads a Part 21 file. Any failure, malformed input included, is a
/// [`ReadError`] with a line and column; this does not panic.
pub fn read_with_limits(input: &[u8], limits: &ReadLimits) -> Result<Part21File, ReadError> {
    if input.len() > limits.max_input_bytes {
        return Err(error::Fail::at(
            0,
            ReadErrorKind::InputTooLarge {
                len: input.len(),
                limit: limits.max_input_bytes,
            },
        )
        .locate(input));
    }
    parse::Parser::new(input, limits.max_nesting_depth)
        .file()
        .map_err(|f| f.locate(input))
}

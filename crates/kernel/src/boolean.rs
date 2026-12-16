//! The types of a boolean operation. STUB: the tests come first.

use crate::report::EntityRef;
use numeric::Tolerance;
use std::fmt;
use topology::{Body, GeometricError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Operation {
    Union,
    Intersection,
    Subtraction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Operand {
    First,
    Second,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct BooleanOptions {
    tolerance: Tolerance,
}

impl Default for BooleanOptions {
    fn default() -> Self {
        Self {
            tolerance: Tolerance::new(1.0, 1.0).unwrap_or_default(),
        }
    }
}

impl BooleanOptions {
    pub fn tolerance(&self) -> Tolerance {
        self.tolerance
    }

    pub fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum InvalidOperandCause {
    #[non_exhaustive]
    Invalid {
        operand: Operand,
        error: GeometricError,
    },
    #[non_exhaustive]
    ToleranceOverLimit {
        operand: Operand,
        entity: EntityRef,
        stored: f64,
        limit: f64,
    },
    #[non_exhaustive]
    SharedId { entity: EntityRef },
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum BooleanFault {
    #[non_exhaustive]
    InvalidOperand { cause: InvalidOperandCause },
    #[non_exhaustive]
    ModelTooLarge { ratio: f64, limit: f64 },
    #[non_exhaustive]
    GuardBandViolation {
        first: EntityRef,
        second: EntityRef,
        distance: f64,
        limit: f64,
    },
    #[non_exhaustive]
    SheetOperand { operand: Operand },
    #[non_exhaustive]
    VoidOperand { operand: Operand, face: EntityRef },
    #[non_exhaustive]
    VoidResult {},
    #[non_exhaustive]
    UnsupportedSurface { face: EntityRef },
    #[non_exhaustive]
    CoincidentFaces { first: EntityRef, second: EntityRef },
    #[non_exhaustive]
    EdgeOnFace { edge: EntityRef, face: EntityRef },
    #[non_exhaustive]
    TangentContact { first: EntityRef, second: EntityRef },
    #[non_exhaustive]
    SingularIntersection { first: EntityRef, second: EntityRef },
    #[non_exhaustive]
    AmbiguousVertices { vertices: Vec<EntityRef> },
    #[non_exhaustive]
    ToleranceExceeded { from: Vec<EntityRef> },
    #[non_exhaustive]
    NonManifoldResult { at: Vec<EntityRef> },
    #[non_exhaustive]
    BudgetExceeded {},
}

impl fmt::Display for BooleanFault {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}

pub struct BooleanError {
    fault: BooleanFault,
    operands: Box<(Body, Body)>,
}

impl BooleanError {
    pub(crate) fn new(fault: BooleanFault, first: Body, second: Body) -> Self {
        Self {
            fault,
            operands: Box::new((first, second)),
        }
    }

    pub fn fault(&self) -> &BooleanFault {
        &self.fault
    }

    pub fn into_operands(self) -> (Body, Body) {
        *self.operands
    }

    pub fn into_parts(self) -> (BooleanFault, Body, Body) {
        let (first, second) = *self.operands;
        (self.fault, first, second)
    }
}

impl fmt::Display for BooleanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fault.fmt(f)
    }
}

impl fmt::Debug for BooleanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fault.fmt(f)
    }
}

impl std::error::Error for BooleanError {}

pub struct BooleanResult {
    body: Body,
}

impl BooleanResult {
    pub(crate) fn new(body: Body) -> Self {
        Self { body }
    }

    pub fn body(&self) -> &Body {
        &self.body
    }

    pub fn into_body(self) -> Body {
        self.body
    }
}

impl fmt::Debug for BooleanResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("")
    }
}

#[cfg(test)]
mod tests;

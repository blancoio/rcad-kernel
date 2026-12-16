//! A checker for the results of intersecting two surfaces.
//!
//! STUB: returns no violations. The tests were committed against this first.

use geometry::{Point3, Surface};
use intersect::SurfaceIntersection;
use numeric::Tolerance;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    First,
    Second,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Violation {
    Unsupported {
        which: Which,
    },
    CurveUnevaluable {
        curve: usize,
    },
    CurveOffSurface {
        curve: usize,
        which: Which,
        parameter: f64,
        distance: f64,
    },
    ErrorUnderstated {
        curve: usize,
        error: f64,
        measured: f64,
    },
    PcurveOffCurve {
        curve: usize,
        which: Which,
        parameter: f64,
        distance: f64,
    },
    PcurveOutsideDomain {
        curve: usize,
        which: Which,
        parameter: f64,
    },
    PcurveDomainDiffers {
        curve: usize,
        which: Which,
    },
    ClosedFlagWrong {
        curve: usize,
        claimed: bool,
    },
    PointOffSurface {
        point: usize,
        which: Which,
        distance: f64,
    },
    PointParametersOff {
        point: usize,
        which: Which,
        distance: f64,
    },
    PointKindWrong {
        point: usize,
    },
    CrossingNotOnCurve {
        point: usize,
        entry: usize,
        distance: f64,
    },
    BranchMissing {
        at: Point3,
    },
    UnreportedContact {
        at: Point3,
    },
    DuplicateBranch {
        curve: usize,
        of: usize,
    },
    FalseCoincident {
        measured: f64,
    },
    DeviationUnderstated {
        deviation: f64,
        measured: f64,
    },
    MissedCoincidence,
    FacingWrong,
    FoundWithNoParts,
}

#[derive(Debug, Clone)]
pub struct CheckOptions {
    pub grid: usize,
    pub samples: usize,
    pub reach: f64,
    pub roundoff: f64,
}

impl Default for CheckOptions {
    fn default() -> Self {
        Self {
            grid: 48,
            samples: 400,
            reach: 1e-2,
            roundoff: 1e-9,
        }
    }
}

pub fn intersection_violations(
    _first: &dyn Surface,
    _second: &dyn Surface,
    _result: &SurfaceIntersection,
    _tolerance: Tolerance,
    _options: &CheckOptions,
) -> Vec<Violation> {
    Vec::new()
}

pub fn check_intersection(
    first: &dyn Surface,
    second: &dyn Surface,
    result: &SurfaceIntersection,
    tolerance: Tolerance,
    options: &CheckOptions,
) {
    let violations = intersection_violations(first, second, result, tolerance, options);
    assert!(
        violations.is_empty(),
        "intersection result rejected: {violations:#?}"
    );
}

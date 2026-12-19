use crate::{ParameterRange, Point3, Side};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

/// Error returned by fallible operations in the `geometry` crate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GeometryError {
    /// Range bounds were not finite with `start < end`.
    InvalidParameterRange { start: f64, end: f64 },
    /// A curve or surface was evaluated outside its parameter domain.
    ParameterOutOfDomain {
        parameter: f64,
        domain: ParameterRange,
    },
    /// More derivatives were requested than the implementor provides.
    UnsupportedDerivativeOrder { requested: usize, max: usize },
    /// A one-sided derivative was asked for on a side that leaves the domain:
    /// `After` at the end, or `Before` at the start.
    SideOutOfDomain { parameter: f64, side: Side },
    /// Every derivative tried vanished on the requested side, so the curve
    /// has no direction there.
    UndefinedTangent { parameter: f64 },
    /// The surface has no normal here, e.g. at a cone apex.
    UndefinedNormal { u: f64, v: f64 },
    /// A bounding box corner had a NaN or infinite coordinate.
    NonFiniteBoundingBox,
    /// A defining point had a NaN or infinite coordinate.
    NonFinitePoint,
    /// A vector used as a direction was zero or not finite.
    InvalidDirection,
    /// Two axes that must span a plane were parallel within tolerance.
    ParallelAxes,
    /// A radius was negative, NaN or infinite.
    InvalidRadius { radius: f64 },
    /// An end of an angular domain was further from zero than
    /// [`ParameterRange::MAX_ANGLE`].
    AngleOutOfRange { domain: ParameterRange },
    /// An angular domain was longer than one full turn.
    ExceedsFullTurn { domain: ParameterRange },
    /// A cone's half-angle was negative, above a quarter turn, NaN or
    /// infinite.
    InvalidHalfAngle { half_angle: f64 },
    /// A cone's half-angle was within the angular tolerance of zero: the
    /// surface is a cylinder.
    ConeIsCylinder { half_angle: f64 },
    /// A cone's half-angle was within the angular tolerance of a quarter turn:
    /// the surface is a plane.
    ConeIsPlane { half_angle: f64 },
    /// A cone's domain reached past the apex by more than the linear
    /// tolerance, measured along the surface. `radius` is the (negative)
    /// radius at the start of the domain.
    PastApex { radius: f64 },
    /// A sphere's latitude domain went past a pole, beyond `±pi/2`.
    LatitudeOutOfRange { domain: ParameterRange },
    /// A torus's domain reached its own axis, or crossed it, so that the
    /// surface would touch or cut itself. `distance` is the smallest signed
    /// distance from the axis over the domain, which is at most the linear
    /// tolerance: zero where it just reaches the axis, negative across it.
    TorusReachesAxis { distance: f64 },
    /// A length was zero within tolerance, collapsing the geometry.
    ExtentBelowTolerance { extent: f64 },
    /// A result had a coordinate or length too large for an `f64`, though
    /// every input was finite. A rational spline also gives this for a
    /// derivative that its very uneven weights leave no sure digits for, and
    /// for a part of it ([`Curve::restricted`](crate::Curve::restricted))
    /// whose weights are too far apart to insert a knot.
    Overflow,
    /// Two surfaces meant to share a boundary were `gap` mm apart at this
    /// parameter, which is not strictly less than the tolerance.
    BoundaryGap { parameter: f64, gap: f64 },
    /// Several points of a shape are equally near `point`, as for a point on
    /// the axis of a cylinder or circle, or at the centre of an ellipse.
    AmbiguousNearest { point: Point3 },
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameterRange { start, end } => write!(
                f,
                "parameter range [{start}, {end}] must be finite with start < end"
            ),
            Self::ParameterOutOfDomain { parameter, domain } => write!(
                f,
                "parameter {parameter} is outside the domain [{}, {}]",
                domain.start(),
                domain.end()
            ),
            Self::UnsupportedDerivativeOrder { requested, max } => write!(
                f,
                "derivative order {requested} requested, at most {max} supported"
            ),
            Self::SideOutOfDomain { parameter, side } => write!(
                f,
                "the {side:?} side of parameter {parameter} is outside the domain"
            ),
            Self::UndefinedTangent { parameter } => {
                write!(f, "tangent is undefined at parameter {parameter}")
            }
            Self::UndefinedNormal { u, v } => {
                write!(f, "surface normal is undefined at ({u}, {v})")
            }
            Self::NonFiniteBoundingBox => write!(f, "bounding box corners must be finite"),
            Self::NonFinitePoint => write!(f, "point coordinates must be finite"),
            Self::InvalidDirection => write!(f, "direction must be non-zero and finite"),
            Self::ParallelAxes => write!(f, "axes must not be parallel"),
            Self::InvalidRadius { radius } => {
                write!(f, "radius {radius} must be finite and not negative")
            }
            Self::AngleOutOfRange { domain } => write!(
                f,
                "angular domain [{}, {}] goes past ±{} rad",
                domain.start(),
                domain.end(),
                ParameterRange::MAX_ANGLE
            ),
            Self::ExceedsFullTurn { domain } => write!(
                f,
                "angular domain [{}, {}] is longer than a full turn",
                domain.start(),
                domain.end()
            ),
            Self::InvalidHalfAngle { half_angle } => write!(
                f,
                "half-angle {half_angle} rad must be finite, not negative and at most a quarter turn"
            ),
            Self::ConeIsCylinder { half_angle } => write!(
                f,
                "half-angle {half_angle} rad is zero within tolerance: the surface is a cylinder"
            ),
            Self::ConeIsPlane { half_angle } => write!(
                f,
                "half-angle {half_angle} rad is a quarter turn within tolerance: the surface is a plane"
            ),
            Self::PastApex { radius } => {
                write!(f, "the domain reaches past the apex, to radius {radius} mm")
            }
            Self::LatitudeOutOfRange { domain } => write!(
                f,
                "latitude domain [{}, {}] goes past a pole, at ±{} rad",
                domain.start(),
                domain.end(),
                FRAC_PI_2
            ),
            Self::TorusReachesAxis { distance } => write!(
                f,
                "the torus reaches its own axis: its smallest distance from it is {distance} mm"
            ),
            Self::ExtentBelowTolerance { extent } => {
                write!(f, "extent {extent} mm is zero within tolerance")
            }
            Self::Overflow => write!(f, "result is too large for an f64"),
            Self::BoundaryGap { parameter, gap } => write!(
                f,
                "the two sides of the boundary are {gap} mm apart at parameter {parameter}"
            ),
            Self::AmbiguousNearest { point } => write!(
                f,
                "several points are equally near ({}, {}, {})",
                point.x, point.y, point.z
            ),
        }
    }
}

impl std::error::Error for GeometryError {}

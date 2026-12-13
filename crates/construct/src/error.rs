use crate::LoftEnd;
use fit::FitError;
use geometry::GeometryError;
use nurbs::NurbsError;
use std::fmt;

/// Error returned by the operations in the `construct` crate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConstructError {
    /// The length was NaN, infinite, zero or negative.
    InvalidLength { length: f64 },
    /// The direction lies along the profile, or in its plane: the surface
    /// would have no area, or fold flat onto the profile's plane.
    DirectionInProfilePlane,
    /// A shape refused its data: the direction has no direction, or the
    /// length, or a side of the plane, is zero within the linear tolerance.
    Geometry(GeometryError),
    /// A spline could not be made.
    Nurbs(NurbsError),
    /// No curves were given.
    NoCurves,
    /// Curve `index` has first weight `first` and last weight `last`, and they
    /// are not equal bit for bit.
    UnequalEndWeights { index: usize, first: f64, last: f64 },
    /// Curve `open` is open and curve `closed` is closed; each is the lowest
    /// such index.
    MixedClosure { open: usize, closed: usize },
    /// An interior knot of curve `index`, mapped to the common domain, is
    /// `knot`, closer than the merge limit to an end of the domain.
    KnotAtEnd { index: usize, knot: f64 },
    /// A loft was given `count` sections; it needs at least two.
    TooFewSections { count: usize },
    /// The first section of a loft has no segments.
    NoSegments,
    /// Section `section` has `found` segments; the first section has
    /// `expected`.
    SegmentCountMismatch {
        section: usize,
        expected: usize,
        found: usize,
    },
    /// The degree across a loft's `sections` sections was `degree`: it must
    /// be at least 1, at most `sections - 1` plus the end derivatives
    /// prescribed, and at most the largest degree a spline may have.
    InvalidDegree { degree: usize, sections: usize },
    /// Sections `first` and `first + 1` of a loft are `distance` apart, under
    /// the linear tolerance; `first` is the lowest such index.
    SectionsTooClose { first: usize, distance: f64 },
    /// A loft's surface for `segment` would have weight `weight` at control
    /// point `index` (`i * n_v + j`), which is not positive and finite.
    NonPositiveWeight {
        segment: usize,
        index: usize,
        weight: f64,
    },
    /// In section `section`, the end of segment `joint` and the start of
    /// segment `joint + 1` are `gap` apart, not under the linear tolerance.
    SectionNotJoined {
        section: usize,
        joint: usize,
        gap: f64,
    },
    /// The vectors given for the derivatives of order `order` (1 or 2) at the
    /// `end` section of a loft were for `found` segments; the section has
    /// `expected`.
    EndDerivativeSegments {
        end: LoftEnd,
        order: usize,
        expected: usize,
        found: usize,
    },
    /// Segment `segment` of the `end` section has `expected` control points,
    /// and `found` vectors were given for its derivatives of order `order`.
    EndDerivativeCount {
        end: LoftEnd,
        order: usize,
        segment: usize,
        expected: usize,
        found: usize,
    },
    /// A component of vector `index` of segment `segment`, given for the
    /// derivatives of order `order` at the `end` section, is NaN or infinite.
    NonFiniteEndDerivative {
        end: LoftEnd,
        order: usize,
        segment: usize,
        index: usize,
    },
    /// Vector `index` of segment `segment`, given for the first derivative at
    /// the `end` section, has length `length`, under the linear tolerance.
    ZeroTangent {
        end: LoftEnd,
        segment: usize,
        index: usize,
        length: f64,
    },
    /// `count` derivatives were prescribed at the `end` of a loft of degree
    /// `degree`; at most `degree - 1` are allowed.
    TooManyEndDerivatives {
        end: LoftEnd,
        count: usize,
        degree: usize,
    },
    /// In the derivatives of order `order` at the `end` section, the vector at
    /// the end of segment `joint` and the one at the start of segment
    /// `joint + 1` are `gap` apart, not under the linear tolerance. For a
    /// closed section, `joint` equal to the number of segments minus one is
    /// the seam: the last segment's end against the first segment's start.
    EndDerivativeNotJoined {
        end: LoftEnd,
        order: usize,
        joint: usize,
        gap: f64,
    },
    /// `expected` curves of a section were given, and `found` paths to take
    /// their end derivatives from a surface.
    PathCountMismatch { expected: usize, found: usize },
    /// The section's point at `parameter` of segment `segment` is `gap` from
    /// the neighbouring surface's point at the path's parameters, not under
    /// the linear tolerance.
    SectionOffSurface {
        segment: usize,
        parameter: f64,
        gap: f64,
    },
    /// Parameters, knots or an interpolation could not be computed.
    Fit(FitError),
}

impl From<GeometryError> for ConstructError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

impl From<NurbsError> for ConstructError {
    fn from(error: NurbsError) -> Self {
        Self::Nurbs(error)
    }
}

impl From<FitError> for ConstructError {
    fn from(error: FitError) -> Self {
        Self::Fit(error)
    }
}

impl fmt::Display for ConstructError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { length } => {
                write!(f, "length {length} is not a positive finite distance")
            }
            Self::DirectionInProfilePlane => {
                write!(f, "the direction lies in the profile's plane")
            }
            Self::Geometry(error) => error.fmt(f),
            Self::Nurbs(error) => error.fmt(f),
            Self::NoCurves => write!(f, "no curves were given"),
            Self::UnequalEndWeights { index, first, last } => write!(
                f,
                "curve {index} has end weights {first} and {last}, which differ"
            ),
            Self::MixedClosure { open, closed } => {
                write!(f, "curve {open} is open and curve {closed} is closed")
            }
            Self::KnotAtEnd { index, knot } => write!(
                f,
                "a knot of curve {index} is at {knot}, too close to an end of the domain"
            ),
            Self::TooFewSections { count } => {
                write!(f, "{count} sections are too few; a loft needs at least 2")
            }
            Self::NoSegments => write!(f, "the first section has no segments"),
            Self::SegmentCountMismatch {
                section,
                expected,
                found,
            } => write!(
                f,
                "section {section} has {found} segments; the first has {expected}"
            ),
            Self::InvalidDegree { degree, sections } => write!(
                f,
                "degree {degree} is not allowed across {sections} sections"
            ),
            Self::SectionsTooClose { first, distance } => write!(
                f,
                "sections {first} and {} are only {distance} apart",
                first + 1
            ),
            Self::SectionNotJoined {
                section,
                joint,
                gap,
            } => write!(
                f,
                "in section {section}, segments {joint} and {} are {gap} apart at their joint",
                joint + 1
            ),
            Self::NonPositiveWeight {
                segment,
                index,
                weight,
            } => write!(
                f,
                "the surface for segment {segment} has weight {weight} at control point {index}, \
                 which is not positive and finite"
            ),
            Self::EndDerivativeSegments {
                end,
                order,
                expected,
                found,
            } => write!(
                f,
                "derivatives of order {order} at the {end:?} section are given for {found} \
                 segments; it has {expected}"
            ),
            Self::EndDerivativeCount {
                end,
                order,
                segment,
                expected,
                found,
            } => write!(
                f,
                "segment {segment} at the {end:?} section has {expected} control points; \
                 {found} derivatives of order {order} were given"
            ),
            Self::NonFiniteEndDerivative {
                end,
                order,
                segment,
                index,
            } => write!(
                f,
                "vector {index} of segment {segment}, of order {order} at the {end:?} section, \
                 is not finite"
            ),
            Self::ZeroTangent {
                end,
                segment,
                index,
                length,
            } => write!(
                f,
                "tangent {index} of segment {segment} at the {end:?} section has length \
                 {length}, under the linear tolerance"
            ),
            Self::TooManyEndDerivatives { end, count, degree } => write!(
                f,
                "{count} derivatives at the {end:?} end are too many for degree {degree}"
            ),
            Self::EndDerivativeNotJoined {
                end,
                order,
                joint,
                gap,
            } => write!(
                f,
                "derivatives of order {order} at the {end:?} section are {gap} apart at joint \
                 {joint}"
            ),
            Self::PathCountMismatch { expected, found } => write!(
                f,
                "{found} paths were given for a section of {expected} segments"
            ),
            Self::SectionOffSurface {
                segment,
                parameter,
                gap,
            } => write!(
                f,
                "segment {segment} of the section is {gap} from the neighbouring surface at \
                 parameter {parameter}"
            ),
            Self::Fit(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ConstructError {}

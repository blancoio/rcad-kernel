use crate::{LoftEnd, LoopIndex};
use fit::FitError;
use geometry::GeometryError;
use nurbs::{CreaseError, NurbsError};
use std::fmt;

/// Error returned by the operations in the `construct` crate.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ConstructError {
    /// The length was NaN, infinite, zero or negative.
    InvalidLength { length: f64 },
    /// The direction lies along the profile, or in its plane: the surface
    /// would have no area, or fold flat onto the profile's plane.
    DirectionInProfilePlane,
    /// The angle of a revolution was NaN, infinite, zero or negative. A turn
    /// the other way is a turn about the reversed axis.
    InvalidAngle { angle: f64 },
    /// Every control point of the profile is within the linear tolerance of
    /// the axis: revolving it sweeps no surface.
    ProfileOnAxis,
    /// The profile is not in a plane that holds the axis: some control point is
    /// at least the linear tolerance out of the plane through the axis and the
    /// point farthest from it.
    ProfileNotInAxisPlane,
    /// Part of the profile is on the far side of the axis: its signed distance
    /// from the axis, in the profile's plane, reaches minus the linear
    /// tolerance. The surface would cross itself.
    ProfileCrossesAxis,
    /// A shape refused its data: the direction has no direction, or the
    /// length, or a side of the plane, is zero within the linear tolerance.
    Geometry(GeometryError),
    /// A spline could not be made.
    Nurbs(NurbsError),
    /// The crease angle of a profile is not above 0 and at most pi.
    InvalidCreaseAngle { angle: f64 },
    /// A loop of a profile has no curves.
    EmptyLoop { which: LoopIndex },
    /// The end of the caller's curve `index` is `distance` from the start of
    /// the next curve of its loop (the last curve's next is curve 0), which is
    /// not strictly under the linear tolerance.
    Gap {
        which: LoopIndex,
        index: usize,
        distance: f64,
    },
    /// The caller's spline `index` could not be cut at its creases.
    Crease {
        which: LoopIndex,
        index: usize,
        error: CreaseError,
    },
    /// The outer loop's control polygon has no normal: it is collinear, or
    /// out and back, or its normal is not finite.
    NoPlane,
    /// A control point of the caller's curve `index` is `distance` from the
    /// profile's plane, which is not strictly under the planarity limit.
    NotPlanar {
        which: LoopIndex,
        index: usize,
        distance: f64,
    },
    /// The area a loop encloses, `area` (signed, seen from the profile's
    /// normal), is smaller in size than its `perimeter` times the linear
    /// tolerance, so it has no reliable sign. Equal is accepted.
    AreaTooSmall {
        which: LoopIndex,
        area: f64,
        perimeter: f64,
    },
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
            Self::InvalidAngle { angle } => {
                write!(
                    f,
                    "angle {angle} is not a positive finite number of radians"
                )
            }
            Self::ProfileOnAxis => write!(f, "the profile lies on the axis"),
            Self::ProfileNotInAxisPlane => {
                write!(f, "the profile is not in a plane that holds the axis")
            }
            Self::ProfileCrossesAxis => write!(f, "the profile crosses the axis"),
            Self::Geometry(error) => error.fmt(f),
            Self::Nurbs(error) => error.fmt(f),
            Self::InvalidCreaseAngle { angle } => {
                write!(f, "the crease angle {angle} is not above 0 and at most pi")
            }
            Self::EmptyLoop { which } => write!(f, "the {which} has no curves"),
            Self::Gap {
                which,
                index,
                distance,
            } => write!(
                f,
                "in the {which}, curve {index} ends {distance} mm from where the next one starts"
            ),
            Self::Crease {
                which,
                index,
                error,
            } => write!(f, "in the {which}, curve {index} cannot be cut: {error}"),
            Self::NoPlane => write!(f, "the outer loop does not span a plane"),
            Self::NotPlanar {
                which,
                index,
                distance,
            } => write!(
                f,
                "in the {which}, curve {index} is {distance} mm out of the profile's plane"
            ),
            Self::AreaTooSmall {
                which,
                area,
                perimeter,
            } => write!(
                f,
                "the {which} encloses {area} mm^2 within a perimeter of {perimeter} mm, too little to have a sign"
            ),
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

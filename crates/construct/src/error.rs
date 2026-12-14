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
    /// Section `section` has no segments.
    EmptySection { section: usize },
    /// The end of segment `segment` of section `section` is `distance` from the
    /// start of the next segment, which is not strictly under the linear
    /// tolerance. A section may be open, so the last segment is not compared
    /// with the first.
    SectionGap {
        section: usize,
        segment: usize,
        distance: f64,
    },
    /// Section `section` has `found` segments and section 0 has `expected`.
    SegmentCount {
        section: usize,
        expected: usize,
        found: usize,
    },
    /// Section `open` is open and section `closed` is closed; each is the lowest
    /// such index.
    MixedSectionClosure { open: usize, closed: usize },
    /// The vector area of the closed section `section`, of length `area`, is
    /// smaller than its `perimeter` times the linear tolerance, so it has no
    /// reliable direction. Equal is accepted.
    NoOrientation {
        section: usize,
        area: f64,
        perimeter: f64,
    },
    /// The vector areas of section `section` and of the section before it, as
    /// lined up, are `deviation` from a right angle, which is less than the
    /// angular tolerance: no way round is the same as the other. Use the
    /// sections as given to go on.
    OrientationsAtRightAngles { section: usize, deviation: f64 },
    /// The closed segment of section `section` has two points, at parameters
    /// `first` and `second`, whose distances to the previous section's start
    /// differ by `difference`, which is under the linear tolerance, and which
    /// are not within it of each other: no start is the nearest.
    AmbiguousStart {
        section: usize,
        first: f64,
        second: f64,
        difference: f64,
    },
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
            Self::EmptySection { section } => write!(f, "section {section} has no segments"),
            Self::SectionGap {
                section,
                segment,
                distance,
            } => write!(
                f,
                "segment {segment} of section {section} ends {distance} from the start of the next"
            ),
            Self::SegmentCount {
                section,
                expected,
                found,
            } => write!(
                f,
                "section {section} has {found} segments and section 0 has {expected}"
            ),
            Self::MixedSectionClosure { open, closed } => {
                write!(f, "section {open} is open and section {closed} is closed")
            }
            Self::NoOrientation {
                section,
                area,
                perimeter,
            } => write!(
                f,
                "section {section} has an area of {area} for a perimeter of {perimeter}: \
                 it has no orientation"
            ),
            Self::OrientationsAtRightAngles { section, deviation } => write!(
                f,
                "section {section} and the one before it are at right angles, to within {deviation}"
            ),
            Self::AmbiguousStart {
                section,
                first,
                second,
                difference,
            } => write!(
                f,
                "section {section} has two nearest points, at parameters {first} and {second}, \
                 whose distances differ by {difference}"
            ),
        }
    }
}

impl std::error::Error for ConstructError {}

//! Splitting sections at matching points.

use super::{distance, first_point, last_point};
use crate::ConstructError;
use geometry::{Curve, Side};
use numeric::Tolerance;
use nurbs::{NurbsCurve, angle_between};

/// A place on a section: a segment, and a parameter in that segment's own domain.
///
/// The end of segment `k` and the start of segment `k + 1` are the same place.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct MatchPoint {
    /// The index of the segment in its section.
    pub segment: usize,
    /// A parameter in the domain of that segment, ends included.
    pub parameter: f64,
}

impl MatchPoint {
    /// The point of `segment` at `parameter`.
    #[must_use]
    pub const fn new(segment: usize, parameter: f64) -> Self {
        Self { segment, parameter }
    }
}

/// The matching points of one section, in order along it.
///
/// The points must each be strictly after the one before; [`split_sections_at`] checks that.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct MatchPoints(Vec<MatchPoint>);

impl MatchPoints {
    /// A list of points.
    #[must_use]
    pub const fn new(points: Vec<MatchPoint>) -> Self {
        Self(points)
    }

    /// The points, in order.
    #[must_use]
    pub fn as_slice(&self) -> &[MatchPoint] {
        &self.0
    }

    /// How many points there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Adds a point at the end.
    pub fn push(&mut self, point: MatchPoint) {
        self.0.push(point);
    }

    /// The points as a list.
    #[must_use]
    pub fn into_vec(self) -> Vec<MatchPoint> {
        self.0
    }
}

impl From<Vec<MatchPoint>> for MatchPoints {
    fn from(points: Vec<MatchPoint>) -> Self {
        Self(points)
    }
}

/// Cuts every section at its matching points, so that all have as many pieces as points.
///
/// `points` has one [`MatchPoints`] for each section, in the same order, and every list has as
/// many points as the first. Within a list the points run along the section, each strictly
/// after the one before. A point at a joint adds no piece. Nothing is changed in place.
///
/// The joints of a section are its segment ends. A joint that is not listed is joined up: the
/// two curves on either side become one, of the higher degree, whose parameter goes on from the
/// first part (the second part moves to start where the first ends, as [`NurbsCurve::join`]
/// does). It must be smooth: the angle between the tangents on its two sides must be strictly
/// under `tolerance.angular()`, or it is a crease and an error. A piece with no joint inside it
/// is a part of one segment, and keeps that segment's parameter exactly.
///
/// An open section of `n` points comes back as `n + 1` pieces, fewer for each point at its
/// start or end. A closed section comes back as `n` pieces, the first starting at the first
/// point; the last one runs through the old start and may be a joined curve across it.
///
/// # What is checked, and in which order
///
/// 1. [`ConstructError::EmptySection`] and [`ConstructError::SectionGap`], section by section
///    as [`line_up_sections`](crate::line_up_sections) does, then
///    [`ConstructError::MixedSectionClosure`]. Sections may have different segment counts.
/// 2. [`ConstructError::MatchPointListCount`] unless there is one list for each section; then
///    for each section in order [`ConstructError::NoMatchPoints`] and
///    [`ConstructError::MatchPointCount`] against section 0.
/// 3. Section by section: for each point in order, [`ConstructError::MatchPointOutOfRange`]
///    (no such segment, or a parameter that is not in the segment's domain, ends included, or
///    is not finite) and [`ConstructError::MatchPointsNotAscending`] (not strictly after the
///    point before, where the end of segment `k` is the start of `k + 1`; in a closed section,
///    the last point at the very end is also the first point at the very start); then
///    [`ConstructError::UnlistedCrease`], then [`ConstructError::PieceTooShort`], a piece whose
///    length is less than or equal to the linear tolerance. The length is the sum of the
///    distances between the ends of its parts, one for each part of a segment.
///
/// Errors of [`NurbsCurve::split`], [`NurbsCurve::join`] and [`NurbsCurve::elevate_degree`] come
/// back as [`ConstructError::Nurbs`], and of finding a tangent as [`ConstructError::Geometry`].
pub fn split_sections_at(
    sections: &[Vec<NurbsCurve>],
    points: &[MatchPoints],
    tolerance: Tolerance,
) -> Result<Vec<Vec<NurbsCurve>>, ConstructError> {
    let closed = check_sections(sections, tolerance)?;
    if sections.len() != points.len() {
        return Err(ConstructError::MatchPointListCount {
            sections: sections.len(),
            lists: points.len(),
        });
    }
    let Some(expected) = points.first().map(|list| list.len()) else {
        return Ok(Vec::new());
    };
    for (section, list) in points.iter().enumerate() {
        if list.is_empty() {
            return Err(ConstructError::NoMatchPoints { section });
        }
        if list.len() != expected {
            return Err(ConstructError::MatchPointCount {
                section,
                expected,
                found: list.len(),
            });
        }
    }
    sections
        .iter()
        .zip(points)
        .enumerate()
        .map(|(index, (segments, list))| {
            Splitter {
                section: index,
                segments,
                closed,
                tolerance,
            }
            .split(list.as_slice())
        })
        .collect()
}

/// Whether the sections are all closed, after checking each is a chain of joined segments.
fn check_sections(
    sections: &[Vec<NurbsCurve>],
    tolerance: Tolerance,
) -> Result<bool, ConstructError> {
    let linear = tolerance.linear();
    for (section, segments) in sections.iter().enumerate() {
        if segments.is_empty() {
            return Err(ConstructError::EmptySection { section });
        }
        for (segment, pair) in segments.windows(2).enumerate() {
            let gap = distance(last_point(&pair[0]), first_point(&pair[1]));
            if gap >= linear {
                return Err(ConstructError::SectionGap {
                    section,
                    segment,
                    distance: gap,
                });
            }
        }
    }
    let is_closed = |segments: &Vec<NurbsCurve>| {
        distance(
            last_point(&segments[segments.len() - 1]),
            first_point(&segments[0]),
        ) < linear
    };
    let open = sections.iter().position(|s| !is_closed(s));
    let closed = sections.iter().position(is_closed);
    match (open, closed) {
        (Some(open), Some(closed)) => Err(ConstructError::MixedSectionClosure { open, closed }),
        (None, Some(_)) => Ok(true),
        _ => Ok(false),
    }
}

/// A part of one segment, and whether a cut follows it.
struct Part {
    curve: NurbsCurve,
    cut_after: bool,
    /// The joint after it, as the index of the segment that starts there (0 for the seam).
    joint_after: usize,
}

struct Splitter<'a> {
    section: usize,
    segments: &'a [NurbsCurve],
    closed: bool,
    tolerance: Tolerance,
}

impl Splitter<'_> {
    fn split(&self, points: &[MatchPoint]) -> Result<Vec<NurbsCurve>, ConstructError> {
        self.check_points(points)?;
        let mut parts = self.parts(points)?;
        if self.closed {
            parts.rotate_left(self.first_part(points));
        }
        self.check_creases(&parts)?;
        let mut pieces = Vec::new();
        let mut group: Vec<NurbsCurve> = Vec::new();
        let mut length = 0.0;
        for part in parts {
            length += distance(last_point(&part.curve), first_point(&part.curve));
            group.push(part.curve);
            if part.cut_after {
                pieces.push(self.finish(pieces.len(), &mut group, &mut length)?);
            }
        }
        if !group.is_empty() {
            pieces.push(self.finish(pieces.len(), &mut group, &mut length)?);
        }
        Ok(pieces)
    }

    fn check_points(&self, points: &[MatchPoint]) -> Result<(), ConstructError> {
        let mut before: Option<(usize, f64)> = None;
        for (point, p) in points.iter().enumerate() {
            let out_of_range = ConstructError::MatchPointOutOfRange {
                section: self.section,
                point,
            };
            let Some(segment) = self.segments.get(p.segment) else {
                return Err(out_of_range);
            };
            let domain = segment.domain();
            if !(domain.start() <= p.parameter && p.parameter <= domain.end()) {
                return Err(out_of_range);
            }
            let here = self.place(p);
            let not_ascending = ConstructError::MatchPointsNotAscending {
                section: self.section,
                point,
            };
            if before.is_some_and(|before| here <= before) {
                return Err(not_ascending);
            }
            before = Some(here);
        }
        if let (true, Some(first), Some(last)) = (self.closed, points.first(), points.last())
            && points.len() > 1
        {
            let n = self.segments.len();
            let seam = self.place(last) == (n - 1, self.segments[n - 1].domain().end());
            if seam && self.place(first) == (0, self.segments[0].domain().start()) {
                return Err(ConstructError::MatchPointsNotAscending {
                    section: self.section,
                    point: points.len() - 1,
                });
            }
        }
        Ok(())
    }

    /// The point as `(segment, parameter)`, the end of a segment but the last as the start of the
    /// next.
    fn place(&self, p: &MatchPoint) -> (usize, f64) {
        if p.segment + 1 < self.segments.len()
            && p.parameter == self.segments[p.segment].domain().end()
        {
            (p.segment + 1, self.segments[p.segment + 1].domain().start())
        } else {
            (p.segment, p.parameter)
        }
    }

    /// The index of the part that starts at the first point (0 if that is the seam).
    fn first_part(&self, points: &[MatchPoint]) -> usize {
        let (segment, parameter) = self.place(&points[0]);
        let domain = self.segments[segment].domain();
        if parameter == domain.end() {
            return 0;
        }
        // Parts come segment by segment; a segment has one more part than it has inner cuts.
        let before: usize = (0..segment)
            .map(|s| self.inner_cuts(s, points))
            .sum::<usize>()
            + segment;
        if parameter == domain.start() {
            before
        } else {
            before + 1
        }
    }

    /// How many points are strictly inside segment `index`.
    fn inner_cuts(&self, index: usize, points: &[MatchPoint]) -> usize {
        let domain = self.segments[index].domain();
        points
            .iter()
            .map(|p| self.place(p))
            .filter(|&(s, t)| s == index && domain.start() < t && t < domain.end())
            .count()
    }

    fn parts(&self, points: &[MatchPoint]) -> Result<Vec<Part>, ConstructError> {
        let n = self.segments.len();
        // listed[j]: a point at joint j, the start of segment j; listed[n] is the end.
        let mut listed = vec![false; n + 1];
        for p in points {
            let (segment, parameter) = self.place(p);
            let domain = self.segments[segment].domain();
            if parameter == domain.start() {
                listed[segment] = true;
            } else if parameter == domain.end() {
                listed[segment + 1] = true;
            }
        }
        if self.closed {
            let seam = listed[0] || listed[n];
            (listed[0], listed[n]) = (seam, seam);
        }
        let mut parts = Vec::new();
        for (index, segment) in self.segments.iter().enumerate() {
            let domain = segment.domain();
            let mut rest = segment.clone();
            for p in points {
                let (s, t) = self.place(p);
                if s == index && domain.start() < t && t < domain.end() {
                    let (before, after) = rest.split(t)?;
                    parts.push(Part {
                        curve: before,
                        cut_after: true,
                        joint_after: index,
                    });
                    rest = after;
                }
            }
            parts.push(Part {
                curve: rest,
                cut_after: listed[index + 1],
                joint_after: (index + 1) % n,
            });
        }
        Ok(parts)
    }

    fn check_creases(&self, parts: &[Part]) -> Result<(), ConstructError> {
        for pair in parts.windows(2) {
            if pair[0].cut_after {
                continue;
            }
            let before = pair[0].curve.tangent_from(
                pair[0].curve.domain().end(),
                Side::Before,
                self.tolerance,
            )?;
            let after = pair[1].curve.tangent_from(
                pair[1].curve.domain().start(),
                Side::After,
                self.tolerance,
            )?;
            let angle = angle_between(before, after)?;
            // Strictly under the angular tolerance is smooth; at it is a crease.
            if angle >= self.tolerance.angular() {
                return Err(ConstructError::UnlistedCrease {
                    section: self.section,
                    joint: pair[0].joint_after,
                    angle,
                });
            }
        }
        Ok(())
    }

    fn finish(
        &self,
        piece: usize,
        group: &mut Vec<NurbsCurve>,
        length: &mut f64,
    ) -> Result<NurbsCurve, ConstructError> {
        let (parts, length) = (std::mem::take(group), std::mem::take(length));
        // At the tolerance is too short: only strictly over it is a piece.
        if length <= self.tolerance.linear() {
            return Err(ConstructError::PieceTooShort {
                section: self.section,
                piece,
                length,
            });
        }
        join_all(parts, self.tolerance)
    }
}

/// The curves one after the other as one, each raised to the highest degree.
fn join_all(parts: Vec<NurbsCurve>, tolerance: Tolerance) -> Result<NurbsCurve, ConstructError> {
    let degree = parts.iter().map(NurbsCurve::degree).max().unwrap_or(0);
    let mut whole: Option<NurbsCurve> = None;
    let many = parts.len() > 1;
    for mut part in parts {
        while many && part.degree() < degree {
            part = part.elevate_degree()?.0;
        }
        whole = Some(match whole {
            Some(whole) => whole.join(&part, tolerance)?,
            None => part,
        });
    }
    // The group is never empty.
    whole.ok_or(ConstructError::NoSegments)
}

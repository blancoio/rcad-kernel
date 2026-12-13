use crate::place::{Flat, Local, Place, SharedCurve, SharedCurve2, SharedSurface, check_size};
use crate::prism::{self, Edge, Face, Prism};
use crate::{BodyError, Facts, TestBody};
use geometry::{Frame, Point3};
use numeric::Tolerance;
use std::sync::Arc;

/// A box with its sides along the local axes, from the origin to `size`.
///
/// Fails with [`BodyError::Size`] for a size out of range and
/// [`BodyError::TooFar`] for a placement too far away.
pub fn block(
    size: [f64; 3],
    placement: &Frame,
    tolerance: Tolerance,
) -> Result<TestBody, BodyError> {
    let block = Block::new(size, Place::new(placement, tolerance)?)?;
    let (body, _) = prism::build(&block)?;
    let facts = block.facts();
    Ok(TestBody { body, facts })
}

pub struct Block<'a> {
    size: [f64; 3],
    place: Place<'a>,
}

impl<'a> Block<'a> {
    pub fn new(size: [f64; 3], place: Place<'a>) -> Result<Self, BodyError> {
        for (what, value) in ["size in x", "size in y", "size in z"]
            .into_iter()
            .zip(size)
        {
            check_size(what, value, place.tolerance)?;
        }
        Ok(Self { size, place })
    }

    pub fn facts(&self) -> Facts {
        let [a, b, c] = self.size;
        Facts {
            vertices: 8,
            edges: 12,
            faces: 6,
            loops: 6,
            genus: 0,
            area: 2.0 * (a * b + b * c + c * a),
            volume: a * b * c,
        }
    }

    fn local(&self, corner: usize, top: bool) -> Local {
        let [a, b, c] = self.size;
        let at = |far: bool, size: f64| if far { size } else { 0.0 };
        [
            at(matches!(corner, 1 | 2), a),
            at(matches!(corner, 2 | 3), b),
            at(top, c),
        ]
    }

    /// The ends of an edge, in the order its curve runs.
    fn ends(&self, edge: Edge) -> [Local; 2] {
        match edge {
            Edge::Bottom(3) => [self.local(0, false), self.local(3, false)],
            Edge::Bottom(i) => [self.local(i, false), self.local(i + 1, false)],
            Edge::Top(i) => [self.local((i + 1) % 4, true), self.local(i, true)],
            Edge::Upright(i) => [self.local(i, false), self.local(i, true)],
        }
    }

    /// The plane of a face, centred on it.
    pub fn flat(&self, face: Face) -> Flat {
        let (axis, up) = match face {
            Face::Bottom => (2, false),
            Face::Top => (2, true),
            // At y = 0, the far x, the far y and x = 0.
            Face::Side(i) => ((i + 1) % 2, matches!(i, 1 | 2)),
        };
        let mut centre = self.size.map(|s| s / 2.0);
        centre[axis] = if up { self.size[axis] } else { 0.0 };
        let reach = [self.size[(axis + 1) % 3], self.size[(axis + 2) % 3]];
        Flat {
            axis,
            up,
            centre,
            reach,
        }
    }
}

impl Prism for Block<'_> {
    const CORNERS: usize = 4;

    fn point(&self, corner: usize, top: bool) -> Point3 {
        self.place.point(self.local(corner, top))
    }

    fn surface(&self, face: Face) -> Result<SharedSurface, BodyError> {
        self.flat(face).surface(&self.place)
    }

    fn curve(&self, edge: Edge) -> Result<SharedCurve, BodyError> {
        let [from, to] = self.ends(edge);
        Ok(Arc::new(self.place.line(from, to)?))
    }

    fn pcurve(&self, edge: Edge, face: Face) -> Result<SharedCurve2, BodyError> {
        let [from, to] = self.ends(edge);
        let parameter = self.curve(edge)?.domain();
        self.flat(face).pcurve(from, to, parameter)
    }
}

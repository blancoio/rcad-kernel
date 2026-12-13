//! Building a solid that has the same outline at its bottom and its top.

use crate::BodyError;
use crate::place::{SharedCurve, SharedCurve2, SharedSurface};
use geometry::Point3;
use topology::{Body, Corner, EdgeGeometry, FaceGeometry, HalfEdge, Handle, IdSource};

/// Side `i` stands on the bottom edge from corner `i` to corner `i + 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Bottom,
    Top,
    Side(usize),
}

/// The edges of side `i`, and the upright at corner `i`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// From corner `i` to corner `i + 1`, but from corner 0 for the last side.
    Bottom(usize),
    /// From above corner `i + 1` to above corner `i`.
    Top(usize),
    /// Up from corner `i`.
    Upright(usize),
}

/// The shapes of a prism. Its corners go anticlockwise round the bottom, seen
/// from above.
pub trait Prism {
    /// How many corners the bottom has, and so sides: at least 2.
    const CORNERS: usize;

    fn point(&self, corner: usize, top: bool) -> Point3;
    fn surface(&self, face: Face) -> Result<SharedSurface, BodyError>;
    /// Runs as [`Edge`] says.
    fn curve(&self, edge: Edge) -> Result<SharedCurve, BodyError>;
    /// On a face next to the edge, with the edge's parameter.
    fn pcurve(&self, edge: Edge, face: Face) -> Result<SharedCurve2, BodyError>;
}

/// Builds the prism, and returns it with the top's halfedge from corner 0.
///
/// The last of the bottom edges cuts off the bottom face; the uprights
/// rise from it; the top edges cut off one side each. What is left is the top,
/// the first face made.
pub fn build<P: Prism>(prism: &P) -> Result<(Body, Handle<HalfEdge>), BodyError> {
    let last = P::CORNERS - 1;
    // `along` is the face on the left of the edge, seen from outside.
    let edge = |edge: Edge, along: Face, against: Face| -> Result<_, BodyError> {
        Ok(EdgeGeometry {
            curve: prism.curve(edge)?,
            along: prism.pcurve(edge, along)?,
            against: prism.pcurve(edge, against)?,
        })
    };
    // A face that is cut off, and the edges it takes with it.
    let face = |face: Face, edges: &[Edge]| -> Result<_, BodyError> {
        Ok(Some(FaceGeometry {
            surface: prism.surface(face)?,
            pcurves: edges
                .iter()
                .map(|&e| prism.pcurve(e, face))
                .collect::<Result<_, _>>()?,
        }))
    };

    let mut body = Body::new(IdSource::new());
    let rest = body.make_vertex_face_shell(prism.point(0, false), prism.surface(Face::Top)?)?;
    let mut at = Corner::LoneVertex(rest);
    // The halfedge at the foot of each side, from corner `i`.
    let mut feet = Vec::new();
    for i in 0..last {
        let geometry = edge(Edge::Bottom(i), Face::Side(i), Face::Bottom)?;
        let foot = body.make_edge_vertex(at, prism.point(i + 1, false), geometry)?;
        at = Corner::Before(body.halfedges().get(foot)?.twin());
        feet.push(foot);
    }
    let taken: Vec<_> = (0..last).rev().map(Edge::Bottom).collect();
    let closing = body.make_edge_face(
        Corner::Before(feet[0]),
        at,
        edge(Edge::Bottom(last), Face::Bottom, Face::Side(last))?,
        face(Face::Bottom, &taken)?,
    )?;
    feet.push(body.halfedges().get(closing)?.twin());

    // The halfedge that starts at each top corner, going round the loop.
    let mut tops = Vec::new();
    for (i, &foot) in feet.iter().enumerate() {
        let before = Face::Side((i + last) % P::CORNERS);
        let geometry = edge(Edge::Upright(i), before, Face::Side(i))?;
        let rising = body.make_edge_vertex(Corner::Before(foot), prism.point(i, true), geometry)?;
        tops.push(body.halfedges().get(rising)?.twin());
    }
    for i in 0..P::CORNERS {
        let next = (i + 1) % P::CORNERS;
        let side = Face::Side(i);
        let taken = [Edge::Upright(i), Edge::Bottom(i), Edge::Upright(next)];
        let made = body.make_edge_face(
            Corner::Before(tops[next]),
            Corner::Before(tops[i]),
            edge(Edge::Top(i), side, Face::Top)?,
            face(side, &taken)?,
        )?;
        // The upright's halfedge is on the side now, and this one took its
        // place.
        tops[i] = body.halfedges().get(made)?.twin();
    }
    Ok((body, tops[0]))
}

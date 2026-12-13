//! Turning a body inside out.

use crate::{Body, TopologyError};

#[cfg(test)]
mod tests;

impl Body {
    /// Turns the body inside out, in one step: every face's
    /// [sense](crate::Face::same_sense) is flipped and every loop is reversed,
    /// free cycles included. Each halfedge stays on its face with its
    /// p-curve, but now runs the other way: it starts where its twin started,
    /// and its `next` and `prev` are exchanged. Each edge's own halfedge
    /// becomes its twin, which is the one that still runs along the curve, and
    /// each vertex's outgoing halfedge becomes the twin of the one it had.
    ///
    /// Curves, surfaces and p-curves are not touched, and every entity keeps
    /// its handle and ID. Inverting twice gives the body back, bit for bit in
    /// its [record](Self::record).
    ///
    /// Only the whole body can be inverted: one face alone would no longer
    /// pair with its neighbours. An inverted solid describes the space outside
    /// it, and still passes [`validate`](Self::validate), which does not say
    /// which side is outside; it is not a result a feature should return.
    /// Flipping senses with [`set_face_sense`](Self::set_face_sense) alone
    /// does not do this: it leaves the loops as they were, and
    /// [`validate`](Self::validate) reports them as wound the wrong way.
    ///
    /// An empty body, a face bounded by a lone vertex (only its sense flips),
    /// and free halfedges are all handled. A body that fails
    /// [`validate_structure`](Self::validate_structure) in some other way is
    /// turned over by the same rule and is as broken as before.
    ///
    /// Fails with [`TopologyError::StaleHandle`], changing nothing, if a link
    /// it follows is not in the body. It reads every link before it writes
    /// any, in this order: each halfedge's twin, each vertex's outgoing
    /// halfedge, each edge's own halfedge. Faces are taken from the body's own
    /// list, so no face link is followed and none can fail; a loop whose face
    /// is missing is one of the "broken in some other way" bodies above.
    pub fn invert(&mut self) -> Result<(), TopologyError> {
        todo!("S1")
    }
}

//! Operators that remove a face and leave an open boundary, and put one back.
//!
//! The removed face's halfedges are kept and become free, in the same cycle,
//! so nothing is renumbered and the inverse is exact. They keep the
//! Euler-Poincaré formula true with the boundary count `B`, and, like the
//! classic operators, either succeed or leave the body as it was.

use crate::entities::HalfEdgeSide;
use crate::{Body, Face, HalfEdge, Handle, LoopBoundary, TopologyError};
use std::collections::HashSet;

impl Body {
    /// Removes `face`, and turns its outer loop into a cycle of free
    /// halfedges, in the same order. F-1, L-1, B+1. Nothing is made, moved or
    /// renumbered, so it needs no IDs. Returns the halfedge the loop named.
    ///
    /// The checks run in this order, and each runs before any change:
    ///
    /// 1. [`TopologyError::StaleHandle`] if `face` is not in this body;
    /// 2. [`TopologyError::FaceHasOtherLoops`] if it has any hole, a lone
    ///    vertex included;
    /// 3. [`TopologyError::LoopHasNoEdges`] if its outer loop is a lone
    ///    vertex;
    /// 4. [`TopologyError::OnlyFaceOfShell`] if it is its shell's only face;
    /// 5. [`TopologyError::EdgeWouldBeWire`] if the other side of an edge of
    ///    the loop is free or on this face (a seam or a spur);
    /// 6. [`TopologyError::PinchedBoundary`] if a vertex of the loop already
    ///    starts a free halfedge, or the loop starts at it twice.
    pub fn remove_face(&mut self, face: Handle<Face>) -> Result<Handle<HalfEdge>, TopologyError> {
        let face_data = self.faces.get(face)?;
        let (outer, shell) = (face_data.outer, face_data.shell);
        if !face_data.inner.is_empty() {
            return Err(TopologyError::FaceHasOtherLoops);
        }
        let LoopBoundary::HalfEdges(named) = self.loops.get(outer)?.boundary else {
            return Err(TopologyError::LoopHasNoEdges);
        };
        if self.shells.get(shell)?.faces.len() <= 1 {
            return Err(TopologyError::OnlyFaceOfShell);
        }

        let cycle = self.next_cycle(named)?;
        for &handle in &cycle {
            let twin = self.halfedges.get(self.halfedges.get(handle)?.twin)?;
            match twin.parent_loop() {
                None => return Err(TopologyError::EdgeWouldBeWire),
                Some(other) if other == outer => return Err(TopologyError::EdgeWouldBeWire),
                Some(_) => {}
            }
        }
        let mut origins = HashSet::new();
        for &handle in &cycle {
            let origin = self.halfedges.get(handle)?.origin;
            if !origins.insert(origin) || self.starts_free_halfedge(handle)? {
                return Err(TopologyError::PinchedBoundary);
            }
        }

        for &handle in &cycle {
            self.halfedges.get_mut(handle)?.side = HalfEdgeSide::Free;
        }
        self.loops.remove(outer)?;
        self.faces.remove(face)?;
        self.shells.get_mut(shell)?.faces.retain(|&f| f != face);
        Ok(named)
    }

    /// The halfedges of the cycle containing `start`, in order along `next`,
    /// beginning with `start`. Stops, with an error, if the cycle does not
    /// close within the number of halfedges in the body.
    fn next_cycle(&self, start: Handle<HalfEdge>) -> Result<Vec<Handle<HalfEdge>>, TopologyError> {
        let mut cycle = vec![start];
        let mut at = self.halfedges.get(start)?.next;
        while at != start {
            if cycle.len() > self.halfedges.len() {
                return Err(TopologyError::StaleHandle);
            }
            cycle.push(at);
            at = self.halfedges.get(at)?.next;
        }
        Ok(cycle)
    }

    /// Whether a free halfedge starts at the origin of `start`, found by
    /// walking the fan of halfedges round that vertex.
    fn starts_free_halfedge(&self, start: Handle<HalfEdge>) -> Result<bool, TopologyError> {
        let mut at = start;
        for _ in 0..=self.halfedges.len() {
            let halfedge = self.halfedges.get(at)?;
            if halfedge.parent_loop().is_none() {
                return Ok(true);
            }
            at = self.halfedges.get(halfedge.prev)?.twin;
            if at == start {
                return Ok(false);
            }
        }
        Err(TopologyError::StaleHandle)
    }
}

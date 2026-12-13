//! Operators that remove a face and leave an open boundary, and put one back.
//!
//! The removed face's halfedges are kept and become free, in the same cycle,
//! so nothing is renumbered and the inverse is exact. They keep the
//! Euler-Poincaré formula true with the boundary count `B`, and, like the
//! classic operators, either succeed or leave the body as it was.

use crate::entities::HalfEdgeSide;
use crate::{Body, Face, FaceGeometry, HalfEdge, Handle, Loop, LoopBoundary, TopologyError};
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

    /// The inverse of [`remove_face`](Self::remove_face): puts a new face on
    /// the cycle of free halfedges that `boundary` is in. F+1, L+1, B-1.
    /// `geometry.pcurves[k]` goes on the k-th halfedge from `boundary` along
    /// `next`, and the new loop names `boundary`. The face is in the shell of
    /// the face beside `boundary`, last in its list, has no holes, and has
    /// its sense set to `true`: set it with
    /// [`set_face_sense`](Self::set_face_sense). No geometry is checked.
    ///
    /// Fails, with the body as it was, with [`TopologyError::StaleHandle`],
    /// [`TopologyError::NotFreeHalfEdge`] if `boundary` is on a face,
    /// [`TopologyError::WrongPcurveCount`] unless `geometry.pcurves` has one
    /// p-curve for each halfedge of the cycle, or
    /// [`TopologyError::ArenaFull`] or [`TopologyError::IdsExhausted`] if the
    /// loop and the face cannot both be made (two IDs are needed; one that
    /// was used is not given back).
    pub fn cap_boundary(
        &mut self,
        boundary: Handle<HalfEdge>,
        geometry: FaceGeometry,
    ) -> Result<Handle<Face>, TopologyError> {
        if self.halfedges.get(boundary)?.parent_loop().is_some() {
            return Err(TopologyError::NotFreeHalfEdge);
        }
        let cycle = self.next_cycle(boundary)?;
        for &handle in &cycle {
            if self.halfedges.get(handle)?.parent_loop().is_some() {
                return Err(TopologyError::NotFreeHalfEdge);
            }
        }
        if geometry.pcurves.len() != cycle.len() {
            return Err(TopologyError::WrongPcurveCount);
        }
        // The face on the other side of the first edge, which is where the
        // cap belongs.
        let beside = self.halfedges.get(self.halfedges.get(boundary)?.twin)?;
        let shell = self
            .faces
            .get(self.loops.get(beside.require_loop()?)?.face)?
            .shell;

        let face = self.faces.next_handle()?;
        let outer = self.loops.insert(Loop {
            face,
            boundary: LoopBoundary::HalfEdges(boundary),
        })?;
        let inserted = self.faces.insert(Face {
            shell,
            outer,
            inner: Vec::new(),
            surface: geometry.surface,
            same_sense: true,
        });
        if let Err(error) = inserted {
            self.loops.remove(outer)?;
            return Err(error);
        }
        for (handle, pcurve) in cycle.into_iter().zip(geometry.pcurves) {
            self.halfedges.get_mut(handle)?.side = HalfEdgeSide::OnFace {
                parent_loop: outer,
                pcurve,
            };
        }
        self.shells.get_mut(shell)?.faces.push(face);
        Ok(face)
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

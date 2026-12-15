//! Moving a body by a rotation and a translation.

use crate::{Body, TopologyError};
use geometry::{GeometryError, RigidTransform};
use numeric::Tolerance;
use std::collections::HashMap;
use std::sync::Arc;

/// The model extent the tolerance is meant for, as a multiple of the linear
/// tolerance: the dynamic range of docs/design.md.
const DYNAMIC_RANGE: f64 = 1e11;

impl Body {
    /// Moves every vertex, curve and surface of the body by `transform`.
    ///
    /// Everything else stays: the structure, every handle and ID, the kind,
    /// the tolerances stored on vertices and edges, and the p-curves, which
    /// are in their surfaces' parameters and a rigid move keeps those. Faces
    /// that shared one surface still share one.
    ///
    /// Every coordinate of every moved vertex must be strictly less than
    /// `1e11 * tolerance.linear()` from the origin: the dynamic range of the
    /// tolerance model, past which rounding eats into the guard band that
    /// keeps apart points meant to be apart. The limit is the `f64` product,
    /// rounded; with the default `1e-5` it is `1000000.0000000001`. Exactly at
    /// it is refused. It is on where the body lands, not on the size of the
    /// translation. Curves and surfaces are not held to it, since a surface
    /// may run past the faces on it.
    ///
    /// Fails with [`TopologyError::TooFarFromOrigin`] if a moved vertex is at
    /// or past the limit, or if a curve or surface cannot be moved, which
    /// [`Curve::moved`](geometry::Curve::moved) and
    /// [`Surface::moved`](geometry::Surface::moved) report only for a result
    /// too large for an `f64`. Every moved position and shape is made before
    /// any is stored, so on failure the body is as it was.
    pub fn transform(
        &mut self,
        transform: &RigidTransform,
        tolerance: Tolerance,
    ) -> Result<(), TopologyError> {
        let too_far = |_: GeometryError| TopologyError::TooFarFromOrigin;
        let limit = DYNAMIC_RANGE * tolerance.linear();

        let mut positions = Vec::with_capacity(self.vertices.len());
        for (handle, vertex) in self.vertices.iter() {
            let p = transform.apply_point(vertex.position).map_err(too_far)?;
            if ![p.x, p.y, p.z].iter().all(|c| c.abs() < limit) {
                return Err(TopologyError::TooFarFromOrigin);
            }
            positions.push((handle, p));
        }

        // Keyed by the shape's address, so that edges or faces that shared a
        // shape share its moved copy.
        let mut moved_curves = HashMap::new();
        let mut curves = Vec::with_capacity(self.edges.len());
        for (handle, edge) in self.edges.iter() {
            let key = Arc::as_ptr(&edge.curve).cast::<()>();
            let curve = match moved_curves.get(&key) {
                Some(curve) => Arc::clone(curve),
                None => {
                    let curve = edge.curve.moved(transform).map_err(too_far)?;
                    moved_curves.insert(key, Arc::clone(&curve));
                    curve
                }
            };
            curves.push((handle, curve));
        }

        let mut moved_surfaces = HashMap::new();
        let mut surfaces = Vec::with_capacity(self.faces.len());
        for (handle, face) in self.faces.iter() {
            let key = Arc::as_ptr(&face.surface).cast::<()>();
            let surface = match moved_surfaces.get(&key) {
                Some(surface) => Arc::clone(surface),
                None => {
                    let surface = face.surface.moved(transform).map_err(too_far)?;
                    moved_surfaces.insert(key, Arc::clone(&surface));
                    surface
                }
            };
            surfaces.push((handle, surface));
        }

        // Every handle was just read from a live store, so none of these
        // lookups fails, and nothing is written before all are made.
        for (handle, position) in positions {
            self.vertices.get_mut(handle)?.position = position;
        }
        for (handle, curve) in curves {
            self.edges.get_mut(handle)?.curve = curve;
        }
        for (handle, surface) in surfaces {
            self.faces.get_mut(handle)?.surface = surface;
        }
        Ok(())
    }
}

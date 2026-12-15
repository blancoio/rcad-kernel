//! Moving a body by a rotation and a translation.

use crate::{Body, TopologyError};
use geometry::RigidTransform;
use numeric::Tolerance;

impl Body {
    /// Moves the body by `transform`. Not written yet.
    pub fn transform(
        &mut self,
        _transform: &RigidTransform,
        _tolerance: Tolerance,
    ) -> Result<(), TopologyError> {
        Ok(())
    }
}

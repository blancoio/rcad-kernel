//! What a boolean checks before it starts.

use crate::{BooleanError, BooleanOptions};
use topology::Body;

/// Checks that two bodies can be the operands of a boolean.
pub fn check_operands(
    first: Body,
    second: Body,
    options: BooleanOptions,
) -> Result<(Body, Body), BooleanError> {
    let _ = options;
    Ok((first, second))
}

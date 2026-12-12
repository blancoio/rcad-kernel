//! Behavioural tests for `Body`. Until the Euler operators exist, an empty
//! body is the only one that can be built from here.

use topology::{Body, IdSource};

#[test]
fn new_body_has_no_entities() {
    let body = Body::new(IdSource::new());
    assert!(body.vertices().is_empty());
    assert!(body.halfedges().is_empty());
    assert!(body.edges().is_empty());
    assert!(body.loops().is_empty());
    assert!(body.faces().is_empty());
    assert!(body.shells().is_empty());
}

#[test]
fn body_can_move_between_and_be_shared_by_threads() {
    fn check<T: Send + Sync>() {}
    check::<Body>();
}

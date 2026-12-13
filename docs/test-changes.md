# Test changes

Why existing tests were changed. Newest last.

## Task 7 — 2026-12-12

`new_body_has_no_entities` in `crates/topology/tests/body.rs` now calls
`Body::new(IdSource::new())`, because a body takes its IDs from a source and
`Body::new()` no longer exists. In `crates/topology/src/body.rs`, the inline
test seed `seed` also takes an `IdSource`, and its callers pass one. These are
signature changes only. `twins_can_share_a_face` gains assertions that every
entity ID in two bodies sharing a source is distinct. No assertion was weakened
or removed.

## Task 10 — 2026-12-12

`check` in `crates/topology/tests/euler.rs` now also calls `Body::validate`, as
the design asks for every sequence of Euler operators. Its own assertions are
unchanged, so each checks the other.

## Fix misleading KVFS and KEV refusals — 2026-12-12

`shell_with_another_loop_is_not_killed` in `crates/topology/src/euler.rs`
expected `ShellHasOtherLoops` for a face with a hole as well as for a shell with
a second face. The first case now expects `FaceHasOtherLoops`; the second expects
`ShellHasOtherFaces`, which replaces `ShellHasOtherLoops`. The assertions about
what is refused are unchanged; only the error named is more accurate.

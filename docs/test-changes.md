# Test changes

Why existing tests were changed. Newest last.

## Task 10 — 2026-12-12

`check` in `crates/topology/tests/euler.rs` now also calls `Body::validate`, as
the design asks for every sequence of Euler operators. Its own assertions are
unchanged, so each checks the other.

# Decisions

## PR #11 — 2026-09-13

Chose to nest crates under `crates/` rather than the repo root, and to
declare `version`/`edition`/`publish` once in `[workspace.package]` with
each crate inheriting via `.workspace = true`. Rejected declaring these
per-crate, which duplicates across the ~7 crates the workspace will
eventually hold.

`cargo-deny`'s `[licenses] private = { ignore = true }` does not exempt a
crate just for being a local workspace member — it keys off `publish =
false` in the crate's manifest. Set `publish = false` on `[workspace.package]`
explicitly rather than assuming workspace membership implies "private" to
the tool. Confirmed by installing `cargo-deny` locally and re-running
`cargo deny check licenses` before and after: the `private.ignore` setting
alone left all three crates failing as unlicensed.

## PR #18 — 2026-09-14

`Tolerance::is_parallel` treats antiparallel directions (angle within
angular tolerance of π, not just of 0) as parallel. Rejected: only
angle-near-zero counting as parallel. For most CAD purposes a line and its
reversed direction are the same line, so a reversed edge/tangent shouldn't
read as "not parallel" to call sites built on `is_parallel`. Parasolid's
angular precision is the source of the `1e-11` tolerance value; the
antiparallel decision itself is ours, not something their docs state.

`Tolerance::new` returns a `ToleranceError` local to the `numeric` crate,
not a shared kernel-wide error type. Rejected: defining a shared error type
now. This is the first fallible API in the codebase, so there's no second
data point yet for what a shared "typed kernel error" needs to represent —
guessing its shape from one caller risks designing it around the wrong
case. Revisit once `geometry` or `topology` need their own fallible
constructors and a real common shape is visible.

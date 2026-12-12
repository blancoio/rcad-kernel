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

## PR #3 — 2026-12-11

Parameter domains are always finite, so `Line` and `Plane` are bounded.
Rejected: infinite domains, which put infinities into bounding boxes.

Domain checks are exact and callers clamp. Rejected: applying the linear
tolerance, which is a length and has no fixed meaning in parameter space.

`derivatives` returns every order up to the one requested, capped at 16 in
the shared containers. Rejected: no cap, where a bad order from an FFI caller
panics or exhausts memory; and a cap per shape, which a new shape can forget.

`Surface::normal` follows `S_u × S_v`. Rejected: always outward from solid
material, which depends on the face using the surface.

`Line` and `Plane` parameters are distances in mm, with directions
normalized. Rejected: letting the direction's length scale the parameter.

`Line` and `Plane` reject a length or side below linear tolerance at
construction. Rejected: accepting them and leaving `validate()` to find them.

`GeometryError` is local to `geometry`. Rejected: a shared kernel error
type, revisited as the `Tolerance` entry asked; two crates' errors still have
no variant in common.

## PR #4 — 2026-12-11

Seams are explicit, as in OpenCascade: a full `Cylinder` has an ordinary
closed `u` domain, parameters never wrap, and a face going all the way round
has a seam edge used once from each side. Rejected: avoiding seams, as ACIS
does, which gives the lateral face two boundary loops with neither of them
the outer one, and makes every parameter-space operation handle wrapping.
Both halfedges of a seam lie on one face, so p-curves must be per halfedge.

There is no `Arc` type. An arc is a `Circle` whose domain is shorter than a
full turn, as a `Line` is a bounded segment, so code that needs to know
whether a circle is closed must look at its domain, not its type. Rejected: a
separate `Arc`, which would duplicate every method to differ only in its
domain. Cheap to reverse: an `Arc` wrapping a `Circle` can be added without
changing existing callers.

`Circle`'s parameter, and `Cylinder`'s `u`, is an angle in radians. Rejected:
arc length in mm, as `Line` uses, which makes a full turn depend on the
radius. Expensive to reverse once p-curves are written in these parameters.

A radius, arc length or height below linear tolerance is rejected at
construction, and exactly at it is accepted, as for `Line` and `Plane`.
Rejected: a minimum angle for arcs, since whether an arc's ends are distinct
points depends on its length.

Angular domains may start anywhere but cover at most one turn, checked as
`end > start + TAU`. Rejected: `length() > TAU`, where rounding rejects some
full turns, and a tolerance on the angle.

## PR #6 — 2026-12-11

P-curves get their own 2D curve type, as task 6a after the halfedge types.
Rejected: building it before task 6, which would hold up topology; task 6 only
has to decide where p-curves are stored. Rejected: reusing the 3D `Curve` with
`z = 0`, which lets a parameter-space curve pass for a model-space one.

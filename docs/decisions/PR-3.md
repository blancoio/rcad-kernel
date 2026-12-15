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


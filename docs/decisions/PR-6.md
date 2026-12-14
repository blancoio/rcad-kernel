## PR #6 — 2026-12-11

P-curves get their own 2D curve type, as task 6a after the halfedge types.
Rejected: building it before task 6, which would hold up topology; task 6 only
has to decide where p-curves are stored. Rejected: reusing the 3D `Curve` with
`z = 0`, which lets a parameter-space curve pass for a model-space one.


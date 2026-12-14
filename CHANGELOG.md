# Changelog

What landed on `gpullela/dev`, newest first: one line per merged PR. The reasons
behind a change, what was rejected and what would reverse it, are in
[docs/decisions.md](docs/decisions.md), under the same PR number.

Every PR into `gpullela/dev` adds its own line here. Earlier history is in
`docs/decisions.md` and the git log.

## Unreleased

- #248 — P4-17 part 1: `sweep(profile, path, rule, limits, tolerance)` places a profile along a path by P4-16's frames and lofts through it to a tolerance, with `SweepLimits`, `Sweep`, `SweepStop`; new `ConstructError::Frame` and `SweepToleranceNotMet`; `FrameError` is now `#[non_exhaustive]` (the fold refusal and the plan tick are part 2).
- #247 — S8a: `validate()` judges loops of lines, arcs and ellipse arcs by signed area; new `Circle2::chord_area`, `Ellipse2::chord_area`, `Fault::LoopTooThin` (task S8 stays open for splines, S8b); two half-disc tests now expect the judgement.
- #246 — G6 part 1: `Sphere` in `geometry`, a surface with an exact bounding box and the pole rule for its normal; new `GeometryError::LatitudeOutOfRange` (records, STEP refusal and the whole-sphere body come later; task G6 stays open).
- #245 — B6: `export_body` picks the model by the body's kind (solid: `MANIFOLD_SOLID_BREP`, sheet: `SHELL_BASED_SURFACE_MODEL`) and the shell by free halfedges (`OPEN_SHELL` with, `CLOSED_SHELL` without); an open box is no longer written as a closed solid; two new golden files, `one_sided_square.stp` and `open_box.stp`. No public name changes.
- #244 — P4-15 part a: `loft_with_ends` with `LoftEnd`, `EndDerivatives`, `LoftEnds` (derivatives at a loft's outer ends); new `ConstructError` variants `EndOnPoint`, `TooManyEndDerivatives` (task P4-15 stays open for part b).
- #243 — P4-12: splitting sections at matching points: `split_sections_at`, `MatchPoint`, `MatchPoints` (`#[non_exhaustive]`) and new `ConstructError` variants.
- #241 — P4-20: the genus operator: `kill_face_make_handle`, `make_face_kill_handle` and four new `TopologyError` variants.
- #242 — `CHANGELOG.md` added, linking `docs/decisions.md` for the reasons.
- #240 — P4-14: the sharp-section smoothness check uses `tangent_mismatch`; task ticked (tests only).
- #239 — `CollapsedSides` is `#[non_exhaustive]`, built with `CollapsedSides::new` (breaking for struct literals).
- #236 — P4-11: lining up sections: `LineUpOptions`, `LinedUp`, `SectionChange`, `StartMove`, all `#[non_exhaustive]`.
- #238 — P4-13 parts 2-3 and P4-14: lofts and sharp sections: `loft`, `loft_sections`, `Loft` (one value, `pieces()`), `LoftPiece`, `LoftOptions`.
- #235 — T1 part 2: linear tolerance on vertices and edges; `VertexRecord` and `EdgeRecord` gain a public `tolerance` field (breaking for struct literals).
- #237 — P4-13 part 1: `Parameterization::parameters_from_distances`.
- #234 — STEP: open shells.

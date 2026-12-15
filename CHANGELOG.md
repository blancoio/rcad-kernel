# Changelog

What landed on `gpullela/dev`, newest first: one line per merged PR, written
once per release from the merged PRs. The reasons behind a change, what was
rejected and what would reverse it, are in `docs/decisions/PR-<number>.md`
under the same PR number (earlier entries too). Breaking changes are marked
**Breaking**.

PRs into `gpullela/dev` do not touch this file: the release's docs PR writes it.
Earlier history is in `docs/decisions/` and the git log.

## Unreleased

## Release 4 — 2026-12-15

- #274 — tests only: an over-long knot multiplicity in a STEP spline is refused by its own check (`import_spline_curves.rs`); two sweep checks at an exact tie are recorded in `docs/enhancements.md`.
- #272 — freeze fix, tests only: both edges of the largest weight `NurbsCurve2::chord_area` accepts are pinned; its doc comment now gives the range the code accepts, `[2^-973, 2^968)` (it said `2^-970` to `2^970`).
- #271 — freeze fix: when a shell or body misses its error target, `MeasureError::ErrorNotReached` now carries the sum of every face's best measure instead of one face's, and a face's best measure is the one of smallest error, not the last tried. **Behaviour change** in the error payload only; a body still fails when any face misses its equal share of the target, even if the summed error meets the whole target (see `docs/enhancements.md`).
- #268 — S5 part one (**experimental**, as #259): `step` reads `B_SPLINE_CURVE_WITH_KNOTS` (and the rational combined instance) as edge curves on planes; `NurbsCurve::pcurve_on_plane` is now public; `step` depends on `nurbs` (in the workspace). A clamped closed spline with its vertex inside is refused as `Unsupported` (task S5 stays open).
- #267 — `docs/plan.md` (protected, at GP's request): S8 unticked, S8a and S8b ticked; no code.
- #266 — S8b: `validate()` judges loops with spline p-curves; new `NurbsCurve2::chord_area`. **Behaviour change:** bodies whose spline loops were skipped can now fail with `Fault::LoopTooThin`; a spline whose area cannot be computed counts as too thin. `nurbs` is now a regular dependency of `topology` (in the workspace). One existing test now expects `LoopTooThin`.
- #265 — tests only: 8 loft end and neighbour tests salvaged from `aws/loft-end-neighbour`, in `crates/construct/tests/loft_neighbour_ported.rs`.
- #264 — P5-9: `test_bodies::measure` (`face_integral`, `area`, `volume`, `solid_angle`, `solid_angle_within`, `contains`, `BUDGET`, `OracleError`) in the test-support crate; an independent measure of a body for checking booleans. Not kernel API.
- #263 — M1 part 2: `Body::volume`, `Body::shell_volume`, `Body::face_volume`; new `MeasureError::NoVolume` (task M1 stays open).
- #262 — README links point at `oakprow-labs`.
- #261 — P4-17 part 2: `sweep` refuses a swept surface that would fold, with new `ConstructError::SweepFolds { parameter, extent_ratio }`; P4-17 ticked. Two test fixtures in `sweep_boundaries.rs` scaled down.
- #260 — tests only: hand-typed attribute order of the four STEP spline entities (`export_spline_entities.rs`).
- #259 — S4 (**experimental**: not yet verified against the published ISO 10303-242; use at your own risk): `export_body` writes splines (`B_SPLINE_CURVE_WITH_KNOTS`, `B_SPLINE_SURFACE_WITH_KNOTS`, rational combined instances); no public name changes. Three tests that expected the refusal now expect the body to be written. The entity order is confirmed against STEPcode's copy of the AP242 schema (docs/decisions/PR-259.md).
- #258 — P5-4: `nearest_point` on `Line`, `Plane`, `Circle`, `Ellipse` and `Cylinder`, with `CurveNearest` and `SurfaceNearest` (`#[non_exhaustive]`). **Breaking** for an exhaustive `match`: `GeometryError::AmbiguousNearest { point }` (the enum is not `#[non_exhaustive]`).
- #257 — V2: STEP several pieces, both ways: several solids or surface models in one representation import as one body, and export writes one item per shell. `ExportError::MultipleShells` is no longer returned (kept); `ImportError::MultipleShells` reads "lists a shell more than once". `a_body_with_two_shells_is_refused` now expects `SolidWithoutVolume`.
- #256 — decisions: the 173 earlier entries moved from `docs/decisions.md` into `docs/decisions/` (one file each); `CLAUDE.md` and `CONTRIBUTING.md` updated (owner rule files); comments that cited `decisions.md` cite the entry's file.
- #255 — `CLAUDE.md` (decisions log) and `CONTRIBUTING.md` point at `docs/decisions/` (owner rule files).
- #254 — decisions: one file per PR under `docs/decisions/PR-<number>.md`; two entries from the initial commit retitled.
- #253 — B7 part 1: `square_sheet()` is one-sided; `is_sheet` and `can_enclose_alone` are gone. **Breaking:** new `ExportError::SolidWithoutVolume`, and `ExportError` is now `#[non_exhaustive]`; export refuses a solid whose faces are all parallel planes. Existing fixture and test names changed (see `docs/test-changes.md`); B7 stays open.
- #252 — G4 part 1: `geometry::closed_form_pcurve` for lines, circles and ellipses on a plane, rulings and circles on a cylinder (task G4 stays open).
- #251 — X2: STEP import reads the file's units (SI metre with any prefix, or a conversion-based unit) and scales lengths to millimetres; stricter: several length or angle units are refused. Import time of a many-context file is no longer quadratic. Task ticked; one test renamed.
- #250 — P4-15 part b: `end_derivatives_from_surface`, `EndSurfaceOptions` (`#[non_exhaustive]`), and new `ConstructError` variants `PathCountMismatch`, `SectionOffSurface`; measured bounds in `docs/enhancements.md` for GP (P4-15 ticked afterwards).
- #249 — M1 part 1: `Body::face_area`, `Body::shell_area`, `Body::area`, with `Measure`, `MeasureOptions` and `MeasureError` (all `#[non_exhaustive]`).
- #248 — P4-17 part 1: `sweep`, `SweepLimits` (no `Default`), `Sweep`, `SweepStop`; new `ConstructError` variants `Frame` and `SweepToleranceNotMet`; `FrameError` is now `#[non_exhaustive]` (**breaking** for an exhaustive match).
- #247 — S8a: `validate()` judges loops of lines, arcs and ellipse arcs by signed area; new `Circle2::chord_area`, `Ellipse2::chord_area`, `Fault::LoopTooThin` (task S8 stays open for splines, S8b); two half-disc tests now expect the judgement.
- #246 — G6 part 1: `Sphere` in `geometry`, a surface with an exact bounding box and the pole rule for its normal; new `GeometryError::LatitudeOutOfRange` (records, STEP refusal and the whole-sphere body come later; task G6 stays open).
- #245 — B6: `export_body` picks the model by the body's kind (solid: `MANIFOLD_SOLID_BREP`, sheet: `SHELL_BASED_SURFACE_MODEL`) and the shell by free halfedges (`OPEN_SHELL` with, `CLOSED_SHELL` without); an open box is no longer written as a closed solid; two new golden files, `one_sided_square.stp` and `open_box.stp`. No public name changes.
- #244 — P4-15 part a: `loft_with_ends` with `LoftEnd`, `EndDerivatives`, `LoftEnds` (derivatives at a loft's outer ends); new `ConstructError` variants `EndOnPoint`, `TooManyEndDerivatives` (task P4-15 stays open for part b).
- #243 — P4-12: splitting sections at matching points: `split_sections_at`, `MatchPoint`, `MatchPoints` (`#[non_exhaustive]`) and new `ConstructError` variants.
- #241 — P4-20: the genus operator: `kill_face_make_handle`, `make_face_kill_handle` and four new `TopologyError` variants.
- #242 — `CHANGELOG.md` added.
- #240 — P4-14: the sharp-section smoothness check uses `tangent_mismatch`; task ticked (tests only).
- #239 — `CollapsedSides` is `#[non_exhaustive]`, built with `CollapsedSides::new` (**breaking** for struct literals).
- #236 — P4-11: lining up sections: `LineUpOptions`, `LinedUp`, `SectionChange`, `StartMove`, all `#[non_exhaustive]`.
- #238 — P4-13 parts 2-3 and P4-14: lofts and sharp sections: `loft`, `loft_sections`, `Loft` (one value, `pieces()`), `LoftPiece`, `LoftOptions`.
- #235 — T1 part 2: linear tolerance on vertices and edges; `VertexRecord` and `EdgeRecord` gain a public `tolerance` field (**breaking** for struct literals).
- #237 — P4-13 part 1: `Parameterization::parameters_from_distances`.
- #234 — B5: STEP imports open shells as sheets: a `SHELL_BASED_SURFACE_MODEL` is a sheet (it was a solid), and an edge used once in an `OPEN_SHELL` gets a free halfedge (it was `EdgeNotPaired`). One test renamed, one changed.
- #231 — CI: rustdoc with warnings as errors, and a `test (release)` job (protected workflow, GP's yes).

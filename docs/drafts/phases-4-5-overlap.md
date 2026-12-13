> Note (2026-12-12): phase 1 and phase 2 are done, phase 3 has tasks 21 and 23 done, and the STEP track has task 34 done. Statements below about open phase 2 tasks, or the face-sense choice being pending, are out of date: task 20 chose a per-face `same_sense` flag (`Face::same_sense`, `Body::set_face_sense`). See docs/STATUS.md.

# Phases 4 and 5: where the two drafts overlap

The [phase 4](phase-4.md) and [phase 5](phase-5.md) briefs were written in
parallel by two planners who could not see each other's work. Neither is
approved. These are the points to settle before either becomes tasks in
plan.md.

- **Who creates `kernel`.** Phase 4 task 57 and phase 5 task 70 both create
  it. Suggestion: 57 creates it; 70 creates only `intersect`.
- **Reversal.** Phase 4 task 39 reverses curves and surfaces. Phase 5 task 81
  reverses a face. 81 should depend on 39 and task 20, and reuse 39's
  surface flip.
- **Sphere, cone, torus.** Phase 4 (Q4) and phase 5 (task 113) both assume
  they arrive later, and neither plans them. They need a home, probably a
  short geometry track between phases 3 and 4.
- **Exact conics to NURBS.** Phase 4 task 38 converts `Line` and `Circle`.
  Phase 5 task 73 adds `Ellipse`, which 38 should then cover too.
- **Per-entity tolerance** (phase 5 task 78) changes `validate()` and the
  record format. Phase 4's bodies would be built before it exists, so
  consider moving it earlier, into phase 4's topology wave (54-56).
- **Body transform** (phase 5 task 80) is also useful to phase 4's tests and
  to the STEP track. It could move earlier.
- **Task 20 (face sense)** is done: a per-face `same_sense` flag, so reversing
  a face flips the flag.
- **Citations.** Both planners listed papers from memory without opening
  them. Each must be checked against its text before it goes in
  decisions.md.

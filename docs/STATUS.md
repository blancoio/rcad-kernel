# Status

Every pull request into `main` updates this file. Keep one short line per item.
The task checklist is [plan.md](plan.md). How to use the kernel as it
stands is in [usage.md](usage.md).

## Milestones

- [x] Phase 1, scaffolding, primitives and structure: 17 of 17 tasks done
- [ ] Phase 2, exact arithmetic: 5 of 6 tasks done. Orientation and vertex
  coincidence are exact, and `validate()` and `Line::between` agree on
  coincidence, and the audit of `f64` comparisons found none to move;
  next: a loop-winding check
- [ ] Phase 3, NURBS and fitting: 2 of 14 tasks done. Shapes can report
  breaks and one-sided derivatives, and an undefined normal is decided by
  one rule; next: scaled shape checks, the records crate
- [ ] STEP track, AP242 export and import: 1 of 4 tasks done. The `step`
  crate writes Part 21 files with an AP242 header and units context; next:
  exporting analytic bodies
- [ ] Later phases: not yet broken into tasks. Phases 4 and 5 have draft
  briefs in docs/drafts/, not approved

## Latest numbers

- 533 tests pass with `cargo test --all-features --workspace`, which CI runs.

## In progress

See the [open pull requests](https://github.com/blancoio/rcad-kernel/pulls).

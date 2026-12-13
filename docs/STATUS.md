# Status

Every pull request into `main` updates this file. Keep one short line per item.
The task checklist is [plan.md](plan.md). How to use the kernel as it
stands is in [usage.md](usage.md).

## Milestones

- [x] Phase 1, scaffolding, primitives and structure: 17 of 17 tasks done
- [ ] Phase 2, exact arithmetic: 1 of 6 tasks done. Scope settled; next:
  exact orientation and coincidence, then a loop-winding check
- [ ] Phase 3, NURBS and fitting: 0 of 13 tasks done. Planned, not started:
  spline curves and surfaces, and fitting splines to points
- [ ] STEP track, AP242 export and import: 0 of 4 tasks done. Planned,
  not started: analytic bodies first, splines after phase 3
- [ ] Later phases: not yet broken into tasks

## Latest numbers

- 318 tests pass with `cargo test --all-features --workspace`, which CI runs.

## In progress

See the [open pull requests](https://github.com/blancoio/rcad-kernel/pulls).

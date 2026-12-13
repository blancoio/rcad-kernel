# Status

Every pull request into `main` updates this file. Keep one short line per item.
The task checklist is [plan.md](plan.md). How to use the kernel as it
stands is in [usage.md](usage.md).

## Milestones

- [x] Phase 1, scaffolding, primitives and structure: 17 of 17 tasks done
- [ ] Phase 2, exact arithmetic: 2 of 6 tasks done. Orientation is exact;
  next: exact coincidence, then a loop-winding check
- [ ] Phase 3, NURBS and fitting: 1 of 14 tasks done. Records will move to
  their own crate and `nurbs` will be a crate; breaks and undefined normals
  are in progress
- [ ] STEP track, AP242 export and import: 0 of 4 tasks done. Planned,
  not started: analytic bodies first, splines after phase 3
- [ ] Later phases: not yet broken into tasks

## Latest numbers

- 332 tests pass with `cargo test --all-features --workspace`, which CI runs.

## In progress

See the [open pull requests](https://github.com/blancoio/rcad-kernel/pulls).

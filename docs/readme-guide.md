# README guide

How README.md is laid out and written, so changes keep it consistent. Change
this guide in the same PR as any change to that layout.

## Purpose

The README is the front page. A reader should learn three things in under a
minute: what rcad is, what works today, and how to try it. Detail belongs in
docs/: [usage.md](usage.md) for the API, [STATUS.md](STATUS.md) for progress,
[plan.md](plan.md) and [design.md](design.md) for where it is going. Link to
them rather than copy them.

## Sections, in order

1. **Header.** Centred block with:
   - the name;
   - a one-line description;
   - badges: CI, licence, Rust edition, status;
   - a row of doc links.
2. **Warning callout** (`> [!WARNING]`) saying the project is experimental.
   Remove it only when the owner says rcad is ready for use.
3. **Pitch.** One paragraph on what rcad is, then a short bold-led list of
   principles. Each principle must be true of the code today.
4. **At a glance.** A feature table with these markers:
   - ✅ done;
   - 🚧 in progress: at least one task merged or under way;
   - 🔜 planned with tasks, none started;
   - 💤 later, not yet decomposed.

   Third column: the phase or track it belongs to.
5. **Status.** What works today, what is experimental and what is not
   there yet, in a few lines, then the current focus. A table of areas, each
   marked Works (everything planned for it so far is coded), Mostly works
   (coded, with named holes), Partial (some of it, but not its main
   operation) or Missing (no user-facing operation yet), with a short note.
   Then the progress map, one square per feature, between the
   `progress-map` markers, and a link to [PROGRESS.md](PROGRESS.md) for the
   evidence, the score and the known gaps.
6. **A first body.** One small Rust example, run as a doctest (see below).
7. **Try the examples.** Commands for the runnable examples, each in its own
   `bash` block, followed by their real output in a `text` block.
8. **How it fits together.** A Mermaid diagram of the crates and their
   dependencies, the crate table, and the planned crates.
9. **Roadmap.** A Mermaid diagram of phases and tracks, with arrows for real
   dependencies only, plus one or two lines on what can run in parallel.
10. **Building and testing.** The exact commands CI runs, each in its own
   `bash` block.
11. **Contributing and licence.**

## Rules

- **Code that runs.** Every Rust block in the README is a doctest, hooked in
  by `#[doc = include_str!("../../../README.md")]` in
  `crates/topology/src/lib.rs`. Untagged and `rust` blocks are compiled and
  run. Mark anything that is not Rust (`bash`, `text`, `mermaid`). After
  changing the example, break one assertion and check that the doctest fails.
- **Output is real.** Paste output from an actual run. If it is shortened,
  say so in the text before it.
- **Keep the example short.** At most about 40 lines. Longer walkthroughs
  go in usage.md, which also runs as doctests.
- **Update with the work.** When a task changes what works, the same PR
  updates the feature table and, if needed, the diagrams. When a phase
  starts, its row and its roadmap node get 🚧. When it completes, both get
  ✅.
- **Progress comes from PROGRESS.md.** A feature's state is written only in
  the table in [PROGRESS.md](PROGRESS.md), and each rests on a cited test.
  `crates/topology/tests/progress_map.rs` works the map and the score out
  from that table and fails if the README's map or PROGRESS.md's score
  differs; its message gives the text to paste. When a PR changes what a
  feature does or how it is tested, it updates the row, the map, and the
  area's line in the Status table if that changes too.
- **No numbers that go stale.** Test counts, task tallies and the
  progress score live in STATUS.md and PROGRESS.md, not here. For live
  progress, link to STATUS.md on `gpullela/dev`, where work lands first.
- **Renders on GitHub.** Use only GitHub-flavoured Markdown: tables,
  callouts, Mermaid, and plain HTML for centring. No images that need
  hosting outside the repository.
- **Prose style.** Plain and short. Present tense for what exists, future
  for what is planned, and never describe planned work as done.

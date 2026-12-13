# A wgpu layer over tessellation (draft)

> **Draft. Not approved.** docs/design.md and docs/plan.md change only when the
> owner approves the text. Task labels (`W-*`) are provisional, not plan
> numbers. design.md lists rendering as a non-goal today, so nothing here can
> start before question W-Q1 is answered.

Refreshed on 2026-12-13 against `gpullela/dev` at `868ea88`. First written
against `main` at `86ab0bf`. What this file needs from [phase-7.md](phase-7.md)
(the mesh) and [phase-6.md](phase-6.md) (naming and change reports) is in
section 8, with the tasks that meet it.

"(source to confirm)" marks a claim not checked against a published source.
Facts about wgpu and WebGPU are in section 10, with how and when each was
checked.

## 1. Where things stand

**What exists.** No mesh and no rendering code. The workspace has eleven crates:
`numeric`, `geometry`, `records`, `nurbs`, `fit`, `topology`, `step`,
`construct`, `kernel`, and the test-support crates `shape-checks` and
`test-bodies`. `tessellate` and `mesh-files` are planned, not started. Phase 4
has 7 of 34 tasks done and the shared tracks 6 of 35 (plan.md's ticked boxes).
`topology` gives each entity a `StableId`, a non-zero `u64` unique among bodies
that share one `IdSource`. The kernel builds with no third-party code unless
`serde` is turned on.

**What design.md now decides** (PR #113). Meshing runs on the CPU in `f64`, and
is adaptive. Each edge is divided once, so a solid's mesh is closed. Each
triangle, edge line and point carries a stable ID. No wgpu type appears in any
kernel crate, `tessellate` included. The first stage, planes and cylinders with
STL, runs beside phase 4. The render layer itself is still open: decisions.md's
entry for PR #113 says so.

**CI today.** `check` (Linux), `test` on macOS and Windows, `test-i686`, library
builds for `wasm32-unknown-unknown`, `aarch64-unknown-linux-gnu` and
`aarch64-apple-ios`, and `deny`. All use `--all-features`.

**Goal.** A Rust crate, here called `render` (the owner decides names), that
takes the meshes `tessellate` produces, puts them on the GPU with
[wgpu](https://docs.rs/wgpu), draws faces and edges, and says which face or edge
is under a pixel. A host application supplies the window and calls it.

**First version.** Whole bodies, opaque faces in one lit colour per entity, B-rep
edges as lines of constant pixel width, picking of faces and edges, highlighting.

**Non-goals.**
- Windows, surfaces, event loops, camera controls, gizmos, text, scene files.
- Photorealism: textures, shadows, physically based materials.
- Changing a body. The crate reads meshes and never sees a `Body`.
- WebGL2. It has no storage buffers (F6), and it would be a second shader path
  to test.
- Tessellating on the GPU (W-Q4).

## 2. Decisions

Each is proposed. D1 and D2 are the owner's, as W-Q1 and W-Q2.

| # | Chosen | Rejected |
|---|---|---|
| D1 | A layer above `tessellate`. No kernel crate depends on it | wgpu behind a feature of `tessellate`. CI uses `--all-features`, so every job would build it |
| D2 | This repository, in a Cargo workspace of its own, `render/` | A member of the kernel's workspace: seven CI jobs would build wgpu. A separate repository: the mesh type will still change, and each change would need two PRs |
| D3 | The caller passes its own `wgpu::Device`, `Queue` and target view. The crate re-exports `wgpu`, so both sides use one version | Owning the device and window. That pulls in a windowing crate and rules out embedding in another renderer |
| D4 | wgpu features chosen by name: `std`, `wgsl`, `vulkan`, `metal`, `dx12`, `webgpu` | The defaults, which add `gles`, a best-effort backend we would not test (F3) |
| D5 | One `f64` origin per body. Vertices are `f32` offsets from it | `f32` world coordinates. See section 3 |
| D6 | 32-bit float depth, near at 1 and far at 0 in perspective views | The usual direction, which spends most of the float's precision next to the camera |
| D7 | Each vertex carries a 32-bit **slot**. A CPU table maps slots to entities | The `StableId` itself: 64-bit integers in shaders need an optional, native-only feature (F5). `PRIMITIVE_INDEX`: optional, and may be slow (F5) |
| D8 | Picking draws slots into an integer image around the cursor and reads it back | A CPU ray cast. It needs a search tree per mesh, and can't select a 3-pixel line the user sees. It stays the **oracle** in tests |
| D9 | Edges are quads, widened in the vertex shader to a width in pixels | Line primitives: no width setting, and no depth bias allowed (F7) |
| D10 | Tests compare images with closed-form answers | Stored reference images as the main check. They differ between drivers, and say "changed", not "wrong" |
| D11 | Typed errors, found before wgpu is called: sizes are checked against `Device::limits()` | Relying on wgpu's validation, which reports to a handler on the caller's device, not through a `Result` |

**Identity (D7).** A slot stands for `(BodyKey, kind, StableId)`. `BodyKey` is
the caller's number for one placed body. It is needed because IDs from unrelated
`IdSource`s may be equal, and one body may be shown twice. Slot 0 means nothing.
Slots are internal, like arena handles; callers see only keys and `StableId`s.

**Time (D8).** Reading back is asynchronous, and a browser can't block (F8). So a
pick is a request and a later answer. The request keeps the slot table it was
drawn with, and the answer names the body's revision, since a slot may be reused
in between.

**Errors (D3).** The host owns the device, so it installs the uncaptured-error
and device-lost handlers. The crate never replaces them. After a lost device the
host makes a new one and uploads again from the CPU meshes, which are the source
of truth.

## 3. Precision at large coordinates

`f32` has 24 significant bits. At 1 km from the origin, design.md's largest
model, neighbouring values are 0.06 mm apart. Tessellation is asked for 0.001 to
0.1 mm. `f32` world coordinates would be visibly wrong, and would shake as the
camera moved.

**The rule.** For a body with origin `o` and half-extent `R` (its largest
coordinate distance from `o`):
- Each vertex is stored as `f32(p - o)`, subtracted in `f64`. The error is at
  most `R * 2^-24` per coordinate.
- Each frame, `o - eye` is computed in `f64`, rotated into view space, and only
  then rounded. The shader never sees a world coordinate.

Where a body is no longer matters, only how big it is:

| `R` | Largest error per coordinate |
|---|---|
| 1 m | 0.00006 mm |
| 10 m | 0.0006 mm |
| 100 m | 0.006 mm |
| 1 km | 0.06 mm |

**When it shows.** A pixel covers about a thousandth of the viewing distance, so
the error reaches a pixel only when the eye is closer than about `R / 17000`:
0.06 mm from a 1 m part, or 6 cm in a 1 km model. The first version accepts that
and reports the bound, so the caller can compare it with its chord tolerance.
design.md's STL rule meets the same `f32` limit and also lets the caller
subtract an origin first.

**One origin per body, not per face.** Two faces share their common edge's
points. With one origin, equal `f64` points give equal `f32` points, so a closed
mesh stays closed. Origins per face can round differently and open hairline
cracks. W-13 is the later fix for very large bodies.

**Rejected: two `f32`s per coordinate,** subtracted in the shader. It holds about
48 bits, but doubles the position data and relies on the compiler not
rearranging the arithmetic. Whether WGSL forbids that was not confirmed (source
to confirm).

## 4. Data on the GPU

**Vertex**, 28 bytes, interleaved: position (3 x `f32`), normal (3 x `f32`), slot
(`u32`). Indices are `u32`. Faces don't share vertices, since their normals and
slots differ; they share positions exactly. Packing normals into 4 bytes would
save 8 bytes and waits for a measurement.

**Edge**: one instance per segment of the edge's polyline: two points and a
slot. The shader makes four vertices per instance. The polyline is the one both
faces were built on, so lines lie on the mesh's own edges.

**Style table**: a storage buffer with a colour and flags per slot. Hover and
selection change a few bytes there and never touch a mesh.

**Limits.** wgpu's default limits allow buffers up to 256 MiB and storage
bindings up to 128 MiB (F6). That is about 9.5 million vertices, or 22 million
triangles, in one body. Over the limit is `RenderError::BodyTooLarge`, with the
size and the limit. A later stage splits the buffers.

**Updates.** First version: a changed body is uploaded whole. The old buffers
are dropped only once the new ones exist, so a failed update leaves the old
picture. Later (W-10): only changed faces. That needs tessellation to say which
faces kept their triangles.

**Silhouettes.** A cylinder's outline is not a B-rep edge, so it isn't in the
mesh. The first version leaves it out. Later (W-12), a pass over the slot and
depth images marks pixels where either jumps. Rejected for now: contour edges
from normals each frame, which costs CPU time and gives ragged lines on coarse
meshes.

**Seams.** A cylinder's seam is a B-rep edge users don't expect to see. It is
drawn only on request, which needs a flag from tessellation (section 8).

## 5. Targets

| Target | Backend | First version | Tested how |
|---|---|---|---|
| macOS | Metal | yes | CI runner's GPU; wgpu's own CI runs GPU tests on hosted macOS runners (F9) |
| Linux | Vulkan | yes | Software Vulkan (Mesa's lavapipe) |
| Windows | DX12 | yes | WARP, Windows' software adapter (F11) |
| Browser | WebGPU, wasm32 | builds | Later, W-11: a browser test in CI |
| iOS, iPadOS | Metal | builds | By hand. wgpu's CI only checks that iOS compiles (F9) |
| 32-bit Linux | none | no | The kernel's i686 job covers the mesh code |

**Browsers.** Safari has WebGPU on by default in macOS, iOS and iPadOS 26. Chrome
on Linux supports only some GPUs. Firefox on Linux has it in Nightly only (F10).
Without WebGPU the host gets no adapter and must say so. There is no WebGL2
fallback (section 1).

**A missing adapter fails a test, never skips it.** A skipped GPU test looks
like a pass. Because `render/` is its own workspace, a machine without a GPU
still runs every kernel test.

**CI.** The kernel's jobs don't change. `render/` would need its own job, which
touches `.github/workflows/` and so is a request to the owner (W-Q3), not a
change made here.

## 6. Licence, dependencies and cost

**Licence.** wgpu 31.0.1 is `MIT OR Apache-2.0` in its crates.io metadata (F1).
Its own cargo-deny file at the `v31.0.1` tag allows Apache-2.0, BSD-2-Clause,
BSD-3-Clause, ISC, MIT, Unicode-3.0 and Zlib, with no licence exceptions (F2).
All are on our list, so **deny.toml should need no change**. That is wgpu's
statement about its own lock file, not a check of ours: W-1 runs `cargo deny`
before anything is built on it.

**Size of the tree.** By far the project's largest dependency. `wgpu` brings
`wgpu-core`, `wgpu-hal`, `wgpu-types` and `naga` (the shader compiler).
`wgpu-hal` brings platform bindings: `ash` for Vulkan, the `objc2` family for
Metal, `windows` for DX12, and `web-sys` and `wasm-bindgen` for browsers (F3).
wgpu denies duplicate versions but skips a list of them, so our
`multiple-versions = "warn"` would print warnings.

**Compile time.** Not measured, and no published figure was found. W-1 measures
it. In the kernel's workspace seven CI jobs would pay it: `check`, two in
`test`, `test-i686` and three in `build`. In its own workspace only its own jobs
do.

**Upkeep.** wgpu made four major releases in a year: 28.0.0 on 2025-12-18 to
31.0.0 on 2026-12-04 (F1). wgpu types are in our public API (D3), so each one
breaks our callers too. Proposal: pin one major version, and upgrade when a host
needs it or twice a year, whichever is first. `.gitignore` excludes
`Cargo.lock`, so a minor update can reach CI unannounced (W-Q3).

**Nothing else is needed.** No windowing, maths or image crate. Matrices are a
few lines. Bytes are written with `to_le_bytes`, so no `unsafe`. On native,
polling the device is enough to wait on a future in tests.

## 7. Tasks

In plan.md's format. Each is meant to be a 20-30 minute review.

### First version

- [ ] **W-1. Empty crate, and what it costs.** _Decision._
  `render/` with its own `Cargo.toml` and workspace, depending on wgpu with D4's
  features. No drawing. Record in decisions.md: the number of crates, clean and
  incremental build times on one named machine, and `cargo deny` with the
  repository's `deny.toml`.
  - **Decision:** where the crate lives (D2), with the rejected places.
  - **Tests:** builds for macOS, Linux, Windows, wasm32 and iOS. `cargo tree` of
    the kernel's workspace is unchanged.
  - **Stop and ask** if a licence is outside the list.
  - New dependency: flagged at the top of the PR.

  _Depends on: W-Q1, W-Q2, W-Q3._

- [ ] **W-2. Pack a mesh, with no GPU.** _Decisions._
  Pure functions from a tessellated body to vertex bytes, index bytes, edge
  segments, origin, error bound (section 3) and slot table.
  - **Decision:** one origin per body (D5). **Decision:** slots (D7).
  - **Oracle:** decode the bytes and add the origin back in `f64`. Every point
    is within the stated bound; equal input points give equal bytes.
  - **Boundaries:** a body exactly at the buffer limit is accepted (`<=`); one
    vertex more is `BodyTooLarge`, tested with a small made-up limit. The
    largest slot. An empty mesh. A box at the origin and one 1 km away give the
    same bytes when both positions are exact in `f64`.

  _Depends on: W-1, P7-9a (the mesh and what a viewer needs)._

- [ ] **W-3. The view.** _Decision._
  Eye, direction, up, and orthographic or perspective projection, in `f64`, to
  the `f32` matrices the shader takes for one body.
  - **Decision:** depth direction (D6).
  - A zero direction, an up vector parallel to it, or a near distance not above
    0 (`>`) is a typed error.
  - **Oracle:** project points with `f64` formulas in the test. Moving eye and
    body together by 1 km changes no matrix, when the sums are exact.

  _Depends on: W-1._

- [ ] **W-4. Headless test device.**
  Test support only: get a named software or hardware adapter, draw to a
  texture, and read it back. Copied rows are padded to 256 bytes (F8). No
  adapter is a failure, not a skip.
  - **Tests:** clear to a colour and read it. Widths whose rows are exactly 256
    bytes, one pixel less and one more.
  - CI needs a new job, so it needs the owner's approval first (W-Q3).

  _Depends on: W-1._

- [ ] **W-5. Upload a body and draw its slots.** _Decision._
  `Scene::insert`, `replace` and `remove` by `BodyKey`, and one pipeline that
  draws faces into an `R32Uint` image. Slots come before shading because they
  have a right answer. The format can't be multisampled (F4), so this pass uses
  one sample.
  - **Decision:** errors found before wgpu is called (D11).
  - **Oracle:** for a box and a cylinder, the test intersects a ray through each
    pixel centre with the planes and the cylinder in closed form, and names the
    nearest face. The images agree except where rays in the 3x3 neighbourhood
    disagree with each other, and the test caps how many pixels are excused.
    The chord tolerance is under a tenth of a pixel.
  - **No cracks:** no background pixel inside a closed body's outline, from many
    fixed directions, at the origin and 1 km away.
  - **Boundaries:** `replace` with an unknown key, `insert` with a used one.

  _Depends on: W-2, W-3, W-4._

- [ ] **W-6. Lit faces and the style table.**
  The colour pass: one light fixed to the camera, 4x multisampling, a colour per
  slot.
  - The inside of an open body is drawn in a second colour, so a flipped face
    shows. Nothing is culled.
  - **Oracle:** a plane's colour is the lighting formula worked out in the test,
    within 1 in 255 plus the target's rounding. Changing one slot's style
    changes only that face's pixels, as the slot image names them.

  _Depends on: W-5._

- [ ] **W-7. Edges.** _Decision._
  Constant-width lines in both passes, pulled slightly towards the eye so the
  faces don't hide them. Seams are off by default.
  - **Decision:** quads, not line primitives (D9).
  - **Oracle:** a box's projected edge in closed form. A pixel centre nearer
    than half the width less half a pixel is on the line; one beyond half the
    width plus half a pixel is not.
  - **Hidden edges stay hidden:** no back edge shows through a box, including a
    plate whose thickness is near the pull distance.
  - **Boundaries:** an edge along the view direction, one crossing the near
    plane, a segment of zero length.

  _Depends on: W-5._

- [ ] **W-8. Picking.** _Decision._
  Given a pixel and a radius, the edge or face there, as `(BodyKey, kind,
  StableId)` with the body's revision. Only the area around the pixel is drawn.
  - An edge within the radius (`<=`, between pixel centres) wins over a face.
    The nearest edge wins; at equal distance, the lowest slot.
  - **Decision:** slot image against CPU rays (D8).
  - **Oracle:** W-5's closed-form rays for faces, W-7's projected edges.
  - **Boundaries:** an edge at the radius, just inside and just outside; a pixel
    at the image's corner; background; a body replaced or removed between
    request and answer; two bodies with equal `StableId`s.

  _Depends on: W-7._

- [ ] **W-9. An example, and the guide.**
  `examples/render_to_image`: a STEP file in, an image out, no window. It writes
  PPM, which needs no crate. A section on hosting the crate: device, handlers,
  resizing, lost devices.

  _Depends on: W-6, W-7, P7-12 (the early stage)._

### Later

Not sized. Each is broken down when it is reached.

- **W-10. Update by face.** Upload only faces whose triangles changed. Oracle:
  the image and decoded buffers equal a full upload's. _Needs: P7-26
  (re-tessellate only what changed). P6-15's change report makes it faster._
- **W-11. Browser tests.** Run W-5's and W-8's tests in a headless browser with
  WebGPU. Needs a CI change and a tool choice.
- **W-12. Silhouettes** from the slot and depth images (section 4).
- **W-13. Very large bodies.** Split one into chunks, each with its own origin,
  with shared edge points rounded the same way in both. Also lifts the buffer
  limit.
- **W-14. Vertices as pick targets,** and the surface point under the cursor.
  The image gives an approximate point; the exact one is tracks.md's
  closest-point query (N2).
- **W-15. Section planes, transparency, hidden-line views.** Only if a host asks.
- **W-16. iOS and iPadOS by hand,** on a device, with a checklist. Needs a host
  app outside this repository.

**Order.** W-1; then W-2, W-3 and W-4 side by side; then W-5; then W-6 and W-7;
then W-8 and W-9. The early tessellation stage (planes and cylinders, accepted as
TR-7 and now in design.md) is enough for the whole first version. Splines change
the meshes, not this crate.

## 8. Needs from other drafts

**Gap.** No tessellation task is in plan.md yet. The early stage, P7-1 to P7-12
with P7-9a, is written in phase-7.md to be copied into plan.md. Until it is,
W-2 has nothing to depend on.

**From phase-7.md.** The mesh must give the following. Section 8 there answers
each: P7-6 and P7-9a for the first version, P7-21 to P7-23 for poles, P7-26 for
unchanged faces. Three come in another form: each face has its own point and
triangle lists; an edge has `same_face` and an angle, and this crate picks the
limit for smooth; and the host supplies the revision. This crate doesn't use
`(u, v)`.
1. Positions and unit normals in `f64`. Normals belong to a face's own vertices
   and point out of the solid, with `same_sense` applied. At a pole the normal
   is still finite and unit length.
2. Triangles counter-clockwise seen from outside.
3. The triangle and vertex range of each face, with the face's `StableId`.
4. One polyline per edge, with the edge's `StableId`. Its points are **the same
   `f64` values**, bit for bit, as the vertices both faces use. Closed drawing
   depends on this. design.md's rule that each edge is divided once gives it.
5. For each edge, whether it is a seam (the same face on both sides), smooth or
   sharp.
6. Vertex points with their `StableId`s. Only W-14 needs them.
7. A revision per body, and later the faces whose triangles are unchanged since
   a named revision.
8. A bounding box of the mesh, or cheap access to its points.
9. The chord tolerance used, to compare with the error bound.
10. No wgpu types, no `f32`, no shared layout with the GPU. design.md now
    requires this.

**From phase-6.md.** P6-15's change report answers the first, and P6-14 the
second (yes, if P6-Q5 is answered as recommended). decisions.md's PR #113 entry
already records that a known name gets its old ID back on replay.
1. After a rebuild, which IDs were kept, split, merged or lost, so the host can
   carry a selection over. This crate doesn't follow names itself.
2. Whether a rebuilt but unchanged face keeps its `StableId`. If not, W-10
   uploads everything on each replay.

**From tracks.md and phase-5.md.** Nothing for the first version.

## 9. Risks

- **Drivers differ.** Two correct GPUs disagree on boundary pixels. D10's excused
  band handles that; if it must grow, that is a finding, not a tweak.
- **Software adapters aren't GPUs.** CI can pass on lavapipe and WARP and fail
  on a phone. Only W-16 covers that.
- **wgpu's pace.** Four major releases in the last year, with its types in our
  API.
- **Scope creep.** A renderer attracts requests a kernel doesn't. The non-goals
  in section 1 belong in design.md for that reason.
- **Review time** taken from phases 4 and 5. Nothing in them waits for this
  crate.
- **Panics.** The kernel promises none over FFI. wgpu has calls that panic on
  fatal errors, and an unhandled device error may be one (source to confirm).
  D11 avoids our causing one; it can't promise for the driver.

## 10. Facts checked

All rechecked on 2026-12-13. **How:** version, licence, MSRV, features and
dependencies from the crates.io JSON API (`/api/v1/crates/<name>` and its
`/versions/.../dependencies`). wgpu's own files read raw from GitHub at the
`v31.0.1` tag: `.deny.toml`, `.github/workflows/ci.yml`, and in `wgpu-types`
`limits.rs`, `lib.rs`, `texture/format.rs`, `features.rs`, `backend.rs` and
`instance.rs`. Browser support from the gpuweb wiki's raw markdown. F7 from
MDN's content repository. F11's WARP line from Microsoft's page. No crate was
downloaded or built.

| # | Fact | Source |
|---|---|---|
| F1 | Newest version 31.0.1, published 2026-12-05. `MIT OR Apache-2.0`. Rust 1.87. Majors: 28.0.0 (2025-12-18), 29.0.0 (2026-03-19), 30.0.0 (2026-07-01), 31.0.0 (2026-12-04) | [crates.io](https://crates.io/crates/wgpu) |
| F2 | Allowed licences in wgpu's cargo-deny file at `v31.0.1`, no licence exceptions. Duplicate versions denied, with a skip list | [.deny.toml](https://github.com/gfx-rs/wgpu/blob/v31.0.1/.deny.toml) |
| F3 | Default features: `std`, `dx12`, `metal`, `gles`, `vulkan`, `wgsl`, `webgpu`. Direct dependencies include `wgpu-core`, `wgpu-hal`, `wgpu-types`, `naga`; `wgpu-hal` brings `ash`, `objc2-*`, `windows`, `web-sys`, `wasm-bindgen`. Vulkan, Metal, DX12 and WebGPU first class; OpenGL and WebGL2 best effort | [crates.io](https://crates.io/crates/wgpu/31.0.1), [README](https://docs.rs/crate/wgpu/latest) |
| F4 | `R32Uint` can be a render attachment, with no multisampling. `Depth32Float` can be multisampled 4x | [format.rs](https://github.com/gfx-rs/wgpu/blob/v31.0.1/wgpu-types/src/texture/format.rs), `guaranteed_format_features` |
| F5 | `PRIMITIVE_INDEX` is optional, on some hardware only, and may cost performance. `SHADER_INT64` is native only (Vulkan, DX12 with DXC, Metal 2.3+). `SHADER_F64` is Vulkan only | [features.rs](https://github.com/gfx-rs/wgpu/blob/v31.0.1/wgpu-types/src/features.rs) |
| F6 | Default limits: buffer 256 MiB, storage binding 128 MiB. The WebGL2 preset has no storage buffers | [limits.rs](https://github.com/gfx-rs/wgpu/blob/v31.0.1/wgpu-types/src/limits.rs) |
| F7 | Depth bias must be 0 for line and point topologies. The pipeline description has no line width | [MDN](https://developer.mozilla.org/en-US/docs/Web/API/GPUDevice/createRenderPipeline) |
| F8 | Waiting for the device is refused on WebGPU (`PollError::CantWait`). Texture-to-buffer rows are multiples of 256 bytes | [Device](https://docs.rs/wgpu/latest/wgpu/struct.Device.html), [lib.rs](https://github.com/gfx-rs/wgpu/blob/v31.0.1/wgpu-types/src/lib.rs) |
| F9 | wgpu's CI at `v31.0.1` runs GPU tests on hosted macOS and Linux runners (Linux with Mesa), Windows in separate jobs with WARP and Mesa, and tests on wasm32. iOS is only built | [ci.yml](https://github.com/gfx-rs/wgpu/blob/v31.0.1/.github/workflows/ci.yml) |
| F10 | Safari: on by default in macOS, iOS, iPadOS and visionOS 26. Chrome on Linux: Intel Gen12+, and NVIDIA on Wayland with a recent driver. Firefox on Linux: Nightly only | [WebGPU implementation status](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status) |
| F11 | `force_fallback_adapter` asks for a software adapter only. WARP supports Direct3D 12 | [instance.rs](https://github.com/gfx-rs/wgpu/blob/v31.0.1/wgpu-types/src/instance.rs), [Microsoft](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp) |
| F12 | The `noop` backend stubs out everything except creating and mapping buffers. It can test uploads, not pictures | [backend.rs](https://github.com/gfx-rs/wgpu/blob/v31.0.1/wgpu-types/src/backend.rs) |
| F13 | `cbindgen` 0.29.4 and `uniffi` 0.33.0 are MPL-2.0. `wasm-bindgen` 0.2.130 is `MIT OR Apache-2.0` | crates.io API for each |

**Not confirmed.** That Ubuntu's `mesa-vulkan-drivers` package contains lavapipe
(wgpu's CI installs its own Mesa build). The two points marked "(source to
confirm)" above. F11's Windows version for WARP's Direct3D 12 support, given in
the first draft as 1709, was not found again on the page and is dropped.

**Prior art.** `truck`, which design.md names, has a wgpu renderer,
`truck-rendimpl` (Apache-2.0, last released 2024-09-20, per crates.io). Its code
was not read, and nothing here comes from it.

## 11. Proposed text

PR #113 put the mesh rules and the CPU method into design.md's Rendering
boundary. What remains is below.

### design.md, Non-goals

```text
- Any UI, app shell, or rendering beyond producing tessellation output
```

```markdown
- Any UI or app shell: windows, input, camera controls, scene files
- Rendering in the kernel. Its crates stop at triangle meshes. Drawing those
  meshes is a separate, optional crate that no kernel crate depends on (see
  Rendering boundary)
```

### design.md, Rendering boundary

Insert after **Mesh files** (design-changes.md 5.6 has the same paragraph):

```markdown
**The render layer.** `render` draws those meshes with `wgpu`. It is optional,
sits above `tessellate`, and has its own Cargo workspace in this repository, so
building or testing the kernel never builds `wgpu`. It reads meshes, never
bodies. The host application owns the window, the device and the camera's
controls. Entities are reported by stable ID. Vertices are `f32` offsets from an
`f64` origin for each body, so a body's distance from the world origin costs no
precision. Rejected: `wgpu` as a feature of `tessellate`, and a member of the
kernel's workspace, because both make every kernel build pay for it.
```

### design.md, Crate layout

After the `mesh-files` entry:

```markdown
- (later, in its own workspace) `render` — draws tessellated bodies with `wgpu`,
  and picks faces and edges; over `tessellate`. Not part of the kernel
```

### plan.md, later phases

phase-7.md section 12 has the phase 7 line. After it:

```markdown
- **Render layer — optional.** Meshes on the GPU with `wgpu`, edges, picking by
  stable ID. Separate workspace. Needs the first stage of tessellation only.
```

W-1 to W-9 go into plan.md when the first tessellation stage is done, under
plan.md's rule against sizing tasks before the code they need exists.

### Workflows and root Cargo.toml

`.github/workflows/` is protected, so this is a request, not a change. One new
job, on Linux, Windows and macOS, running format, clippy, tests and `cargo deny`
inside `render/`, plus builds for wasm32 and iOS. The root `Cargo.toml` gets
`exclude = ["render"]`.

## 12. Questions for the owner

None is answered yet.

- **W-Q1. May this exist?** design.md rules out rendering beyond tessellation
  output. **Recommended: yes,** as an optional layer outside the kernel, with
  section 11's text. The kernel's promise doesn't change: no GPU types, no new
  dependency. The alternative leaves it to each application, which must then
  redo the precision, picking and closed-edge work that depends on our mesh.
- **W-Q2. Where does it live?** **Recommended:** this repository, in a workspace
  of its own. Move it out once the mesh type is stable or it has contributors of
  its own. A separate repository now is the cleaner boundary, at the price of
  paired PRs.
- **W-Q3. May CI get a job for it, and may its `Cargo.lock` be committed?** Both
  touch protected files (`.github/workflows/`, `.gitignore`). **Recommended: yes
  to both.** Without the job, image tests run only on this machine. Without the
  lock file, a new wgpu release can break CI with no change of ours. The
  kernel's own lock file can stay ignored.
- **W-Q4. Drop GPU tessellation as the target?** **Recommended: yes,** keeping it
  as a possible later refinement. Note: design.md's Method paragraph and
  decisions.md's PR #113 entry already record meshing on the CPU, with compute
  shaders rejected. The owner may close this question on that basis.
- **W-Q5. What did "binding" mean?** This file reads it as the Rust layer over
  wgpu. A **C or JavaScript interface to the kernel** is different work. Nothing
  in plan.md covers it, though design.md says the kernel is consumed over FFI.
  It would add:
  - **C:** a crate with opaque handles, error codes with a message, rules on who
    frees what, and a guard so no panic crosses the boundary. It needs `unsafe`,
    which the kernel has avoided. Swift can call it.
  - **JavaScript:** a `wasm-bindgen` wrapper that returns meshes as typed
    arrays. A web page could then draw them with any library, without our layer.
  - **Tools:** `cbindgen` and `uniffi`, the usual generators for C headers and
    Swift, are MPL-2.0 (F13), which CLAUDE.md doesn't allow. The header would be
    written by hand, or the owner would make an exception for a build tool.

  **Recommended:** keep them separate. If the first host is a Rust application,
  do this layer first. If it is a Swift or web application, do the FFI first,
  since neither can use a Rust API. Which is it?
- **W-Q6. Which host and platform first?** It decides what is tested by hand and
  whether W-11 or W-16 moves up. **Recommended:** macOS, the development
  machine.
- **W-Q7. When?** **Recommended:** after the early tessellation stage, one task
  at a time, behind phases 4 and 5. Until then the STL file from that stage is
  enough to look at results.

## 13. Contradictions found

1. **Non-goal against plan.md.** design.md's non-goals exclude rendering, but
   plan.md's phase 7 line says "then rendering". design.md's Phasing no longer
   mentions rendering. W-Q1 settles it.
2. **Resolved.** The boundary named only `numeric`, `geometry` and `topology`.
   design.md now says any kernel crate, `tessellate` included.
3. **Resolved.** The boundary named GPU tessellation as the target, against its
   own mesh-only first sentence. design.md now has the CPU method (PR #113).
4. **Resolved.** Phase numbers: design.md no longer says "phase 3+", and the
   features phase has no number, so tessellation stays phase 7.
5. **FFI.** design.md describes a kernel consumed over FFI. No FFI crate exists
   and no phase plans one (W-Q5).
6. **This file against decisions.md.** W-Q4 stays listed as open here, while
   decisions.md's PR #113 entry records the CPU method as decided. Only the
   owner can close it.

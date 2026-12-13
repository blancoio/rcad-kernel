# Tolerances

The `Tolerance` model: what is compared with a tolerance, what is exact, and the limits of `f64`.

**Status: first draft.**

The tolerance model in design.md is borrowed from Parasolid's published
precision conventions, which design.md cites as "Session and Local Precision"
in the Parasolid functional description [1]. The defaults, the transitivity
rule, the guard band and the size box all come from there. The choice to
match rather than undercut that source is design.md's, with its reason: for
geometry produced to those conventions, being tighter turns valid bodies into
leaky ones. I could not open that Parasolid document for this chapter, so the
mapping of each rule to it rests on design.md and decisions.md, PR #18 (source
to confirm).

## Linear and angular tolerance

`Tolerance` (`crates/numeric/src/tolerance.rs`) is a small `Copy` value with a
linear part in millimetres and an angular part in radians.

- `Tolerance::new(linear, angular)` rejects zero, negative, NaN and infinite
  values with `ToleranceError::NotPositiveFinite`.
- `Tolerance::default()` is `1e-5` mm and `1e-11` rad: design.md's Tier 1
  values (Parasolid's `1e-8` at a metre base unit; the angular value, as
  decisions.md PR #18 notes, comes from the same source).
- Helpers: `is_zero(value)` is `|value| < linear`; `eq_within(a, b)` is
  `|a - b| < linear`; `is_parallel(angle)` is true within `angular` of 0 or of
  pi. All three are strict `<`.
- `is_parallel` counts antiparallel as parallel, since a direction and its
  reverse are the same line for most CAD purposes (decisions.md, PR #18).

It is a value passed in, not a constant, and no shape or entity stores one.
The model's tolerance travels as an argument: to constructors
(`Line::between`, `Frame::new`, `Plane::new`, `Cylinder::new`, `Circle::new`),
to `Body::validate`, to `Body::from_record`, and in `ImportOptions`.

Where the helpers are used in library code at this commit:

| Helper | Called from | Decides |
|---|---|---|
| `is_zero` | `check_extent` in `crates/geometry/src/parameter_range.rs`; `crates/step/src/import/gaps.rs` | a length or range is zero; an imported curve is off its surface |
| `is_parallel` | `Frame::new` in `crates/geometry/src/frame.rs` | two axes are too close to parallel to span a plane |
| `eq_within` | nowhere in library code | (tests only) |

## The 100x guard band

Design.md says geometry that is not meant to be coincident should be
separated by more than 100 times the linear precision, and likewise 100 times
the angular precision for parallelism: raw precision is a floor to stay away
from, not a target. The rule is stated in the docs of `Tolerance`.

It is guidance for whoever builds a model, not a check. Nothing in the
library enforces it: no constructor or `validate()` fails because features are
closer than 100 tolerances, and a feature `1.5` tolerances wide is accepted.
What the kernel does enforce is the floor itself: a length or radius below the
linear tolerance is rejected at construction and exactly at it is accepted
(decisions.md, PR #3 and PR #4).

## Tolerant versus exact comparisons

Design.md after phase 2: orientation and vertex coincidence are exact, and
"every other comparison is listed in decisions.md as tolerant modeling, with
its reason". That list is the audit in decisions.md, PR #69, which went through
every `f64` comparison in `geometry` and `topology` and moved none. In summary
(see that entry for file and line of each site):

**Exact, from coordinates** (chapter [02](02-exact-predicates.md)):
- vertex coincidence, through `Point3::coincides_with` (so also
  `Line::between`, which refuses coincident ends, and `validate()`);
- the sign of `orient2d` / `orient3d`. In library code `validate()`'s loop
  winding is the only caller at this commit (decisions.md, PR #72).

**Tolerant, on purpose** (a value already rounded, or a length with no
coordinates behind it):
- extent: a range or radius is zero within linear tolerance (`check_extent`);
- axes parallel within angular tolerance (`Frame::new`; computed through
  `atan2` so it resolves angles near 0 and pi);
- a derivative vanishes, so the tangent comes from a higher one (PR #64);
- a normal is undefined, a magnitude test against a relative tolerance with
  `<=` (PR #64);
- the imported curve's distance from its surface (`gaps.rs`; the vertex-to-
  curve test beside it is exact).

**Exact `f64` by construction** (two stored values compared, no rounding step
and no tolerance in the question): domain membership
(`ParameterRange::check`, exact on purpose because a length has no fixed
meaning in parameter space, decisions.md PR #3), `start < end`, and the
full-turn test `end > start + TAU`.

That last one has its own bound. An angle `a` is stored to within about
`1.1e-16 * a`, so for the full-turn comparison and the points it places to
stay well inside tolerance on a 1 km model, angular domains must lie within
+-2^13 rad (`ParameterRange::MAX_ANGLE`, 8192, about 1,300 turns): there an
angle is accurate to under 1e-12 rad, which moves a point on a 1 km circle by
under 1e-6 mm, a tenth of the default tolerance (decisions.md, PR #44).
Giving the full-turn check a tolerance instead was rejected (PR #4).

An exact check of the full turn is not ruled out; the same entry's prior-art
note says the exact version would differ from the bounded one by under
1e-12 rad inside the bound.

The shape checks that tests apply to every `Curve` and `Surface` are tolerant
in their own, scaled way; that is [chapter 06](06-curves-and-surfaces.md).

## The 1 km dynamic-range limit

Design.md: the ratio of tolerance to model size is the constraint, not the
absolute tolerance. Parasolid pairs `1e-8` with a 1000-unit box, a ratio of
1e11; at millimetres, `1e-5` mm gives a model of about 1 km (`1e6` mm).
`f64` carries about 15 to 16 significant digits, so 1e11 leaves four or five
digits of guard band, "a budget that must be respected rather than assumed".
(That phrase is design.md's, not a source quotation.)

What the limit means in practice, with arithmetic I did for this chapter:

- Near `1e6` mm the spacing of `f64` values is `2^-33`, about 1.16e-10 mm, so
  1e-5 mm is about 86,000 representable steps. Coordinates are fine
  grained compared with the tolerance.
- The tolerance falls below one `f64` step at about `2^52 * 1e-5`, near
  4.5e10 mm. That is far beyond the documented 1 km range; the grid argument
  in `candidate_pairs` (`crates/topology/src/validate.rs`) is written for
  coordinates on both sides of that point.
- The exact predicates do not lift the limit. A difference smaller than a
  neighbouring-value gap is lost when a coordinate is rounded to `f64`,
  before any predicate sees it; two points meant to be apart can round to the
  same `f64` and then read as coincident. The docs of `Tolerance` say so.

The limit is a documented range, not an enforced one: nothing refuses a model
larger than 1 km. The tests that touch the range are
`coincidence_is_checked_across_the_model_size_range` in
`crates/topology/tests/validate.rs` and `extremes_of_the_range` in
`crates/numeric/tests/coincidence.rs`.

## Import tolerance

Imported files are dirtier than the kernel that wrote them, so import is
looser than the kernel: `IMPORT_LINEAR_TOLERANCE_MM`, `1e-4` mm, ten times the
kernel's linear tolerance, with the kernel's angular tolerance
(`crates/step/src/import/mod.rs`). Design.md justifies this by
OpenCascade's STEP reader default of `1e-4` mm, a thousand times looser than
that kernel's internal value (design.md, Tolerance model; the figure is
design.md's and I did not re-check it against OpenCascade's documentation).
The body is built and validated at that tolerance, and a gap strictly under it
is accepted, at it or over is an error (decisions.md, PR #55; usage.md,
Reading STEP).

## Per-entity tolerance (planned)

Design.md's Tier 2 says an individual edge or vertex may carry a looser
precision than the session value, as in Parasolid and ACIS, and requires
`Tolerance` to be shaped as a value so that this can be added without touching
every caller. The shape is in place; the feature is not.

Where the code differs from design.md here:

- No `Vertex`, `Edge` or shape holds a `Tolerance`, and `validate()` takes a
  single one for the whole body.
- Design.md says imported entities keep the import tolerance "as their own
  per-entity tolerance". The code keeps it once, on `ImportedBody::tolerance`,
  and says so: "Entities do not carry their own tolerance yet". The caller is
  expected to pass it to `validate()` later.
- Per-entity tolerance is planned as task 78 in the phase 5 draft
  ([drafts/phase-5.md](../drafts/phase-5.md)), not in plan.md. It would change
  `validate()` and the record format, and booleans need it.

Tier 3, the tessellation chord tolerance, is not implemented. The only other
tolerance type that exists is `FitTolerance` in `crates/fit/src/tolerance.rs`,
a distance for how far a fitted curve may lie from its data. It is its own
type on purpose, since how closely a fit follows data and when two points are
the same point are different questions ([chapter 08](08-fitting.md);
enhancements.md, Input the solver and parameters refuse, notes the two are not
compared).

## References

1. Parasolid functional description, "Session and Local Precision" (Siemens).
   Named in design.md as the source of the tolerance model. Not opened for this
   chapter (source to confirm).
2. docs/design.md, Tolerance model and Numeric foundations; docs/decisions.md,
   PR #3, #4, #18, #44, #55, #64, #69. Read in full; claims about code were
   checked against the files named in the text.

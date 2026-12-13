# Exact predicates

`orient2d`, `orient3d` and vertex coincidence: how each gives the exact answer for its `f64` inputs.

**Status: first draft.**

All three live in `crates/numeric/src/` and are re-exported from `numeric`:
`orient2d` and `orient3d` in `orientation.rs`, `coincident` in
`coincidence.rs`, and the two exact stages they share in `expansion.rs` and
`exact.rs`. The design (design.md, Numeric foundations) splits comparisons in
two: decisions that build topology are exact, and everything else is tolerant
modelling ([chapter 03](03-tolerances.md)). These three are the exact ones.

## What "exact" means here

Each function returns the answer for the `f64` values it is given, as if the
arithmetic had no rounding. It does not recover what the coordinates "should"
have been: if a point was rounded to `f64` before the call, that rounding is
outside its reach.

- `orient2d(a, b, c)` returns `Sign::Positive` when `a`, `b`, `c` turn
  anticlockwise, `Negative` when clockwise, `Zero` when collinear.
- `orient3d(a, b, c, d)` is positive on the side that `(b - a) x (c - a)`
  points to, zero when the four points are coplanar.
- `coincident(a, b, tolerance)` is `true` when `|a - b|` is strictly less than
  `tolerance.linear()`. Exactly at the tolerance is apart.
- All three return `None` only when a coordinate is NaN or infinite. For every
  finite input they answer, however large, small or subnormal.

The functions take coordinate arrays, not `Point3`, because `numeric` sits
below `geometry` (decisions.md, PR #37). `Point3::coincides_with` in
`crates/geometry/src/vector.rs` is the one place the kernel asks the
coincidence question, so `Line::between` and `validate()` cannot disagree
(decisions.md, PR #67).

## The three-stage structure

Each predicate tries cheaper stages first and falls back only when a stage
cannot decide.

| Stage | Used when | Cost |
|---|---|---|
| 1. `f64` filter | the nonzero inputs are within 2^-300 .. 2^300 and the result is clear of its error bound | a few flops |
| 2. Expansions | every nonzero coordinate is within 2^-300 .. 2^300 | exact, a short list of `f64` |
| 3. Integers | otherwise | exact for every finite input, arbitrary-length integers |

`coincident` has stages 1 and 3 only. The choice to build the stages this way
is decisions.md, PR #59 and PR #62: after measuring, the expansion stage was
kept because on exactly degenerate input (points on box faces, which CAD data
is full of) it was 4 to 6 times faster than going straight to integers, and
no slower elsewhere. The benchmark is `crates/numeric/examples/orient_bench.rs`.

## The f64 filter and its error bounds

The filter computes the determinant in plain `f64` and also a bound on how far
rounding can have moved it. If the value is further from zero than the bound,
its sign is the true sign, and the call returns. Almost every input that is not
close to degenerate stops here.

- **`orient2d`.** With differences `acx = a.x - c.x` and so on, the value is
  `acx*bcy - acy*bcx`, and the bound is `4*EPSILON*(|acx*bcy| + |acy*bcx|)`
  with `EPSILON = 2^-53`.
- **`orient3d`.** The determinant of the rows `a-d`, `b-d`, `c-d`, negated so
  that positive matches the convention above, against
  `8*EPSILON*permanent`, where the permanent is the same expression with every
  term made positive.

The error analysis is Shewchuk's [1]. The code's comments say the paper bounds
the error by `(3e + 16e^2)` times the sum of magnitudes for 2D and
`(7e + 56e^2)` times the permanent for 3D, and that the constants 4 and 8
cover those plus the rounding in computing the bound itself. I have not
re-derived those paper constants for this chapter; the code is the source for
them here (source to confirm against the paper's section on error bounds).

The filter is used only when every nonzero difference is between 2^-300 and
2^300 in size (`in_filter_range`). Outside it, a product of up to three values
can overflow or underflow, and underflowing products can fool the bound
(decisions.md, PR #59), and the test
`underflowing_products_do_not_fool_the_filter` in
`crates/numeric/tests/orientation.rs`.

The coincidence filter works on the squared distance, so no square root is
taken. It computes the sum of squared gaps in `f64` and compares it with
`tolerance^2`. Every term is positive, so the computed sum is within about
`6*EPSILON` of the true one in relative terms; the code requires the two sides
to differ by more than a `16*EPSILON` margin before it answers
(`coincident`, `crates/numeric/src/coincidence.rs`). Inside the margin it
falls through to integers. It is used only when every nonzero gap and the
tolerance are within 2^+-300. The margin choice is decisions.md, PR #67; the
test `the_filter_margin_is_wide_enough` exercises it (PR #75 notes that its
cases come from a search with the filter's own expression).

## The expansion stage

When the filter cannot decide, the determinant is computed as an exact sum of
`f64` values (`crates/numeric/src/expansion.rs`). An expansion is a list of
non-overlapping `f64` components, smallest first, whose sum is the value
exactly; its sign is the sign of its largest component. Three building blocks
do the work:

- `two_sum(a, b)` returns the rounded sum and the exact rounding error;
- `two_product(a, b)` does the same for a product, using a fused multiply-add
  (`mul_add`) so that `a*b - product` comes out exact;
- `grow(expansion, b)` adds one value to an expansion without rounding and
  drops zero components.

The module expands the determinant into products of raw coordinates rather
than of differences, so no subtraction rounds before the exact arithmetic
starts. For `orient2d`, six signed products, the `cx*cy` terms cancelling. For
`orient3d`, the determinant with rows `a-d`, `b-d`, `c-d` is linear in each
row, and any determinant with `d` in two rows is zero, so it equals
`|a b c| - |d b c| - |a d c| - |a b d|`: four 3 by 3 determinants of
coordinates, 24 triple products (`det3`).

The technique, and the names two-sum and two-product, are from Shewchuk's
paper [1], whose sections include "Expansion Addition" and "Expansion
Scaling" (I confirmed those section titles and the algorithm names Two-Sum and
Two-Product in the paper's text). The code is not the paper's adaptive
algorithm: the paper computes progressively more precise estimates and stops
as soon as one is certain, while this stage computes the whole expansion in
one go. Only the arithmetic building blocks are taken from the paper, and
which of the paper's routines `grow` corresponds to is not stated in the code
(source to confirm).

The stage is exact only without overflow and underflow, and only if every
exact intermediate is a multiple of the smallest subnormal. Both hold when
every nonzero coordinate is within 2^+-300: a product of three is then below
2^900 and a multiple of 2^-1056 (each coordinate is a multiple of 2^-352),
per the module's doc comment. The callers test that range first.

`two_product` relies on `f64::mul_add`. Decisions.md, PR #74 lists a software
`mul_add` on targets without a fused instruction among the platform issues
the CI matrix (32-bit Linux, wasm32, aarch64, iOS) is there to catch.

## The integer fallback

`crates/numeric/src/exact.rs` holds the last stage. Every finite `f64` is an
odd integer times a power of two. Given the lowest power among all the values
in a computation (`common_exponent`), every value is an integer multiple of
it. Sums, differences and products of those integers are the true results
scaled by a positive power of two, so they have the same sign and nothing
rounds or overflows. The integer type, `Int`, is sign plus a magnitude in base
2^32 limbs, with add, subtract and multiply only.

For ordinary coordinates the integers are a word or two long. The extreme case
is `f64::MAX` against the smallest subnormal, which needs 66 limbs (the test
`the_whole_range_fits`). That is why this stage has no range limit.

The stage is also the check on the expansion stage: the test
`expansions_agree_with_integers` in `crates/numeric/src/orientation.rs`
compares them on 20,000 seeded random cases, with a large share exactly
degenerate. PR #59 first chose the filter plus integers over the `robust` crate and over
expansion arithmetic as the exact stage, because both are exact only without
overflow and underflow and `robust` would be a new dependency; PR #62 then put
expansions between the two, as above.

## Exact coincidence: strict comparison, margin, range check

Coincidence is a distance against a tolerance, not a sign, but it can be
decided exactly: the sum of squared coordinate differences against the
tolerance squared, all in integers (design.md, Numeric foundations). The code
is `coincident`:

1. Reject non-finite input with `None`.
2. If every nonzero gap and the tolerance are within 2^+-300, compute the
   squared distance in `f64` and answer if it is clear of the tolerance squared
   by the `16*EPSILON` margin.
3. Otherwise compute `t^2 - d^2` in integers, and answer `true` exactly when it
   is positive. That `Positive` is what makes the comparison strict: equality
   is apart.

Coincidence stays non-transitive, so `validate()` keeps a separate
transitivity check ([chapter 05](05-validation.md)).

The point of exactness here is agreement. With a rounded distance, a pair that
is exactly the tolerance apart can compute as just under it, and `validate()`
would reject a valid body or `Line::between` would refuse points it should
accept (decisions.md, PR #67). The tests find the boundary by stepping a coordinate one `f64` at a time
(decisions.md, PR #29).

Tests, in `crates/numeric/tests/coincidence.rs`: strictness at the tolerance,
one `f64` each side of it, symmetry and reflexivity, extremes
(`extremes_of_the_range`: gaps near `f64::MAX`, subnormal gaps, tolerances of
1e-170 and near 2^1020, where squares underflow or overflow), and sweeps
against an independent `i128` oracle near the tolerance.

## Dynamic range limits

Two different limits apply, and neither is the one that matters most.

- **Inside the predicates there is none.** Because of the integer stage, every
  finite input gets an answer. The 2^+-300 range only decides which stage
  runs.
- **Before the predicates there is one.** The predicates are exact for the
  values passed in, and those are already rounded. At a coordinate near 1e6 mm
  (the design's 1 km model limit) neighbouring `f64` values are about
  1.2e-10 mm apart, so the 1e-5 mm tolerance spans about 86,000 of them; the
  design's ratio of 1e11 uses about 37 of the 53 mantissa bits, leaving the
  "guard band" design.md describes. Far enough out that one tolerance is
  under one `f64` step, which my arithmetic puts near 4.5e10 mm, a gap of one
  tolerance cannot be stored at all. Exact predicates cannot recover a
  difference that was lost when a coordinate was rounded; the docs of
  `Tolerance` and [chapter 03](03-tolerances.md) say the same.

The grid that `validate()` uses to find candidate coincident pairs has its own
range argument, in the doc comment of `candidate_pairs`
(`crates/topology/src/validate.rs`); it is covered in chapter 05.

## What the corpus checks

`crates/numeric/tests/degenerate.rs` sweeps near-collinear and near-coplanar
points against exactly known answers; `crates/numeric/tests/orientation.rs`
checks antisymmetry and cyclic symmetry of `orient2d`, the sign change under
every swap in `orient3d`, invariance under exact translation, one-ulp and
one-subnormal offsets across the whole range, and agreement with integer
determinants on a grid of scales. The design's testing strategy (design.md,
Testing strategy) asked for these known-hard cases from phase 1 so that exact
predicates had a concrete regression target.

## Not covered

- `orient3d` has no caller in library code yet. The only library caller of
  `orient2d` is the loop-winding check in `validate()`; coincidence is used by
  `Line::between`, `validate()` and STEP import (`crates/step/src/import/gaps.rs`).
- `incircle` and `insphere` are not implemented; design.md assigns them to
  tessellation, not B-rep classification.
- Simulation of Simplicity is noted in design.md as the tool for true ties in
  intersection construction, and is not implemented.
- Whether to make 1-D extent comparisons exact is left open
  (enhancements.md, An exact extent predicate).

## References

1. J. R. Shewchuk, "Adaptive Precision Floating-Point Arithmetic and Fast
   Robust Geometric Predicates", *Discrete & Computational Geometry* 18,
   305-363 (1997). Named in design.md. Verified: title, author, venue, volume,
   pages and year confirmed on the author's page
   (https://www.cs.cmu.edu/~quake/robust.html, fetched); the paper's PDF text
   was searched for the algorithm and section names used above (Two-Sum,
   Two-Product, "Expansion Addition", "Expansion Scaling"). The error-bound
   constants are as quoted by the code's comments and were not re-checked.
2. docs/decisions.md, PR #29, #37, #40, #59, #62, #67, #75.

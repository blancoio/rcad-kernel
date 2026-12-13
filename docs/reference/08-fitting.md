# Fitting

Curve and surface fitting: parameters, the least-squares solver and its checks.

**Status: first draft.**

Merged at this commit: the `fit` crate's building blocks (task 30,
[PR #87](../decisions.md#pr-87--2026-12-12)): `FitTolerance`,
`Parameterization`, `BandedLeastSquares` and `check_schoenberg_whitney`.
Nothing yet builds a curve from them: curves through and near points (task
31), approximation to a tolerance and shared knots (task 32) and surfaces
from point grids (task 33) are planned, see [plan.md](../plan.md).

The crate is `crates/fit/`. It depends on `geometry` and `nurbs` only, as the
crate layout in [design.md](../design.md#crate-layout) has it, so the solver
stays out of the evaluation core. Evaluation in `nurbs` answers "given a
curve, where is it"; fitting answers "given points, what curve".

## Fit tolerance

`FitTolerance` (`tolerance.rs`) is a distance, finite and strictly positive:
zero is refused, the smallest positive value is accepted, and there is no
default. It is its own type and not `numeric::Tolerance`, because how closely
a fit follows its data and when two points count as one are different
questions with different sizes. It is not compared with the model's linear
tolerance anywhere yet; a fit tolerance below the model's is allowed
([enhancements.md](../enhancements.md#input-the-solver-and-parameters-refuse)
and the revisit line in PR #87).

Nothing consumes it at this commit. The design says a tolerance that is not
met is an error, not a flag, and that the maximum-error claim is exact at the
data points and a convex-hull (Bezier flatness) bound between them; both are
task 32, planned.

## Parameterization

`Parameterization` (`parameters.rs`) assigns each data point a parameter in
`[0, 1]`. Each step between consecutive points counts as its length raised
to an exponent `a`, and the running sums are divided by the total:

| Preset | Exponent | Reading |
|---|---|---|
| `UNIFORM` | 0 | every step counts the same |
| `CENTRIPETAL` (default) | 1/2 | square root of each step |
| `CHORD_LENGTH` | 1 | each step's length |

`Parameterization::new(a)` accepts `0 <= a <= 1`, both ends included, with
`-0.0` read as 0. The three presets are named constants, and the exponent is
a single number rather than an enum so the values between them stay
available. The centripetal choice follows Lee [1]; the reason it is the
default here is a measurement in the phase 3 research, recorded in PR #87
and plan.md: on uneven spacing, chord length overshot the data's extent by
424% and centripetal by 6%. The presets use `1`, `sqrt` and the length itself
rather than `powf`, so they are exact or correctly rounded.

`parameters` (model space, `Point3`) and `parameters_2d` (`Point2`, taking
distances in `(u, v)` as given) share one private function. What the output
guarantees: the first parameter is exactly 0, the last exactly 1, and each
is strictly greater than the one before. Failures, checked in this order:
fewer than two points, a coordinate that is not finite, a point equal to the
one before it (`RepeatedPoint`, for every exponent, uniform included), a
distance or total that overflows, and a step so small beside the total that
two parameters come out equal (`CoincidentParameters`, for example steps of 1
and 1e-20 by chord length). Equal parameters would make interpolation
singular later; the choice is to fail here. Skipping repeated points is
rejected because it would change which caller index each parameter belongs
to. Repeats that are not consecutive, such as a closed loop, are fine.

## Banded least squares by Givens QR

`BandedLeastSquares<K>` (`solver.rs`) solves `min |A x - b|` for `K`
right-hand sides at once, one per coordinate. The matrix `A` is given one
row at a time with `add_row(first, values, rhs)`: the row's non-zero values
are consecutive, start at column `first`, and are at most `bandwidth` wide.
Rows must arrive in order of their first column, which the rows of a
B-spline fit give when the data parameters increase. A row out of order, too
wide, past the last column or not finite is an error, and the system is left
as it was.

Each row is rotated into the upper-triangular factor `R` with Givens
rotations as it is added, and the right-hand sides are rotated alongside
(`Q^T b`). A rotation zeroes the incoming value `b` against the diagonal
entry `a` with `c = a / norm`, `s = b / norm`, where `norm = hypot(a, b)`;
`hypot` stops the norm overflowing or underflowing early. Because rows arrive
in order, no earlier row reaches past column `first + bandwidth - 1`, so `R`
never fills beyond the band and a row is absorbed in `bandwidth` steps.
Memory is `columns * bandwidth` whatever the number of rows, and each row
costs `O(bandwidth^2)`. `solve` then back-substitutes `R x = Q^T b`.

Where it comes from: the source comment attributes the Givens rotations to
Golub and Van Loan [2], chapter 5, and the row-by-row banded accumulation to
Lawson and Hanson [3]. I have not opened either to confirm the chapter or the
attribution (source to confirm); the code and PR #87 were written from those
books, not from another kernel's code.

Why not the alternatives (PR #87):

- **Normal equations** square the condition number and lose accuracy without
  saying so. Measured on rows `S V^T` with singular values 1 and 1e-8: about
  20% coefficient error against 4e-16 for QR. (The plan's earlier research
  figure was 27% against 1e-8; PR #87 notes the difference.)
- **Householder QR on the stored matrix** needs memory that grows with the
  data.
- **Unsorted rows** fill `R` beyond the band.

Measured accuracy of the banded solver itself is in PR #87: rows `Q S` with
singular values 1 and 1e-8, relative error 5e-9; rows `S V^T`, 4e-16.

## Rank and Schoenberg-Whitney checks

**Rank.** Before back substitution, `solve` takes the diagonal of `R`, which
is never negative. If `min R_ii / max R_ii` is strictly below
`RANK_RATIO_MIN` (1e-12), it fails with `RankDeficient` naming the column of
the smallest diagonal; exactly 1e-12 passes. Too few rows, or a column no
row touches, leaves a zero on the diagonal and fails the same way. The ratio
is also returned on success (`Solution::rank_ratio`) and is unchanged when
`A` is scaled. The tests pin the threshold exactly at, one ulp either side,
on diagonal matrices, and 1e-6 relative either side on rotated matrices with
known singular values (`crates/fit/tests/solver.rs`). The ratio is never
below `1 / cond` but can be far above it, so it can miss an ill-conditioned
system; that is an acknowledged limit
([enhancements.md](../enhancements.md#a-rank-check-that-can-miss-ill-conditioning)).
Rejected: a condition estimate, for now.

**Schoenberg-Whitney.** `check_schoenberg_whitney(knots, parameters)`
(`schoenberg_whitney.rs`) says whether the basis functions of a knot vector
can each be given a parameter of their own. The condition is due to
Schoenberg and Whitney [4], with the form used for splines in de Boor [5];
when it holds, the matrix of basis functions at the parameters has full
column rank, so the fit has a unique solution. Basis function `j` of degree
`p` is non-zero strictly inside `(knots[j], knots[j + p + 1])`, and the first
and last functions are also non-zero at the domain's start and end. The check
walks the functions in order and gives each the earliest unused parameter
inside its support that is strictly greater than the one the previous
function took (equal parameters give equal rows). Supports begin and end in
increasing order, so a parameter passed over is of no use to a later
function, and the greedy match succeeds whenever any match does. The first
function left without a parameter is reported in `SchoenbergWhitney { basis }`.
Parameters must be sorted and in the domain (`ParametersNotSorted`,
`ParameterOutOfDomain`).

Rejected: "every span has data", which tests show is neither necessary nor
sufficient (`data_in_every_span_is_not_sufficient` and
`data_in_every_span_is_not_necessary` in
`crates/fit/tests/schoenberg_whitney.rs`); and using the rank test itself,
which costs a solve and cannot name the function. PR #87 records that the
greedy check agreed with the solver's rank check on all 8192 subsets of a
13-point grid, for three knot vectors; the two are not proven to agree in
general ("Revisit: if the two ever disagree on real data").

## Interpolation and approximation (tasks 31-33)

Planned, task 31 to 33 in [plan.md](../plan.md), none merged:

- task 31: a least-squares curve for given knots and parameters in 2D and
  3D, interpolation, and prescribed end derivatives as vector constraints;
- task 32: approximation to a tolerance by inserting a knot at the worst
  residual and solving again, stopping at the tolerance, a knot budget,
  stalled progress or a Schoenberg-Whitney failure, with a tolerance not met
  being an error; and several curves on shared knots for lofts;
- task 33: a least-squares surface for given knots, surface approximation,
  and a corpus of hard inputs.

The plan rejects Dierckx's smoothing factor for task 32, since a
sum-of-squares budget cannot promise a maximum error. That reference is named
in plan.md only and has not been opened (source to confirm).

## References

1. E. T. Y. Lee, "Choosing nodes in parametric curve interpolation",
   *Computer-Aided Design* 21(6), 1989, pp. 363-370, DOI
   10.1016/0010-4485(89)90003-1. Named in PR #87. Verified by a Crossref
   lookup (title, author, venue, volume, issue, pages, DOI). The text itself
   was not opened: the attribution of the `a = 1/2` "centripetal" name to it
   is as the source comment states.
2. G. H. Golub and C. F. Van Loan, *Matrix Computations*. Named in PR #87 and
   in `solver.rs`. Existence confirmed by Crossref entries for the book's
   reviews; edition, publisher and the chapter 5 attribution not checked
   (source to confirm).
3. C. L. Lawson and R. J. Hanson, *Solving Least Squares Problems*, SIAM,
   1995 edition. Named in PR #87 and `solver.rs`.
   Existence, authors, year and publisher confirmed by Crossref; the
   attribution of the sequential banded accumulation not checked (source to
   confirm).
4. I. J. Schoenberg and A. Whitney, "On Polya frequency functions. III. The
   positivity of translation determinants with an application to the
   interpolation problem by spline curves", *Transactions of the American
   Mathematical Society* 74(2), 1953, p. 246 onward, DOI 10.2307/1990881.
   Named in the comment of `schoenberg_whitney.rs`. Verified by a Crossref
   lookup (title, authors, year, journal, volume, issue, first page, DOI).
   Not opened; that this paper states the condition in the form used is the
   source comment's claim.
5. C. de Boor, *A Practical Guide to Splines*, Springer, 1978 (later
   editions exist), DOI 10.1007/978-1-4612-6333-3. Named in PR #87 and in
   `schoenberg_whitney.rs` (chapter XIII). Title, author, publisher and year
   confirmed by Crossref; chapter number not checked (source to confirm).

The 424% / 6%, 20% / 4e-16 and 5e-9 figures are the author's measurements,
recorded in PR #87 and plan.md, and are not from a paper. Plan.md notes that
the phase 3 research's papers were recalled from memory, so the five books
and papers above are the only external sources used here.

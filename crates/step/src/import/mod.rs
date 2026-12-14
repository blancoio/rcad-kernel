//! Importing a body from an AP242 file: the inverse of
//! [`export_body`](crate::export_body), for the entities it writes.

mod assemble;
mod file;
mod gaps;
mod model;
mod pcurves;

use crate::{ImportError, Part21File};
use numeric::Tolerance;
use topology::{Body, IdSource};

/// The default linear import tolerance, in millimetres: ten times the
/// kernel's precision. See docs/design.md, Tolerance model.
pub const IMPORT_LINEAR_TOLERANCE_MM: f64 = 1e-4;

/// How a file is imported.
///
/// Non-exhaustive, so that a new option is not a breaking change: start from
/// [`ImportOptions::default`] and change what you need with the `with_`
/// setters.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ImportOptions {
    /// The tolerance every curve and surface is built with, and the body is
    /// checked at. Looser than the kernel's own, because files from other
    /// systems are less precise than the kernel that reads them.
    pub tolerance: Tolerance,
    /// Whether to take a looser tolerance from the file's own length
    /// uncertainty, when it states one at or over `tolerance`. Off by
    /// default: the file's value is then not read at all. See
    /// [`import_body`].
    pub use_file_uncertainty: bool,
}

impl Default for ImportOptions {
    /// [`IMPORT_LINEAR_TOLERANCE_MM`] and the kernel's angular tolerance.
    fn default() -> Self {
        let angular = Tolerance::default().angular();
        Self {
            // Both are positive and finite; the fallback cannot be reached.
            tolerance: Tolerance::new(IMPORT_LINEAR_TOLERANCE_MM, angular).unwrap_or_default(),
            use_file_uncertainty: false,
        }
    }
}

impl ImportOptions {
    /// These options with `tolerance` as the import tolerance.
    #[must_use]
    pub fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// These options with [`use_file_uncertainty`](Self::use_file_uncertainty)
    /// set to `on`.
    #[must_use]
    pub fn with_use_file_uncertainty(mut self, on: bool) -> Self {
        self.use_file_uncertainty = on;
        self
    }
}

/// Where an imported body's stable IDs came from.
///
/// Non-exhaustive, so that a new origin is not a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum IdOrigin {
    /// Read from the `rcad:<n>` names the exporter writes.
    Restored,
    /// Given out by the [`IdSource`] passed to [`import_body`], because an
    /// entity had no such name, two had the same one, or the source may
    /// already have given one of them out.
    Fresh,
}

/// Where an imported body's tolerance came from.
///
/// Non-exhaustive, so that a new origin is not a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToleranceOrigin {
    /// [`ImportOptions::tolerance`], as given.
    Options,
    /// The file's own length uncertainty, which was at or over the option's
    /// value and was asked for with [`ImportOptions::use_file_uncertainty`].
    File,
}

/// A body read from a file, with the tolerance it was built and checked at.
///
/// Non-exhaustive, so that a new field is not a breaking change.
#[non_exhaustive]
pub struct ImportedBody {
    pub body: Body,
    /// The tolerance the body was imported at, and must be worked on at:
    /// pass it to [`Body::validate`] and to anything that builds on the body.
    /// The growth limit is ten times it, so a body imported at the default
    /// has room for a stored value up to `1e-3` mm, and a guard band at
    /// `1e-2` mm. Each vertex and edge carries its own looseness, as the
    /// import measured it, in [`Vertex::tolerance`](topology::Vertex::tolerance)
    /// and [`Edge::tolerance`](topology::Edge::tolerance).
    pub tolerance: Tolerance,
    pub ids: IdOrigin,
    /// Whether `tolerance` is the option's or the file's.
    pub tolerance_origin: ToleranceOrigin,
}

/// Builds the one body in `file`: a `MANIFOLD_SOLID_BREP` on a
/// `CLOSED_SHELL`, or a `SHELL_BASED_SURFACE_MODEL` on one `OPEN_SHELL` or
/// `CLOSED_SHELL`, made of the entities [`export_body`](crate::export_body)
/// writes: lines, circles, planes and cylinders.
///
/// The file gives no p-curves, and its planes and cylinders are unbounded:
/// each halfedge's p-curve is worked out from its edge's curve, and each
/// surface's domain is the smallest that holds its face's p-curves, widened
/// by the linear tolerance in millimetres (not in angle). On a cylinder, a
/// face whose p-curves span a full turn to within the linear tolerance over
/// the radius, strictly, gets a domain of exactly one turn, and its p-curves
/// are moved by under that angle to meet and to fit in it; one at or past
/// that is refused. An edge's curve is trimmed where its vertices project
/// onto it. A placement's axis or reference direction may be omitted (`$`):
/// the axis is then +z, and the reference direction one that the kernel picks
/// square to the axis, which does not change the shape of these surfaces and
/// curves.
///
/// Stable IDs are restored from the entities' `rcad:<n>` names when every
/// entity of the body has one, no two are the same, and `ids` has given out
/// none of them; otherwise every entity gets a fresh ID from `ids`.
/// [`ImportedBody::ids`] says which. Either way `ids` never gives out an ID
/// of the body again.
///
/// Gaps are checked at the import tolerance, `options.tolerance` unless the
/// file's uncertainty is used (below): each vertex against the point where its
/// edge's curve is trimmed for it, exactly, and each edge's curve against the
/// surface of each face it bounds. A gap strictly under the tolerance is
/// accepted and kept as it is; one at or over it is an error. Lengths must be
/// in millimetres.
///
/// What is accepted is stored where it was measured. A vertex stores the
/// smallest `f64` at which it coincides, as [`Body::validate`] decides it,
/// with the point where each curve it bounds is trimmed for it, which is the
/// next `f64` above its largest gap. An edge stores the next `f64` above the
/// largest, over its halfedges, of the curve's distance from the face's
/// surface plus the arc its p-curve was moved round a cylinder to meet its
/// neighbours (net of whole turns), so that the surface at the p-curve is
/// within the edge's own value of the curve, to within the rounding of
/// working either out in `f64`. Each stores `None` when that is the kernel's
/// linear tolerance, `1e-5` mm, or less (for an edge, strictly under it), so
/// a body we wrote comes back as tight as it left. A vertex's gaps are on the
/// vertex only, not on its edges.
///
/// With [`ImportOptions::use_file_uncertainty`] on, the largest length
/// uncertainty the file states is read, after its units and before any gap.
/// When `u`, that value, is at least `options.tolerance`'s, the import
/// tolerance is the next `f64` above `u`, with the option's angular value, and
/// [`ImportedBody::tolerance_origin`] is [`ToleranceOrigin::File`]; so a gap
/// of exactly `u` is accepted. A smaller one is ignored. A value that is not
/// a positive, finite length is [`ImportError::Malformed`], naming the
/// `UNCERTAINTY_MEASURE_WITH_UNIT`. With the flag off the file's uncertainty
/// is not read at all.
///
/// Fails on the first entity the kernel cannot represent, or that does not
/// fit the others, naming its keyword and instance number; on the first
/// gap; and if the body fails [`Body::validate`] at the import tolerance.
/// Nothing is skipped or repaired.
pub fn import_body(
    file: &Part21File,
    options: &ImportOptions,
    ids: IdSource,
) -> Result<ImportedBody, ImportError> {
    let model = model::read_model(file)?;
    let from_file = if options.use_file_uncertainty {
        model::file_uncertainty(file, &model, options.tolerance.angular())?
    } else {
        None
    };
    // The file's tolerance is the next `f64` above its uncertainty, so it is
    // strictly over the option's exactly when the uncertainty is at least it.
    let (tolerance, tolerance_origin) = match from_file {
        Some(t) if t.linear() > options.tolerance.linear() => (t, ToleranceOrigin::File),
        _ => (options.tolerance, ToleranceOrigin::Options),
    };
    let derived = pcurves::derive(&model, tolerance)?;
    let measured = gaps::check(&model, &derived, tolerance)?;
    let (body, ids) = assemble::assemble(&model, &derived, &measured, tolerance, ids)?;
    Ok(ImportedBody {
        body,
        tolerance,
        ids,
        tolerance_origin,
    })
}

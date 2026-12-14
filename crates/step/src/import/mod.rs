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
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// Where an imported body's stable IDs came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdOrigin {
    /// Read from the `rcad:<n>` names the exporter writes.
    Restored,
    /// Given out by the [`IdSource`] passed to [`import_body`], because an
    /// entity had no such name, two had the same one, or the source may
    /// already have given one of them out.
    Fresh,
}

/// Where an imported body's tolerance came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToleranceOrigin {
    /// [`ImportOptions::tolerance`], as given.
    Options,
    /// The file's own length uncertainty, which was at or over the option's
    /// value and was asked for with [`ImportOptions::use_file_uncertainty`].
    File,
}

/// A body read from a file, with the tolerance it was built and checked at.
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
/// Gaps are checked at `options.tolerance`: each vertex against the point
/// where its edge's curve is trimmed for it, exactly, and each edge's curve
/// against the surface of each face it bounds. A gap strictly under the
/// tolerance is accepted and kept as it is; one at or over it is an error.
/// Lengths must be in millimetres.
///
/// Fails on the first entity the kernel cannot represent, or that does not
/// fit the others, naming its keyword and instance number; on the first
/// gap; and if the body fails [`Body::validate`] at `options.tolerance`.
/// Nothing is skipped or repaired.
pub fn import_body(
    file: &Part21File,
    options: &ImportOptions,
    ids: IdSource,
) -> Result<ImportedBody, ImportError> {
    let model = model::read_model(file)?;
    let (tolerance, tolerance_origin) = if options.use_file_uncertainty {
        match model::file_uncertainty(file, &model)? {
            // `u` is positive and below `f64::MAX`, so its next `f64` up is
            // positive and finite and the tolerance is not refused. It is
            // used when strictly over the option's, which is when `u` is
            // at least the option's: a gap exactly at `u` is then strictly
            // under the tolerance.
            Some(u) if u.next_up() > options.tolerance.linear() => {
                match options.tolerance.with_linear_at_least(u.next_up()) {
                    Ok(raised) => (raised, ToleranceOrigin::File),
                    Err(_) => (options.tolerance, ToleranceOrigin::Options),
                }
            }
            Some(_) => (options.tolerance, ToleranceOrigin::Options),
            None => (options.tolerance, ToleranceOrigin::Options),
        }
    } else {
        (options.tolerance, ToleranceOrigin::Options)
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

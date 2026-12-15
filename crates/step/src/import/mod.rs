//! Importing a body from an AP242 file: the inverse of
//! [`export_body`](crate::export_body), for the entities it writes.

mod assemble;
mod file;
mod gaps;
mod model;
mod pcurves;
mod spline;
mod units;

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
    /// systems are less precise than the kernel that reads them. Its linear
    /// value is in millimetres whatever the file's length unit.
    pub tolerance: Tolerance,
}

impl Default for ImportOptions {
    /// [`IMPORT_LINEAR_TOLERANCE_MM`] and the kernel's angular tolerance.
    fn default() -> Self {
        let angular = Tolerance::default().angular();
        Self {
            // Both are positive and finite; the fallback cannot be reached.
            tolerance: Tolerance::new(IMPORT_LINEAR_TOLERANCE_MM, angular).unwrap_or_default(),
        }
    }
}

/// Where an imported body's stable IDs came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdOrigin {
    /// Read from the `rcad:<n>` names the exporter writes. A free halfedge
    /// has no entity in the file, so no name: it gets the numbers just above
    /// the highest restored one.
    Restored,
    /// Given out by the [`IdSource`] passed to [`import_body`], because an
    /// entity had no such name, two had the same one, the source may
    /// already have given one of them out, or no number is left above the
    /// highest name for the free halfedges.
    Fresh,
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
}

/// Several solids, or several surface models, in one representation are one
/// body with a shell each; a shell used by two items, or twice by one, is
/// refused. A solid beside a sheet, or pieces in different representations,
/// are several bodies.
///
/// Builds the one body in `file`: a `MANIFOLD_SOLID_BREP` on a
/// `CLOSED_SHELL`, or a `SHELL_BASED_SURFACE_MODEL` on one `OPEN_SHELL` or
/// `CLOSED_SHELL`, made of the entities [`export_body`](crate::export_body)
/// writes: lines, circles, planes and cylinders, and spline curves on planes.
///
/// A spline curve is a `B_SPLINE_CURVE_WITH_KNOTS`, or with weights its combined
/// instance with `RATIONAL_B_SPLINE_CURVE`, of degree 25 or less (a higher one
/// is unsupported). Knots that are not clamped are clamped, keeping the shape and
/// the parameter. The edge takes the part of the curve from where its first
/// vertex is on it to where its last is, with the curve's own parameters; a
/// vertex off the curve is a gap as for any curve. A closed edge on one vertex
/// takes the whole curve if the vertex is at an end of its domain; an unclamped
/// closed curve with the vertex inside is restarted there over one period; a
/// clamped one is unsupported. The p-curve on a plane keeps the curve's knots and
/// weights ([`NurbsCurve::pcurve_on_plane`](nurbs::NurbsCurve::pcurve_on_plane)),
/// and a spline on any other surface is unsupported. A spline the `nurbs` crate
/// would refuse is malformed, with its reason in the detail.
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
/// An `EDGE_CURVE` used once in an `OPEN_SHELL` is a boundary edge: its
/// other side is a free halfedge, with no loop and no p-curve, and the free
/// halfedges are linked into the boundary cycles. Used once in a
/// `CLOSED_SHELL`, or other than once each way elsewhere, it is refused. A
/// vertex where two boundary cycles touch is refused as a pinched boundary.
/// The model gives the body's kind: a `MANIFOLD_SOLID_BREP` is a solid, and
/// a `SHELL_BASED_SURFACE_MODEL` a sheet, with or without free halfedges.
///
/// Stable IDs are restored from the entities' `rcad:<n>` names when every
/// entity in the file has one, no two are the same, and `ids` has given out
/// none of them; the free halfedges, which have no entity, then get the
/// numbers just above the highest name, in the order their edges are met in
/// the file. Otherwise every entity gets a fresh ID from `ids`, the free
/// halfedges after all the others, and so also above them (this includes a
/// highest name too near `u64::MAX` for the free halfedges to follow it).
/// [`ImportedBody::ids`] says which. Either way `ids` never gives out an ID
/// of the body again.
///
/// Gaps are checked at `options.tolerance`: each vertex against the point
/// where its edge's curve is trimmed for it, exactly, and each edge's curve
/// against the surface of each face it bounds. A gap strictly under the
/// tolerance is accepted and kept as it is; one at or over it is an error.
///
/// Lengths are scaled from the file's length unit to millimetres as they are
/// read: an SI metre with a prefix from exa to atto or none, or a unit
/// converted from one, such as the inch. The options' tolerance is in
/// millimetres whatever the file's unit. The factor of a converted unit is the
/// one the file gives; its name is not read. The plane angle unit, radians or
/// degrees, is read and checked but no entity the importer reads holds an
/// angle. A file with no length unit, with several length or several plane
/// angle units in the body's context, or with a unit the importer does not
/// know is an error, even if it has no angle. So is a length that overflows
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
    let derived = pcurves::derive(&model, options.tolerance)?;
    let measured = gaps::check(&model, &derived, options.tolerance)?;
    let (body, origin) = assemble::assemble(&model, &derived, &measured, options.tolerance, ids)?;
    Ok(ImportedBody {
        body,
        tolerance: options.tolerance,
        ids: origin,
    })
}

//! Surfaces built from curves.
//!
//! [`extrude_line`], [`extrude_circle`] and [`extrude_spline`] push a profile
//! curve along a direction. The kind of surface follows the type of the
//! profile: a line gives a [`Plane`](geometry::Plane), a circle along its own
//! axis a [`Cylinder`](geometry::Cylinder), and anything else a
//! [`NurbsSurface`](nurbs::NurbsSurface). A spline that happens to be straight
//! or circular stays a spline. The result says how the profile's parameter and
//! the distance pushed map onto the surface's `(u, v)`, in a [`ParameterMap`].
//!
//! [`make_compatible`] gives several curves one domain, one degree and one knot
//! vector, and [`ruled`] joins two of them with straight lines: the result is
//! always a [`NurbsSurface`](nurbs::NurbsSurface), whatever the curves are.
//!
//! [`line_up_sections`] comes before them: it checks that sections pair up, turns each to
//! the way of the one before it, and for closed sections moves the start to where the twist
//! is least. It says what it did, and can be told to leave the sections as given.

//! # Example
//!
//! An arc of radius 2 and 1.5 rad, pushed 3 mm along a slanted direction, is a
//! spline surface. Its point at `(u, v)` is the arc's point at `u` plus `v` along
//! the unit direction.
//!
//! ```
//! use construct::{ExtrudedSurface, extrude_circle};
//! use geometry::{Circle, Curve, Frame, ParameterRange, Point3, Surface, Vector3};
//! use numeric::Tolerance;
//!
//! let tolerance = Tolerance::default();
//! let frame = Frame::new(
//!     Point3::new(0.0, 0.0, 0.0),
//!     Vector3::new(0.0, 0.0, 1.0),
//!     Vector3::new(1.0, 0.0, 0.0),
//!     tolerance,
//! )?;
//! let arc = Circle::new(frame, 2.0, ParameterRange::new(0.0, 1.5)?, tolerance)?;
//! let direction = Vector3::new(0.0, 0.6, 0.8);
//! let extrusion = extrude_circle(&arc, direction, 3.0, tolerance)?;
//! assert!(matches!(extrusion.surface, ExtrudedSurface::Spline(_)));
//!
//! // The arc's start, pushed 3 mm, is the surface's point at the mapped parameters.
//! let (u, v) = extrusion.map.apply(0.0, 3.0);
//! let point = extrusion.surface.as_surface().evaluate(u, v)?;
//! assert!((point - Point3::new(2.0, 1.8, 2.4)).length() < 1e-12);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

//! # Example: a ruled surface
//!
//! Two lines on different domains are made compatible, and the surface between
//! them is linear in `v`. Here it is a flat strip: the point at `(u, v)` is
//! `4t` along x and `2v` along y, with `t` the fraction of the first line's
//! domain.
//!
//! ```
//! use construct::ruled;
//! use geometry::Point3;
//! use nurbs::{KnotVector, NurbsCurve, NurbsError};
//! use numeric::Tolerance;
//!
//! fn line(p: Point3, q: Point3, start: f64, end: f64) -> Result<NurbsCurve, NurbsError> {
//!     NurbsCurve::new(
//!         KnotVector::new(1, vec![start, start, end, end])?,
//!         vec![p, q],
//!         vec![1.0, 1.0],
//!     )
//! }
//!
//! let a = line(Point3::new(0.0, 0.0, 0.0), Point3::new(4.0, 0.0, 0.0), 1.0, 3.0)?;
//! let b = line(Point3::new(0.0, 2.0, 0.0), Point3::new(4.0, 2.0, 0.0), 0.0, 1.0)?;
//! let strip = ruled(&a, &b, Tolerance::default())?;
//!
//! // `u` is the first line's parameter; `v` runs from the first line to the second.
//! let point = strip.surface.point_at(2.5, 0.25)?;
//! assert!((point - Point3::new(3.0, 0.5, 0.0)).length() < 1e-12);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod compatible;
mod error;
mod extrude;
mod extrusion;
mod ruled;
mod sections;

pub use compatible::{CompatibleCurve, DomainMap, KNOT_MERGE, make_compatible};
pub use error::ConstructError;
pub use extrude::{extrude_circle, extrude_line, extrude_spline};
pub use extrusion::{ExtrudedSurface, Extrusion, ParameterMap};
pub use ruled::{RuledSurface, ruled};
pub use sections::{LineUpOptions, LinedUp, SectionChange, StartMove, line_up_sections};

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
//! [`revolve_line`], [`revolve_circle`] and [`revolve_spline`] turn a profile
//! about an axis. A line parallel to the axis gives a
//! [`Cylinder`](geometry::Cylinder), a perpendicular one a
//! [`Plane`](geometry::Plane) widened by the linear tolerance, and anything
//! else a [`NurbsSurface`](nurbs::NurbsSurface) with `u` round the axis, the
//! turn spline's own parameter (see `nurbs::AngleMap`), and `v` along the
//! profile. A [`RevolutionMap`] says where the turned profile lies, and
//! [`CollapsedSides`] which ends of the profile are on the axis.
//!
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

mod error;
mod extrude;
mod extrusion;
mod revolution;
mod revolve;

pub use error::ConstructError;
pub use extrude::{extrude_circle, extrude_line, extrude_spline};
pub use extrusion::{ExtrudedSurface, Extrusion, ParameterMap};
pub use revolution::{CollapsedSides, Revolution, RevolutionMap, RevolvedSurface};
pub use revolve::{revolve_circle, revolve_line, revolve_spline};

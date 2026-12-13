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
//! # Frames along a path
//!
//! [`frenet_frame`], [`fixed_direction_frame`] and [`double_reflection`] give
//! the frames a sweep places its profile in: `z` along the path's unit tangent,
//! `x` the rule's normal and `y` their cross product. The first two are
//! pointwise. [`double_reflection`] is one step of the rotation-minimising
//! method of Wang, Juttler, Zheng and Liu (2008), from one frame to the next.
//! Their failures are the [`FrameError`]s.
//!
//! [`PathFrames`] gives the frame at any parameter of a smooth path by one of
//! the [`FrameRule`]s: rotation-minimising (the default), fixed direction or
//! Frenet. The rotation-minimising frames are carried by double reflection
//! between samples fixed by the path and the tolerance alone, so asking for
//! more frames never changes one already given. See [`PathFrames`] for the
//! sampling rule and [`STEP_ERROR`], [`INITIAL_STEPS_PER_PIECE`] and
//! [`MAX_STEPS`] for its constants.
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
mod frames;
mod path_frames;
mod revolution;
mod revolve;

pub use error::ConstructError;
pub use extrude::{extrude_circle, extrude_line, extrude_spline};
pub use extrusion::{ExtrudedSurface, Extrusion, ParameterMap};
pub use frames::{FrameError, double_reflection, fixed_direction_frame, frenet_frame};
pub use path_frames::{FrameRule, INITIAL_STEPS_PER_PIECE, MAX_STEPS, PathFrames, STEP_ERROR};
pub use revolution::{CollapsedSides, Revolution, RevolutionMap, RevolvedSurface};
pub use revolve::{revolve_circle, revolve_line, revolve_spline};

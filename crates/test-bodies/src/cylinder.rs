use crate::place::{Flat, Place, SharedCurve2, check_size, straight};
use crate::{BodyError, Facts, TestBody};
use geometry::{Curve, Cylinder, Frame, ParameterRange, Point2, Vector2};
use numeric::Tolerance;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;
use topology::{Body, Corner, EdgeGeometry, FaceGeometry, IdSource};

/// A cylinder standing on local z = 0 about the z axis, with its seam on the +x
/// side.
///
/// Fails with [`BodyError::Size`] for a size out of range and
/// [`BodyError::TooFar`] for a placement too far away.
pub fn cylinder(
    radius: f64,
    height: f64,
    placement: &Frame,
    tolerance: Tolerance,
) -> Result<TestBody, BodyError> {
    let place = Place::new(placement, tolerance)?;
    check_size("radius", radius, tolerance)?;
    check_size("height", height, tolerance)?;

    // u goes round from the seam, v up from the base.
    let turn = ParameterRange::FULL_TURN;
    let up = ParameterRange::new(0.0, height)?;
    let side = Cylinder::new(*placement, radius, turn, up, tolerance)?;

    // Seen from outside, each rim runs anticlockwise round its cap. On the side
    // that is with u at the top and against it at the bottom.
    let cap = |top: bool| -> Result<(FaceGeometry, EdgeGeometry), BodyError> {
        let flat = Flat {
            axis: 2,
            up: top,
            centre: [0.0, 0.0, if top { height } else { 0.0 }],
            reach: [2.0 * radius; 2],
        };
        let (curve, along) = flat.circle(&place, radius)?;
        let against = if top {
            straight(Point2::new(0.0, height), Vector2::new(1.0, 0.0), turn)?
        } else {
            straight(Point2::new(TAU, 0.0), Vector2::new(-1.0, 0.0), turn)?
        };
        let face = FaceGeometry {
            surface: flat.surface(&place)?,
            pcurves: Vec::new(),
        };
        let rim = EdgeGeometry {
            curve,
            along,
            against,
        };
        Ok((face, rim))
    };

    // The seam runs up. Going up, the side is on its left at the end of the
    // turn; coming down, at its start.
    let seam = place.line([radius, 0.0, 0.0], [radius, 0.0, height])?;
    let on_side = |u: f64| -> Result<SharedCurve2, BodyError> {
        straight(Point2::new(u, 0.0), Vector2::new(0.0, 1.0), seam.domain())
    };
    let seam_edge = EdgeGeometry {
        along: on_side(TAU)?,
        against: on_side(0.0)?,
        curve: Arc::new(seam),
    };

    // The side is the first face, bounded by a lone vertex at the bottom of the
    // seam. A closed edge there cuts off the bottom cap, the seam climbs to the
    // top, and a closed edge there cuts off the top cap.
    let mut body = Body::new(IdSource::new());
    let bound = body.make_vertex_face_shell(place.point([radius, 0.0, 0.0]), Arc::new(side))?;
    let lone = Corner::LoneVertex(bound);
    let (face, rim) = cap(false)?;
    let base = body.make_edge_face(lone, lone, rim, Some(face))?;
    let on_side = body.halfedges().get(base)?.twin();
    let top = place.point([radius, 0.0, height]);
    let rising = body.make_edge_vertex(Corner::Before(on_side), top, seam_edge)?;
    let at_top = Corner::Before(body.halfedges().get(rising)?.twin());
    let (face, rim) = cap(true)?;
    body.make_edge_face(at_top, at_top, rim, Some(face))?;

    Ok(TestBody {
        body,
        facts: Facts {
            vertices: 2,
            edges: 3,
            faces: 3,
            loops: 3,
            genus: 0,
            area: TAU * radius * (height + radius),
            volume: PI * radius * radius * height,
        },
    })
}

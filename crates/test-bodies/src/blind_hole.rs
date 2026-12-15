use crate::block::Block;
use crate::place::{Flat, Place, check_size, straight};
use crate::prism::{self, Face};
use crate::{BodyError, Facts, TestBody};
use geometry::{Circle, Circle2, Curve, Cylinder, Frame, ParameterRange, Point2, Vector2, Winding};
use numeric::Tolerance;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;
use topology::{Corner, EdgeGeometry, FaceGeometry};

/// A round hole with a flat floor, drilled down from the top of a block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlindHole {
    /// The axis, in the block's local x and y.
    pub centre: [f64; 2],
    pub radius: f64,
    pub depth: f64,
}

/// A [`block`](crate::block) with a hole in its top that does not reach the
/// bottom. The seam of the hole is on its local +x side.
///
/// A hole right through, which has genus 1, can't be built with today's Euler
/// operators: each of them keeps a shell's genus.
///
/// Fails with [`BodyError::Size`] for a size out of range, and for a hole that
/// leaves less than the linear tolerance between itself and a side or the
/// bottom; and with [`BodyError::TooFar`] for a placement too far away.
pub fn block_with_blind_hole(
    size: [f64; 3],
    hole: BlindHole,
    placement: &Frame,
    tolerance: Tolerance,
) -> Result<TestBody, BodyError> {
    let place = Place::new(placement, tolerance)?;
    let block = Block::new(size, place)?;
    let BlindHole {
        centre: [x, y],
        radius,
        depth,
    } = hole;
    let [a, b, height] = size;
    let floor = height - depth;
    for (what, value) in [
        ("radius of the hole", radius),
        ("depth of the hole", depth),
        ("wall at x = 0", x - radius),
        ("wall at the far x", a - x - radius),
        ("wall at y = 0", y - radius),
        ("wall at the far y", b - y - radius),
        ("floor under the hole", floor),
    ] {
        check_size(what, value, tolerance)?;
    }

    // The wall is a cylinder with v up from the floor, whose normal points away
    // from the axis: into the solid. So the face's sense is false, and seen in
    // (u, v) its loop runs clockwise: with u at the top, down the seam at the
    // end of the turn, against u at the floor, and up the seam at the start.
    let turn = ParameterRange::FULL_TURN;
    let up = ParameterRange::new(0.0, depth)?;
    let frame_at = |z: f64| {
        let origin = place.point([x, y, z]);
        Frame::new(origin, place.axis(2), place.axis(0), tolerance)
    };
    let wall = Cylinder::new(frame_at(floor)?, radius, turn, up, tolerance)?;
    let with_u = |v: f64| straight(Point2::new(0.0, v), Vector2::new(1.0, 0.0), turn);

    // Both circles run anticlockwise seen from above.
    let on_top = Circle2::new(
        block.flat(Face::Top).uv([x, y, height]),
        Vector2::new(radius, 0.0),
        Winding::CounterClockwise,
        turn,
    )?;
    let rim = EdgeGeometry {
        curve: Arc::new(Circle::new(frame_at(height)?, radius, turn, tolerance)?),
        along: with_u(depth)?,
        against: Arc::new(on_top),
    };
    let floor_face = Flat {
        axis: 2,
        up: true,
        centre: [x, y, floor],
        reach: [2.0 * radius; 2],
    };
    let (curve, along) = floor_face.circle(&place, radius)?;
    let floor_rim = EdgeGeometry {
        curve,
        along,
        against: with_u(0.0)?,
    };

    let [seam_top, seam_floor] = [height, floor].map(|z| [x + radius, y, z]);
    let seam = place.run(seam_top, seam_floor, depth)?;
    let down = |u: f64| {
        straight(
            Point2::new(u, depth),
            Vector2::new(0.0, -1.0),
            seam.domain(),
        )
    };
    let seam_edge = EdgeGeometry {
        along: down(TAU)?,
        against: down(0.0)?,
        curve: Arc::new(seam),
    };

    // An edge across the top to where the seam will start. Taking it away again
    // leaves that vertex as a hole in the top.
    let corner = [0.0, 0.0, height];
    let bridge = place.line(corner, seam_top)?;
    let on_top = block
        .flat(Face::Top)
        .pcurve(corner, seam_top, bridge.domain())?;
    let bridge = EdgeGeometry {
        curve: Arc::new(bridge),
        along: on_top.clone(),
        against: on_top,
    };

    let (mut body, top) = prism::build(&block)?;
    let bridge = body.make_edge_vertex(Corner::Before(top), place.point(seam_top), bridge)?;
    let lone = Corner::LoneVertex(body.kill_edge_make_hole(bridge)?);
    // As for a cylinder: a closed edge makes the wall, the seam goes down it,
    // and a closed edge there cuts off the floor.
    let wall = FaceGeometry {
        surface: Arc::new(wall),
        pcurves: Vec::new(),
    };
    let on_wall = body.make_edge_face(lone, lone, rim, Some(wall))?;
    let falling =
        body.make_edge_vertex(Corner::Before(on_wall), place.point(seam_floor), seam_edge)?;
    let at_floor = Corner::Before(body.halfedges().get(falling)?.twin());
    let floor_face = FaceGeometry {
        surface: floor_face.surface(&place)?,
        pcurves: Vec::new(),
    };
    body.make_edge_face(at_floor, at_floor, floor_rim, Some(floor_face))?;
    let wall = body.halfedges().get(on_wall)?.parent_loop();
    let wall = wall.ok_or(topology::TopologyError::FreeHalfEdge)?;
    body.set_face_sense(body.loops().get(wall)?.face(), false)?;

    let block = block.facts();
    let facts = Facts {
        vertices: block.vertices + 2,
        edges: block.edges + 3,
        faces: block.faces + 2,
        loops: block.loops + 3,
        // The floor has the area that the top lost.
        area: block.area + TAU * radius * depth,
        volume: block.volume - PI * radius * radius * depth,
        ..block
    };
    Ok(TestBody { body, facts })
}

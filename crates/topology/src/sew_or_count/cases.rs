//! The three cases with flat faces only. Counts are (V, E, F, L, S, G),
//! worked out by hand.

use super::*;
use crate::IdSource;

/// The block `[0, 2]^3` with `[1, 3]^3`: three whole squares and three L
/// shapes from each. V: 7 corners of each and 6 crossings, 20; E = 3V/2,
/// since three edges meet at every vertex.
const UNION: [usize; 6] = [20, 30, 12, 12, 1, 0];

/// The slab `[0, 3] x [0, 1] x [0, 1]` less the block `[1, 2] x [-1, 2] x
/// [-1, 2]`: two unit cubes, each V 8, E 12, F 6, L 6.
const SLAB: [usize; 6] = [16, 24, 12, 12, 2, 0];

/// The block `[0, 3] x [0, 2] x [0, 2]` less `[2, 4] x [1, 3] x [-1, 3]`: a
/// prism on an L of six corners, V 12, E 18, F 8.
const NOTCH: [usize; 6] = [12, 18, 8, 8, 1, 0];

/// The faces of `shell` that the other operand leaves whole.
fn whole(body: &Body, shell: Handle<Shell>, corners: &[[P; 4]]) -> Vec<StableId> {
    let faces: Vec<_> = corners.iter().map(|c| face_with(body, shell, c)).collect();
    ids_of(body, &faces)
}

fn square(axis: usize, at: f64, [a, b]: [f64; 2]) -> [P; 4] {
    [[a, a], [b, a], [b, b], [a, b]].map(|[s, t]| {
        let mut p = [0.0; 3];
        p[axis] = at;
        p[(axis + 1) % 3] = s;
        p[(axis + 2) % 3] = t;
        p
    })
}

const UNIT: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

fn shifted(corners: [[f64; 2]; 4], dx: f64) -> [[f64; 2]; 4] {
    corners.map(|[x, y]| [x + dx, y])
}

#[test]
fn union_of_two_blocks_by_sewing() {
    let mut body = Body::new(IdSource::new());
    let a = prism(
        &mut body,
        &[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
        0.0,
        2.0,
    );
    let b = prism(
        &mut body,
        &[[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]],
        1.0,
        2.0,
    );
    let mut kept_whole = whole(&body, a, &[0, 1, 2].map(|k| square(k, 0.0, [0.0, 2.0])));
    kept_whole.extend(whole(
        &body,
        b,
        &[0, 1, 2].map(|k| square(k, 3.0, [1.0, 3.0])),
    ));

    split(
        &mut body,
        a,
        [2.0, 2.0, 0.0],
        [2.0, 2.0, 2.0],
        [2.0, 2.0, 1.0],
    );
    split(
        &mut body,
        a,
        [2.0, 0.0, 2.0],
        [2.0, 2.0, 2.0],
        [2.0, 1.0, 2.0],
    );
    split(
        &mut body,
        a,
        [0.0, 2.0, 2.0],
        [2.0, 2.0, 2.0],
        [1.0, 2.0, 2.0],
    );
    split(
        &mut body,
        b,
        [1.0, 1.0, 3.0],
        [1.0, 1.0, 1.0],
        [1.0, 1.0, 2.0],
    );
    split(
        &mut body,
        b,
        [1.0, 3.0, 1.0],
        [1.0, 1.0, 1.0],
        [1.0, 2.0, 1.0],
    );
    split(
        &mut body,
        b,
        [3.0, 1.0, 1.0],
        [1.0, 1.0, 1.0],
        [2.0, 1.0, 1.0],
    );
    cut(
        &mut body,
        a,
        &[[2.0, 1.0, 2.0], [1.0, 1.0, 2.0], [1.0, 2.0, 2.0]],
    );
    cut(
        &mut body,
        a,
        &[[2.0, 2.0, 1.0], [2.0, 1.0, 1.0], [2.0, 1.0, 2.0]],
    );
    cut(
        &mut body,
        a,
        &[[1.0, 2.0, 2.0], [1.0, 2.0, 1.0], [2.0, 2.0, 1.0]],
    );
    cut(
        &mut body,
        b,
        &[[2.0, 1.0, 1.0], [2.0, 2.0, 1.0], [1.0, 2.0, 1.0]],
    );
    cut(
        &mut body,
        b,
        &[[1.0, 2.0, 1.0], [1.0, 2.0, 2.0], [1.0, 1.0, 2.0]],
    );
    cut(
        &mut body,
        b,
        &[[1.0, 1.0, 2.0], [2.0, 1.0, 2.0], [2.0, 1.0, 1.0]],
    );

    let mut unwanted = faces_at(&body, a, [2.0, 2.0, 2.0]);
    unwanted.extend(faces_at(&body, b, [1.0, 1.0, 1.0]));
    assert_eq!(unwanted.len(), 6);
    body.remove_faces(&unwanted).unwrap();
    let (p, q) = ([2.0, 2.0, 1.0], [2.0, 1.0, 1.0]);
    let pair = (free(&body, p, q), free(&body, q, p));
    sew(&mut body, pair.0, pair.1);

    realize(&mut body);
    check(&body, UNION, 15.0);
    assert_eq!(kept(&body, &kept_whole), kept_whole.len());
}

/// Each face of the union after the first, as the chain of points that
/// closes it off the rest (the first and last already there) and a vertex
/// on its existing path, if it has one.
const UNION_FACES: [(&[P], Option<P>); 10] = [
    (
        &[[0., 0., 0.], [0., 0., 2.], [2., 0., 2.], [2., 0., 0.]],
        None,
    ),
    (
        &[[0., 0., 2.], [0., 2., 2.], [0., 2., 0.]],
        Some([0., 0., 0.]),
    ),
    (
        &[
            [2., 0., 2.],
            [2., 1., 2.],
            [2., 1., 1.],
            [2., 2., 1.],
            [2., 2., 0.],
        ],
        Some([2., 0., 0.]),
    ),
    (
        &[[2., 2., 1.], [1., 2., 1.], [1., 2., 2.], [0., 2., 2.]],
        Some([0., 2., 0.]),
    ),
    (
        &[[2., 1., 2.], [1., 1., 2.], [1., 2., 2.]],
        Some([0., 0., 2.]),
    ),
    (
        &[
            [2., 1., 1.],
            [3., 1., 1.],
            [3., 3., 1.],
            [1., 3., 1.],
            [1., 2., 1.],
        ],
        Some([2., 2., 1.]),
    ),
    (
        &[[3., 1., 1.], [3., 1., 3.], [1., 1., 3.], [1., 1., 2.]],
        Some([2., 1., 2.]),
    ),
    (
        &[[1., 3., 1.], [1., 3., 3.], [1., 1., 3.]],
        Some([1., 2., 2.]),
    ),
    (
        &[[3., 3., 1.], [3., 3., 3.], [3., 1., 3.]],
        Some([3., 1., 1.]),
    ),
    (&[[3., 3., 3.], [1., 3., 3.]], Some([1., 3., 1.])),
];

#[test]
fn union_of_two_blocks_by_counting() {
    let ids = IdSource::new();
    let mut operands = Body::new(ids.clone());
    let a = prism(
        &mut operands,
        &[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
        0.0,
        2.0,
    );
    let kept_whole = whole(&operands, a, &[0, 1, 2].map(|k| square(k, 0.0, [0.0, 2.0])));

    let mut body = Body::new(ids);
    let bottom = [[0., 0., 0.], [2., 0., 0.], [2., 2., 0.], [0., 2., 0.]].map(pt);
    let (rest, _) = polygon(&mut body, &bottom);
    let rest = body.loops.get(rest).unwrap().face;
    for (points, via) in UNION_FACES {
        chain(&mut body, rest, points, via);
    }

    realize(&mut body);
    check(&body, UNION, 15.0);
    assert_eq!(kept(&body, &kept_whole), 0);
}

#[test]
fn slab_cut_in_two_by_sewing() {
    let mut body = Body::new(IdSource::new());
    let slab = prism(
        &mut body,
        &shifted(UNIT, 0.0).map(|[x, y]| [3.0 * x, y]),
        0.0,
        1.0,
    );
    let block = prism(
        &mut body,
        &[[1.0, -1.0], [1.0, 2.0], [2.0, 2.0], [2.0, -1.0]],
        -1.0,
        3.0,
    );
    let ends = [0.0, 3.0].map(|x| square(0, x, [0.0, 1.0]));
    let kept_whole = whole(&body, slab, &ends);

    for x in [1.0, 2.0] {
        for [_, y, z] in square(0, 0.0, [0.0, 1.0]) {
            split(&mut body, slab, [x - 1.0, y, z], [3.0, y, z], [x, y, z]);
        }
        let ring = square(0, x, [0.0, 1.0]);
        for k in 0..4 {
            cut(&mut body, slab, &[ring[k], ring[(k + 1) % 4]]);
        }
    }
    let near = face_with(&body, block, &square(0, 1.0, [-1.0, 2.0]));
    let near = ring_in_face(
        &mut body,
        near,
        [1.0, -1.0, -1.0],
        &square(0, 1.0, [0.0, 1.0]),
    );
    let far = face_with(&body, block, &square(0, 2.0, [-1.0, 2.0]));
    let mut ring = square(0, 2.0, [0.0, 1.0]);
    ring.reverse();
    let far = ring_in_face(&mut body, far, [2.0, -1.0, -1.0], &ring);

    let mut unwanted = body.shells.get(block).unwrap().faces.clone();
    unwanted.retain(|&f| f != near && f != far);
    for k in 0..4 {
        let (p, q) = (square(0, 1.0, [0.0, 1.0])[k], square(0, 2.0, [0.0, 1.0])[k]);
        let r = square(0, 2.0, [0.0, 1.0])[(k + 1) % 4];
        unwanted.push(face_with(&body, slab, &[p, q, r]));
    }
    body.remove_faces(&unwanted).unwrap();
    for x in [1.0, 2.0] {
        let [p, q, ..] = square(0, x, [0.0, 1.0]);
        let pair = (free(&body, p, q), free(&body, q, p));
        sew(&mut body, pair.0, pair.1);
    }

    realize(&mut body);
    check(&body, SLAB, 2.0);
    assert_eq!(kept(&body, &kept_whole), kept_whole.len());
}

#[test]
fn slab_cut_in_two_by_counting() {
    let ids = IdSource::new();
    let mut operand = Body::new(ids.clone());
    let slab = prism(&mut operand, &UNIT.map(|[x, y]| [3.0 * x, y]), 0.0, 1.0);
    let kept_whole = whole(
        &operand,
        slab,
        &[0.0, 3.0].map(|x| square(0, x, [0.0, 1.0])),
    );

    let mut body = Body::new(ids);
    prism(&mut body, &UNIT, 0.0, 1.0);
    prism(&mut body, &shifted(UNIT, 2.0), 0.0, 1.0);

    realize(&mut body);
    check(&body, SLAB, 2.0);
    assert_eq!(kept(&body, &kept_whole), 0);
}

#[test]
fn block_with_a_notch_by_sewing() {
    let mut body = Body::new(IdSource::new());
    let a = prism(
        &mut body,
        &[[0.0, 0.0], [3.0, 0.0], [3.0, 2.0], [0.0, 2.0]],
        0.0,
        2.0,
    );
    let b = prism(
        &mut body,
        &[[2.0, 1.0], [2.0, 3.0], [4.0, 3.0], [4.0, 1.0]],
        -1.0,
        4.0,
    );
    let far = [[[0., 0., 0.], [0., 2., 0.], [0., 2., 2.], [0., 0., 2.]]];
    let mut kept_whole = whole(&body, a, &far);
    kept_whole.extend(whole(
        &body,
        a,
        &[[[0., 0., 0.], [3., 0., 0.], [3., 0., 2.], [0., 0., 2.]]],
    ));

    for z in [0.0, 2.0] {
        split(&mut body, a, [3.0, 0.0, z], [3.0, 2.0, z], [3.0, 1.0, z]);
        split(&mut body, a, [0.0, 2.0, z], [3.0, 2.0, z], [2.0, 2.0, z]);
        cut(&mut body, a, &[[3.0, 1.0, z], [2.0, 1.0, z], [2.0, 2.0, z]]);
    }
    cut(&mut body, a, &[[3.0, 1.0, 0.0], [3.0, 1.0, 2.0]]);
    cut(&mut body, a, &[[2.0, 2.0, 0.0], [2.0, 2.0, 2.0]]);
    split(
        &mut body,
        b,
        [2.0, 1.0, -1.0],
        [2.0, 1.0, 3.0],
        [2.0, 1.0, 0.0],
    );
    split(
        &mut body,
        b,
        [2.0, 1.0, 0.0],
        [2.0, 1.0, 3.0],
        [2.0, 1.0, 2.0],
    );
    let wall = |x0: f64, y0: f64, x1: f64, y1: f64| {
        [[x0, y0, -1.], [x1, y1, -1.], [x1, y1, 3.], [x0, y0, 3.]]
    };
    let across = face_with(&body, b, &wall(2.0, 1.0, 2.0, 3.0));
    let along = face_with(&body, b, &wall(4.0, 1.0, 2.0, 1.0));
    let points = [[2., 1., 0.], [2., 2., 0.], [2., 2., 2.], [2., 1., 2.]];
    let across = chain(&mut body, across, &points, None);
    let points = [[2., 1., 0.], [3., 1., 0.], [3., 1., 2.], [2., 1., 2.]];
    let along = chain(&mut body, along, &points, None);

    let mut unwanted = faces_at(&body, a, [3.0, 2.0, 0.0]);
    for face in faces_at(&body, a, [3.0, 2.0, 2.0]) {
        if !unwanted.contains(&face) {
            unwanted.push(face);
        }
    }
    let mut rest = body.shells.get(b).unwrap().faces.clone();
    rest.retain(|&f| f != across && f != along);
    unwanted.extend(rest);
    body.remove_faces(&unwanted).unwrap();
    let (p, q) = ([2.0, 2.0, 0.0], [2.0, 1.0, 0.0]);
    let pair = (free(&body, p, q), free(&body, q, p));
    sew(&mut body, pair.0, pair.1);

    realize(&mut body);
    check(&body, NOTCH, 10.0);
    assert_eq!(kept(&body, &kept_whole), kept_whole.len());
}

#[test]
fn block_with_a_notch_by_counting() {
    let ids = IdSource::new();
    let mut operand = Body::new(ids.clone());
    let a = prism(
        &mut operand,
        &[[0.0, 0.0], [3.0, 0.0], [3.0, 2.0], [0.0, 2.0]],
        0.0,
        2.0,
    );
    let far = [[[0., 0., 0.], [0., 2., 0.], [0., 2., 2.], [0., 0., 2.]]];
    let kept_whole = whole(&operand, a, &far);

    let mut body = Body::new(ids);
    let l = [[0., 0.], [3., 0.], [3., 1.], [2., 1.], [2., 2.], [0., 2.]];
    prism(&mut body, &l, 0.0, 2.0);

    realize(&mut body);
    check(&body, NOTCH, 10.0);
    assert_eq!(kept(&body, &kept_whole), 0);
}

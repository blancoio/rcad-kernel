//! Free halfedges in records and in `validate_structure`, on records written
//! by hand. Every table below was worked out on paper, and every count in a
//! test is a number written down there, not one read back from the body.

use geometry::{Point2, Point3, Vector2, Vector3};
use numeric::Tolerance;
use records::{Curve2Record, CurveRecord, FrameRecord, RangeRecord, SurfaceRecord};
use topology::{
    Body, BodyRecord, BoundaryRecord, EdgeRecord, FaceRecord, HalfEdgeRecord, IdSource, LoadError,
    LoopRecord, ShellRecord, StableId, VertexRecord,
};

fn tolerance() -> Tolerance {
    Tolerance::default()
}

// IDs, by kind and index.
fn id(n: u64) -> StableId {
    StableId::new(n).unwrap()
}
fn v(i: usize) -> StableId {
    id(100 + i as u64)
}
fn h(i: usize) -> StableId {
    id(200 + i as u64)
}
fn e(i: usize) -> StableId {
    id(300 + i as u64)
}
fn l(i: usize) -> StableId {
    id(400 + i as u64)
}
fn f(i: usize) -> StableId {
    id(500 + i as u64)
}
fn s(i: usize) -> StableId {
    id(600 + i as u64)
}

/// A body written down halfedge by halfedge. Its geometry is the same
/// placeholder everywhere, because `validate_structure` does not look at it.
#[derive(Clone)]
struct Table {
    /// The vertex each halfedge starts at.
    origins: Vec<usize>,
    /// The other side of each halfedge's edge.
    twins: Vec<usize>,
    /// The outer loop of face `i`, as halfedges in `next` order.
    loops: Vec<Vec<usize>>,
    /// Cycles of free halfedges, in `next` order.
    free: Vec<Vec<usize>>,
    /// The faces of each shell.
    shells: Vec<Vec<usize>>,
    /// How many vertices there are.
    vertices: usize,
}

impl Table {
    fn new(
        vertices: usize,
        origins: &[usize],
        twins: &[usize],
        loops: &[&[usize]],
        free: &[&[usize]],
        shells: &[&[usize]],
    ) -> Self {
        let own = |lists: &[&[usize]]| lists.iter().map(|c| c.to_vec()).collect();
        Table {
            origins: origins.to_vec(),
            twins: twins.to_vec(),
            loops: own(loops),
            free: own(free),
            shells: own(shells),
            vertices,
        }
    }

    fn record(&self) -> BodyRecord {
        let count = self.origins.len();
        let (mut next, mut prev) = (vec![0; count], vec![0; count]);
        let mut loop_of = vec![None; count];
        for (i, cycle) in self.loops.iter().chain(&self.free).enumerate() {
            for (k, &he) in cycle.iter().enumerate() {
                next[he] = cycle[(k + 1) % cycle.len()];
                prev[he] = cycle[(k + cycle.len() - 1) % cycle.len()];
                loop_of[he] = (i < self.loops.len()).then_some(i);
            }
        }
        // The edge of a twin pair is numbered by its lower halfedge.
        let edge_of = |he: usize| he.min(self.twins[he]);
        let pcurve = Curve2Record::Line2 {
            origin: Point2::new(0.0, 0.0),
            velocity: Vector2::new(1.0, 0.0),
            domain: RangeRecord {
                start: 0.0,
                end: 1.0,
            },
        };
        let side = RangeRecord {
            start: -10.0,
            end: 10.0,
        };
        let mut record = BodyRecord {
            last_id: None,
            vertices: (0..self.vertices)
                .map(|i| VertexRecord {
                    id: v(i),
                    position: Point3::new(i as f64, 0.0, 0.0),
                    outgoing: self.origins.iter().position(|&o| o == i).map(h),
                })
                .collect(),
            halfedges: (0..count)
                .map(|i| HalfEdgeRecord {
                    id: h(i),
                    origin: v(self.origins[i]),
                    twin: h(self.twins[i]),
                    next: h(next[i]),
                    prev: h(prev[i]),
                    edge: e(edge_of(i)),
                    parent_loop: loop_of[i].map(l),
                    pcurve: loop_of[i].map(|_| pcurve.clone()),
                })
                .collect(),
            edges: (0..count)
                .filter(|&i| edge_of(i) == i)
                .map(|i| EdgeRecord {
                    id: e(i),
                    halfedge: h(i),
                    curve: CurveRecord::Line {
                        origin: Point3::new(0.0, 0.0, 0.0),
                        direction: Vector3::new(1.0, 0.0, 0.0),
                        domain: RangeRecord {
                            start: 0.0,
                            end: 1.0,
                        },
                    },
                })
                .collect(),
            loops: self
                .loops
                .iter()
                .enumerate()
                .map(|(i, cycle)| LoopRecord {
                    id: l(i),
                    face: f(i),
                    boundary: BoundaryRecord::HalfEdges(h(cycle[0])),
                })
                .collect(),
            faces: self
                .shells
                .iter()
                .enumerate()
                .flat_map(|(shell, faces)| faces.iter().map(move |&i| (shell, i)))
                .map(|(shell, i)| FaceRecord {
                    id: f(i),
                    shell: s(shell),
                    outer: l(i),
                    inner: Vec::new(),
                    surface: SurfaceRecord::Plane {
                        frame: FrameRecord {
                            origin: Point3::new(0.0, 0.0, 0.0),
                            z_axis: Vector3::new(0.0, 0.0, 1.0),
                            x_axis: Vector3::new(1.0, 0.0, 0.0),
                        },
                        u_domain: side,
                        v_domain: side,
                    },
                    same_sense: true,
                })
                .collect(),
            shells: self
                .shells
                .iter()
                .enumerate()
                .map(|(i, faces)| ShellRecord {
                    id: s(i),
                    faces: faces.iter().map(|&k| f(k)).collect(),
                })
                .collect(),
        };
        record.faces.sort_by_key(|face| face.id);
        // Shell IDs are the highest.
        record.last_id = Some(s(self.shells.len() - 1));
        record
    }
}

/// Four vertices, one face, four free halfedges: `B = 1`.
#[cfg(feature = "serde")]
fn square() -> Table {
    Table::new(
        4,
        &[0, 1, 2, 3, 1, 2, 3, 0],
        &[4, 5, 6, 7, 0, 1, 2, 3],
        &[&[0, 1, 2, 3]],
        &[&[4, 7, 6, 5]],
        &[&[0]],
    )
}

/// A box: bottom 0 to 3, top 4 to 7 above them; faces bottom, front, right,
/// back, left, and a top that is there or not.
fn cube(with_top: bool) -> Table {
    let origins = [
        0, 3, 2, 1, 0, 1, 5, 4, 1, 2, 6, 5, 2, 3, 7, 6, 3, 0, 4, 7, 4, 5, 6, 7,
    ];
    let twins = [
        16, 12, 8, 4, 3, 11, 20, 17, 2, 15, 21, 5, 1, 19, 22, 9, 0, 7, 23, 13, 6, 10, 14, 18,
    ];
    let sides: [&[usize]; 5] = [
        &[0, 1, 2, 3],
        &[4, 5, 6, 7],
        &[8, 9, 10, 11],
        &[12, 13, 14, 15],
        &[16, 17, 18, 19],
    ];
    let top: &[usize] = &[20, 21, 22, 23];
    if with_top {
        let mut loops = sides.to_vec();
        loops.push(top);
        Table::new(8, &origins, &twins, &loops, &[], &[&[0, 1, 2, 3, 4, 5]])
    } else {
        Table::new(8, &origins, &twins, &sides, &[top], &[&[0, 1, 2, 3, 4]])
    }
}

fn load(record: &BodyRecord) -> Result<Body, LoadError> {
    Body::from_record(record, IdSource::new(), tolerance())
}

/// The body, which must load.
fn body(table: &Table) -> Body {
    match load(&table.record()) {
        Ok(body) => body,
        Err(error) => panic!("expected a body, got {error}"),
    }
}

/// The counts that were written down, against the body's.
fn assert_counts(body: &Body, v: usize, e: usize, f: usize, l: usize, halfedges: usize) {
    assert_eq!(body.vertices().len(), v, "vertices");
    assert_eq!(body.edges().len(), e, "edges");
    assert_eq!(body.faces().len(), f, "faces");
    assert_eq!(body.loops().len(), l, "loops");
    assert_eq!(body.halfedges().len(), halfedges, "halfedges");
}

/// Which halfedges, by index, have no loop.
fn free_ones(body: &Body, count: usize) -> Vec<usize> {
    (0..count)
        .filter(|&i| {
            let handle = body.halfedges().handle(h(i)).unwrap();
            let halfedge = body.halfedges().get(handle).unwrap();
            // A halfedge has a loop exactly when it has a p-curve.
            assert_eq!(
                halfedge.parent_loop().is_none(),
                halfedge.pcurve().is_none()
            );
            halfedge.parent_loop().is_none()
        })
        .collect()
}

/// Everything a record says except the curves, which come back within a
/// tolerance and are not what these tests are about.
fn assert_same_links(a: &BodyRecord, b: &BodyRecord) {
    assert_eq!(a.vertices, b.vertices);
    assert_eq!(a.halfedges, b.halfedges);
    assert_eq!(a.loops, b.loops);
    assert_eq!(a.shells, b.shells);
    let edges = |r: &BodyRecord| -> Vec<_> { r.edges.iter().map(|e| (e.id, e.halfedge)).collect() };
    assert_eq!(edges(a), edges(b));
    let faces = |r: &BodyRecord| -> Vec<_> {
        r.faces
            .iter()
            .map(|f| (f.id, f.shell, f.outer, f.inner.clone(), f.same_sense))
            .collect()
    };
    assert_eq!(faces(a), faces(b));
}

// What a record may hold.

#[test]
fn a_record_with_a_loop_and_a_pcurve_everywhere_loads_and_saves_back() {
    let table = cube(true);
    let record = table.record();
    let body = body(&table);
    assert_same_links(&body.record().unwrap(), &record);
    assert_counts(&body, 8, 12, 6, 6, 24);
    assert!(free_ones(&body, 24).is_empty());
}

#[test]
fn a_loop_without_a_pcurve_is_refused() {
    for k in [0, 23] {
        let mut record = cube(true).record();
        record.halfedges[k].pcurve = None;
        assert_eq!(
            load(&record).err(),
            Some(LoadError::LoopWithoutPcurve(h(k)))
        );
    }
}

#[test]
fn a_pcurve_without_a_loop_is_refused() {
    for k in [0, 23] {
        let mut record = cube(true).record();
        record.halfedges[k].parent_loop = None;
        assert_eq!(
            load(&record).err(),
            Some(LoadError::PcurveWithoutLoop(h(k)))
        );
    }
}

#[test]
fn a_halfedge_side_is_checked_before_what_follows() {
    let ids = IdSource::new();
    let refuse = |record: &BodyRecord| Body::from_record(record, ids.clone(), tolerance()).err();

    // A loop that nothing has, and no p-curve: not `UnknownId`.
    let mut record = cube(true).record();
    record.halfedges[5].parent_loop = Some(id(9999));
    record.halfedges[5].pcurve = None;
    assert_eq!(refuse(&record), Some(LoadError::LoopWithoutPcurve(h(5))));

    // No loop, and a p-curve that `Line2::new` refuses: not `Geometry`.
    let mut record = cube(true).record();
    record.halfedges[5].parent_loop = None;
    record.halfedges[5].pcurve = Some(Curve2Record::Line2 {
        origin: Point2::new(0.0, 0.0),
        velocity: Vector2::new(0.0, 0.0),
        domain: RangeRecord {
            start: 0.0,
            end: 1.0,
        },
    });
    assert_eq!(refuse(&record), Some(LoadError::PcurveWithoutLoop(h(5))));

    // Two bad halfedges: the first in the record.
    let mut record = cube(true).record();
    record.halfedges[10].pcurve = None;
    record.halfedges[3].pcurve = None;
    assert_eq!(refuse(&record), Some(LoadError::LoopWithoutPcurve(h(3))));

    // And the source is as it was.
    assert_eq!(ids.last(), None);
}

#[cfg(feature = "serde")]
mod json {
    use super::*;
    use serde_json::Value;

    fn halfedge_keys(value: &Value, k: usize) -> Vec<String> {
        let object = value["halfedges"][k].as_object().unwrap();
        let mut keys: Vec<_> = object.keys().cloned().collect();
        keys.sort();
        keys
    }

    #[test]
    fn a_free_halfedge_has_no_loop_or_pcurve_in_json() {
        let record = square().record();
        let text = serde_json::to_string(&record).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        let mut bare = ["edge", "id", "next", "origin", "prev", "twin"].map(String::from);
        bare.sort();
        assert_eq!(halfedge_keys(&value, 4), bare);
        let mut full = bare.to_vec();
        full.extend(["parent_loop", "pcurve"].map(String::from));
        full.sort();
        assert_eq!(halfedge_keys(&value, 0), full);
        let back: BodyRecord = serde_json::from_str(&text).unwrap();
        assert_eq!(back, record);
    }

    #[test]
    fn half_a_side_in_json_is_refused_on_loading() {
        let text = serde_json::to_string(&square().record()).unwrap();
        let broken = |key: &str| -> BodyRecord {
            let mut value: Value = serde_json::from_str(&text).unwrap();
            value["halfedges"][0].as_object_mut().unwrap().remove(key);
            serde_json::from_value(value).unwrap()
        };
        assert_eq!(
            load(&broken("pcurve")).err(),
            Some(LoadError::LoopWithoutPcurve(h(0)))
        );
        assert_eq!(
            load(&broken("parent_loop")).err(),
            Some(LoadError::PcurveWithoutLoop(h(0)))
        );
    }
}

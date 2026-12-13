//! `BodyKind` at its boundaries in a record: an open solid loads, setting the
//! kind a body has changes nothing, and the edges of the JSON form. Written
//! before the code, through the public API only. The tables were worked out by
//! hand (docs/plan.md B4); every expected value is written down there, not
//! read back from the body.
//!
//! Mutations these tests must catch, and the test that catches each:
//! - kind not loaded: `an_open_solid_loads_and_a_sheet_keeps_its_kind`,
//!   `json_sheet_round_trips_and_sits_second`.
//! - kind not saved: the same two tests.
//! - kind always written: `json_a_solid_leaves_the_kind_out` (no "kind" key).
//! - the field required in JSON: `json_a_missing_kind_is_a_solid`.
//! - `is_solid` inverted: `json_a_solid_leaves_the_kind_out` and
//!   `json_sheet_round_trips_and_sits_second`.
//!
//! The `Table` helper is this file's own copy of the one in
//! `free_halfedges.rs`, with real geometry.

use geometry::{Point2, Point3, Vector2, Vector3};
use numeric::Tolerance;
use records::{Curve2Record, CurveRecord, FrameRecord, RangeRecord, SurfaceRecord};
use topology::{
    Body, BodyKind, BodyRecord, BoundaryRecord, EdgeRecord, FaceRecord, HalfEdgeRecord, IdSource,
    LoadError, LoopRecord, ShellRecord, StableId, VertexRecord,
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

/// A body written down halfedge by halfedge. Every edge is a unit step on the
/// plane `z = 0` between the positions of its two vertices, and every face is
/// that plane, so `validate()` can pass.
#[derive(Clone)]
struct Table {
    origins: Vec<usize>,
    twins: Vec<usize>,
    /// The outer loop of face `i`, as halfedges in `next` order.
    loops: Vec<Vec<usize>>,
    /// Cycles of free halfedges, in `next` order.
    free: Vec<Vec<usize>>,
    shells: Vec<Vec<usize>>,
    positions: Vec<Point3>,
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
            positions: (0..vertices)
                .map(|i| Point3::new(i as f64, 0.0, 0.0))
                .collect(),
        }
    }

    fn at(mut self, positions: &[(f64, f64)]) -> Self {
        assert_eq!(positions.len(), self.positions.len());
        self.positions = positions
            .iter()
            .map(|&(x, y)| Point3::new(x, y, 0.0))
            .collect();
        self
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
        // The edge of a twin pair is numbered by its lower halfedge, and runs
        // from that halfedge's origin to its twin's.
        let edge_of = |he: usize| he.min(self.twins[he]);
        let step = |he: usize| {
            let from = self.positions[self.origins[edge_of(he)]];
            let to = self.positions[self.origins[self.twins[edge_of(he)]]];
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            (from, dx, dy, (dx * dx + dy * dy).sqrt())
        };
        let pcurve = |he: usize| {
            let (from, dx, dy, length) = step(he);
            Curve2Record::Line2 {
                origin: Point2::new(from.x, from.y),
                velocity: Vector2::new(dx / length, dy / length),
                domain: RangeRecord {
                    start: 0.0,
                    end: length,
                },
            }
        };
        let side = RangeRecord {
            start: -10.0,
            end: 10.0,
        };
        let mut record = BodyRecord {
            last_id: None,
            kind: BodyKind::Solid,
            vertices: self
                .positions
                .iter()
                .enumerate()
                .map(|(i, &position)| VertexRecord {
                    id: v(i),
                    position,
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
                    pcurve: loop_of[i].map(|_| pcurve(i)),
                })
                .collect(),
            edges: (0..count)
                .filter(|&i| edge_of(i) == i)
                .map(|i| {
                    let (from, dx, dy, length) = step(i);
                    EdgeRecord {
                        id: e(i),
                        halfedge: h(i),
                        curve: CurveRecord::Line {
                            origin: from,
                            direction: Vector3::new(dx / length, dy / length, 0.0),
                            domain: RangeRecord {
                                start: 0.0,
                                end: length,
                            },
                        },
                    }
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
        record.last_id = Some(s(self.shells.len() - 1));
        record
    }
}

/// The unit square, anticlockwise from (0, 0): one face of sense true and a
/// free cycle `4 7 6 5` on edges 0 to 3. 4-4+1+1-0-2 = 0.
fn open_square() -> Table {
    Table::new(
        4,
        &[0, 1, 2, 3, 1, 2, 3, 0],
        &[4, 5, 6, 7, 0, 1, 2, 3],
        &[&[0, 1, 2, 3]],
        &[&[4, 7, 6, 5]],
        &[&[0]],
    )
    .at(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
}

/// The same square with the free cycle as the outer loop of a second face.
/// Face 1 is walked clockwise seen from +z, so its sense is false. 4-4+2+0-0-2 = 0.
fn closed_square() -> Table {
    Table::new(
        4,
        &[0, 1, 2, 3, 1, 2, 3, 0],
        &[4, 5, 6, 7, 0, 1, 2, 3],
        &[&[0, 1, 2, 3], &[4, 7, 6, 5]],
        &[],
        &[&[0, 1]],
    )
    .at(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
}

fn closed_square_record() -> BodyRecord {
    let mut record = closed_square().record();
    record.faces[1].same_sense = false;
    record
}

fn load(record: &BodyRecord) -> Result<Body, LoadError> {
    Body::from_record(record, IdSource::new(), tolerance())
}

fn body(record: &BodyRecord) -> Body {
    match load(record) {
        Ok(body) => body,
        Err(error) => panic!("expected a body, got {error}"),
    }
}

fn of_kind(mut record: BodyRecord, kind: BodyKind) -> Body {
    record.kind = kind;
    let body = body(&record);
    assert_eq!(body.kind(), kind);
    body
}

#[test]
fn setting_the_current_kind_changes_nothing() {
    for kind in [BodyKind::Solid, BodyKind::Sheet] {
        let mut body = of_kind(open_square().record(), kind);
        let before = body.record().unwrap();
        body.set_kind(kind);
        assert_eq!(body.kind(), kind);
        assert_eq!(body.record().unwrap(), before);
    }
}

// ---------------------------------------------- loading and the kind

// Loading does not check the kind against the free halfedges: an open solid
// loads. A sheet's kind is loaded, and saved again.
#[test]
fn an_open_solid_loads_and_a_sheet_keeps_its_kind() {
    let record = open_square().record();
    assert_eq!(record.kind, BodyKind::Solid);
    let solid = body(&record);
    assert_eq!(solid.kind(), BodyKind::Solid);
    assert_eq!(solid.record().unwrap().kind, BodyKind::Solid);

    let sheet = of_kind(record, BodyKind::Sheet);
    assert_eq!(sheet.record().unwrap().kind, BodyKind::Sheet);
    let again = body(&sheet.record().unwrap());
    assert_eq!(again.kind(), BodyKind::Sheet);
    assert_eq!(again.validate(tolerance()), Ok(()));
}

// ---------------------------------------------------------------- JSON

#[cfg(feature = "serde")]
mod json {
    use super::*;

    fn text(kind: BodyKind) -> String {
        let mut record = closed_square_record();
        record.kind = kind;
        serde_json::to_string(&record).unwrap()
    }

    /// `text` with `"kind":<value>` added after the last field, `shells`.
    fn after_shells(solid_text: &str, value: &str) -> String {
        assert!(!has_kind_key(solid_text));
        let body = solid_text.strip_suffix('}').unwrap();
        format!("{body},\"kind\":{value}}}")
    }

    fn loaded(text: &str) -> Result<BodyRecord, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Whether the record's own object has a `kind` key. Curves, p-curves and
    /// surfaces carry a `"kind"` tag of their own, so the text is not searched.
    fn has_kind_key(text: &str) -> bool {
        let value: serde_json::Value = serde_json::from_str(text).unwrap();
        value.as_object().unwrap().contains_key("kind")
    }

    // The key is absent for a solid, so the key absent is a solid, and a solid
    // is never written with it.
    #[test]
    fn json_a_missing_kind_is_a_solid() {
        let solid = text(BodyKind::Solid);
        assert!(!has_kind_key(&solid));
        let record = loaded(&solid).unwrap();
        assert_eq!(record.kind, BodyKind::Solid);
        assert_eq!(record, closed_square_record());
    }

    #[test]
    fn json_a_solid_leaves_the_kind_out() {
        let explicit = loaded(&after_shells(&text(BodyKind::Solid), "\"Solid\"")).unwrap();
        assert_eq!(explicit.kind, BodyKind::Solid);
        // Not re-emitted, and the text is the one without the key.
        assert_eq!(
            serde_json::to_string(&explicit).unwrap(),
            text(BodyKind::Solid)
        );
        // A sheet is written, so a solid is the one left out.
        assert!(text(BodyKind::Sheet).contains("\"kind\":\"Sheet\""));
    }

    // "Sheet" loads, is written back, and sits second: after last_id and
    // before vertices. Order in the text does not matter on the way in.
    #[test]
    fn json_sheet_round_trips_and_sits_second() {
        let sheet = text(BodyKind::Sheet);
        let (last, kind, vertices) = (
            sheet.find("\"last_id\"").unwrap(),
            sheet.find("\"kind\"").unwrap(),
            sheet.find("\"vertices\"").unwrap(),
        );
        assert!(last < kind && kind < vertices);
        assert!(sheet.contains("\"kind\":\"Sheet\",\"vertices\""));
        let record = loaded(&sheet).unwrap();
        assert_eq!(record.kind, BodyKind::Sheet);
        assert_eq!(serde_json::to_string(&record).unwrap(), sheet);
        assert_eq!(body(&record).kind(), BodyKind::Sheet);

        // The key after `shells` instead of after `last_id` loads the same.
        let late = loaded(&after_shells(&text(BodyKind::Solid), "\"Sheet\"")).unwrap();
        assert_eq!(late, record);
    }

    // Anything but the two spellings is a serde error, not a panic.
    #[test]
    fn json_any_other_kind_is_an_error() {
        let solid = text(BodyKind::Solid);
        for bad in [
            "\"sheet\"",
            "\"SHEET\"",
            "\"Wire\"",
            "\"\"",
            "null",
            "0",
            "true",
            "{}",
        ] {
            assert!(loaded(&after_shells(&solid, bad)).is_err(), "{bad}");
        }
    }

    // A repeated key: serde's derived struct reader refuses a field it has
    // already read, whatever the two values are. The error names the field.
    #[test]
    fn json_a_repeated_kind_is_an_error() {
        let sheet = text(BodyKind::Sheet);
        for value in ["\"Sheet\"", "\"Solid\""] {
            let twice = format!("{},\"kind\":{value}}}", sheet.strip_suffix('}').unwrap());
            let error = loaded(&twice).unwrap_err();
            assert!(
                error.to_string().contains("duplicate field `kind`"),
                "{error}"
            );
        }
    }
}

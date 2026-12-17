//! Builds the body: the importer's plain data becomes a [`BodyRecord`], which
//! [`Body::from_record`] links up and checks.
//!
//! This is the only module of the importer that looks at records, of
//! geometry or of topology. When the records move to their own crate (task
//! 23a), only this module and `shapes.rs` change.

use super::IdOrigin;
use super::gaps::Measured;
use super::model::{Boundary, EdgeCurve, Model, Tag};
use super::pcurves::{Curve, Derived, Pcurve, edge_keyword, surface_keyword};
use crate::ImportError;
use crate::shapes::{CurveShape, SurfaceShape};
use geometry::Winding;
use numeric::Tolerance;
use records::{
    Curve2Record, CurveRecord, FrameRecord, KnotVectorRecord, RangeRecord, RecordError,
    SurfaceRecord,
};
use std::collections::{HashMap, HashSet};
use topology::{
    Body, BodyKind, BodyRecord, BoundaryRecord, EdgeRecord, Entity, FaceRecord, HalfEdgeRecord,
    IdSource, LoadError, LoopRecord, ShellRecord, StableId, ValidationError, VertexRecord,
};

/// The import error for a record that its constructor refused, at `instance`
/// of `keyword`. Only analytic shapes are imported so far, so a spline's error
/// cannot happen yet.
fn refused(error: RecordError, keyword: String, instance: u32) -> ImportError {
    match error {
        RecordError::Geometry(error) => ImportError::Geometry {
            keyword,
            instance,
            error,
        },
        other => ImportError::Malformed {
            keyword,
            instance,
            detail: other.to_string(),
        },
    }
}

fn range((start, end): (f64, f64)) -> RangeRecord {
    RangeRecord { start, end }
}

fn frame(p: &crate::shapes::Placement) -> FrameRecord {
    FrameRecord {
        origin: p.origin,
        z_axis: p.axis,
        x_axis: p.ref_direction,
    }
}

/// Every tag of the model, in the order IDs are given out: vertices,
/// halfedges, edges, loops, faces, shells.
fn tags(model: &Model) -> Vec<&Tag> {
    model
        .vertices
        .iter()
        .map(|e| &e.tag)
        .chain(model.halfedges.iter().map(|e| &e.tag))
        .chain(model.edges.iter().map(|e| &e.tag))
        .chain(model.loops.iter().map(|e| &e.tag))
        .chain(model.faces.iter().map(|e| &e.tag))
        .chain(model.shells.iter().map(|e| &e.tag))
        .collect()
}

/// The IDs of the model's entities.
struct Ids {
    /// One for each of [`tags`], in its order.
    file: Vec<StableId>,
    /// One for each free halfedge, above every other.
    free: Vec<StableId>,
    origin: IdOrigin,
}

/// The IDs in the names, if every entity of the file has one, no two are the
/// same, `ids` has given out none of them, and there is room above the
/// highest for the free halfedges, which have no entity and so no name: they
/// get the numbers just above it, in order. Otherwise fresh IDs from `ids`,
/// the free halfedges last.
fn stable_ids(model: &Model, ids: &IdSource) -> Result<Ids, ImportError> {
    let named: Option<Vec<StableId>> = tags(model)
        .iter()
        .map(|t| t.name.and_then(StableId::new))
        .collect();
    if let Some(file) = named {
        let unique = file.iter().collect::<HashSet<_>>().len() == file.len();
        let unused = match (ids.last(), file.iter().min()) {
            (Some(last), Some(&lowest)) => lowest > last,
            _ => true,
        };
        let free = file.iter().max().and_then(|highest| {
            (1..=model.free.len() as u64)
                .map(|k| highest.get().checked_add(k).and_then(StableId::new))
                .collect::<Option<Vec<_>>>()
        });
        if let (true, true, Some(free)) = (unique, unused, free) {
            return Ok(Ids {
                file,
                free,
                origin: IdOrigin::Restored,
            });
        }
    }
    let file = tags(model)
        .iter()
        .map(|_| ids.next_id())
        .collect::<Result<_, _>>()?;
    let free = model
        .free
        .iter()
        .map(|_| ids.next_id())
        .collect::<Result<_, _>>()?;
    Ok(Ids {
        file,
        free,
        origin: IdOrigin::Fresh,
    })
}

fn curve2(pcurve: &Pcurve, domain: (f64, f64)) -> Curve2Record {
    match *pcurve {
        Pcurve::Spline(ref spline) => Curve2Record::NurbsCurve2 {
            knots: KnotVectorRecord::from(spline.knots()),
            control_points: spline.control_points().to_vec(),
            weights: spline.weights().to_vec(),
        },
        Pcurve::Line { origin, velocity } => Curve2Record::Line2 {
            origin,
            velocity,
            domain: range(domain),
        },
        Pcurve::Circle {
            centre,
            start,
            anticlockwise,
        } => Curve2Record::Circle2 {
            centre,
            start,
            winding: if anticlockwise {
                Winding::CounterClockwise
            } else {
                Winding::Clockwise
            },
            domain: range(domain),
        },
    }
}

pub(crate) fn assemble(
    model: &Model,
    derived: &Derived,
    measured: &Measured,
    tolerance: Tolerance,
    ids: IdSource,
) -> Result<(Body, IdOrigin), ImportError> {
    let Ids {
        file: all,
        free: free_ids,
        origin,
    } = stable_ids(model, &ids)?;
    let mut by_id: HashMap<StableId, &Tag> = HashMap::new();
    for (&id, tag) in all.iter().zip(tags(model)) {
        by_id.insert(id, tag);
    }
    // A free halfedge is named by its edge.
    for (&id, free) in free_ids.iter().zip(&model.free) {
        by_id.insert(id, &model.edges[free.edge].tag);
    }
    let (v, rest) = all.split_at(model.vertices.len());
    let (h, rest) = rest.split_at(model.halfedges.len());
    let (e, rest) = rest.split_at(model.edges.len());
    let (l, rest) = rest.split_at(model.loops.len());
    let (f, s) = rest.split_at(model.faces.len());
    if s.is_empty() {
        return Err(ImportError::NoBody);
    }
    // Every halfedge, the file's and then the free ones, by index.
    let h: Vec<StableId> = h.iter().chain(&free_ids).copied().collect();

    let mut outgoing = vec![None; model.vertices.len()];
    for (i, halfedge) in model.halfedges.iter().enumerate() {
        outgoing[halfedge.origin].get_or_insert(h[i]);
    }

    // Each shape is built here first, so that one its constructor refuses
    // is reported at its own instance.
    let mut edges = Vec::new();
    for (i, edge) in model.edges.iter().enumerate() {
        let domain = range(derived.edge_domains[i]);
        let curve = match (&edge.curve, &derived.curves[i]) {
            (EdgeCurve::Analytic(CurveShape::Line { origin, direction }), _) => CurveRecord::Line {
                origin: *origin,
                direction: *direction,
                domain,
            },
            (EdgeCurve::Analytic(CurveShape::Circle { placement, radius }), _) => {
                CurveRecord::Circle {
                    frame: frame(placement),
                    radius: *radius,
                    domain,
                }
            }
            (EdgeCurve::Spline(_), Curve::Spline(spline)) => CurveRecord::NurbsCurve {
                knots: KnotVectorRecord::from(spline.knots()),
                control_points: spline.control_points().to_vec(),
                weights: spline.weights().to_vec(),
            },
            (EdgeCurve::Spline(spline), _) => {
                return Err(ImportError::Unsupported {
                    keyword: spline.keyword.clone(),
                    instance: spline.instance,
                });
            }
        };
        curve
            .build(tolerance)
            .map_err(|error| refused(error, edge_keyword(&edge.curve), edge.curve_instance))?;
        edges.push(EdgeRecord {
            id: e[i],
            halfedge: h[edge.along],
            curve,
            tolerance: measured.edges[i],
        });
    }
    let mut halfedges = Vec::new();
    for (i, halfedge) in model.halfedges.iter().enumerate() {
        let pcurve = curve2(&derived.pcurves[i], derived.edge_domains[halfedge.edge]);
        pcurve
            .build(tolerance)
            .map_err(|error| refused(error, halfedge.tag.keyword.clone(), halfedge.tag.instance))?;
        halfedges.push(HalfEdgeRecord {
            id: h[i],
            origin: v[halfedge.origin],
            twin: h[halfedge.twin],
            next: h[halfedge.next],
            prev: h[halfedge.prev],
            edge: e[halfedge.edge],
            parent_loop: Some(l[halfedge.parent_loop]),
            pcurve: Some(pcurve),
        });
    }
    for (j, free) in model.free.iter().enumerate() {
        halfedges.push(HalfEdgeRecord {
            id: free_ids[j],
            origin: v[free.origin],
            twin: h[free.twin],
            next: h[free.next],
            prev: h[free.prev],
            edge: e[free.edge],
            parent_loop: None,
            pcurve: None,
        });
    }
    let mut faces = Vec::new();
    for (i, face) in model.faces.iter().enumerate() {
        let (u, w) = derived.surface_domains[i];
        let surface = match &face.surface {
            SurfaceShape::Plane(placement) => SurfaceRecord::Plane {
                frame: frame(placement),
                u_domain: range(u),
                v_domain: range(w),
            },
            SurfaceShape::Cylinder { placement, radius } => SurfaceRecord::Cylinder {
                frame: frame(placement),
                radius: *radius,
                u_domain: range(u),
                v_domain: range(w),
            },
        };
        surface.build(tolerance).map_err(|error| {
            refused(
                error,
                surface_keyword(&face.surface).to_string(),
                face.surface_instance,
            )
        })?;
        let (outer, inner) = face
            .loops
            .split_first()
            .ok_or_else(|| ImportError::Malformed {
                keyword: face.tag.keyword.clone(),
                instance: face.tag.instance,
                detail: "has no bound".to_string(),
            })?;
        faces.push(FaceRecord {
            id: f[i],
            shell: s[face.shell],
            outer: l[*outer],
            inner: inner.iter().map(|&x| l[x]).collect(),
            surface,
            same_sense: face.same_sense,
        });
    }

    let record = BodyRecord {
        last_id: all.iter().chain(&free_ids).max().copied(),
        kind: if model.sheet {
            BodyKind::Sheet
        } else {
            BodyKind::Solid
        },
        vertices: model
            .vertices
            .iter()
            .enumerate()
            .map(|(i, vertex)| VertexRecord {
                id: v[i],
                position: vertex.position,
                outgoing: outgoing[i],
                tolerance: measured.vertices[i],
            })
            .collect(),
        halfedges,
        edges,
        loops: model
            .loops
            .iter()
            .enumerate()
            .map(|(i, bound)| LoopRecord {
                id: l[i],
                face: f[bound.face],
                boundary: match &bound.boundary {
                    Boundary::Vertex(vertex) => BoundaryRecord::Vertex(v[*vertex]),
                    // A loop always has a first halfedge; see `model`.
                    Boundary::HalfEdges(cycle) => {
                        BoundaryRecord::HalfEdges(h[cycle.first().copied().unwrap_or(0)])
                    }
                },
            })
            .collect(),
        faces,
        shells: s
            .iter()
            .enumerate()
            .map(|(k, &id)| ShellRecord {
                id,
                faces: model
                    .faces
                    .iter()
                    .zip(f)
                    .filter(|(face, _)| face.shell == k)
                    .map(|(_, &face)| face)
                    .collect(),
            })
            .collect(),
        parents: Vec::new(),
    };

    let invalid = |body: Option<&Body>, error: ValidationError| {
        let id = body.and_then(|body| entity_id(body, error.entity));
        let tag = id
            .and_then(|id| by_id.get(&id))
            .copied()
            .unwrap_or(&model.shells[0].tag);
        ImportError::Invalid {
            fault: error.fault,
            keyword: tag.keyword.clone(),
            instance: tag.instance,
        }
    };
    let body = match Body::from_record(&record, ids, tolerance) {
        Ok(body) => body,
        Err(LoadError::Invalid(error)) => {
            // The body is gone, so the entity cannot be traced to an ID;
            // name the shell. `validate` below names the entity itself for
            // every fault a well-linked model can have.
            return Err(invalid(None, error));
        }
        Err(LoadError::Topology(error)) => return Err(ImportError::Topology(error)),
        Err(other) => {
            return Err(ImportError::Malformed {
                keyword: model.shells[0].tag.keyword.clone(),
                instance: model.shells[0].tag.instance,
                detail: other.to_string(),
            });
        }
    };
    body.validate(tolerance)
        .map_err(|error| invalid(Some(&body), error))?;
    Ok((body, origin))
}

/// The stable ID of the entity a fault was found at.
fn entity_id(body: &Body, entity: Entity) -> Option<StableId> {
    match entity {
        Entity::Vertex(x) => body.vertices().id(x),
        Entity::HalfEdge(x) => body.halfedges().id(x),
        Entity::Edge(x) => body.edges().id(x),
        Entity::Loop(x) => body.loops().id(x),
        Entity::Face(x) => body.faces().id(x),
        Entity::Shell(x) => body.shells().id(x),
    }
    .ok()
}

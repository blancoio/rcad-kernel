//! Reads a body's entities out of a file into plain data: which vertices,
//! edges, halfedges, loops and faces there are, how they link, and the shapes
//! they lie on. Nothing is built yet, and no record is touched.

use super::file::{self, Inst, instance, simple, stable_number};
use crate::shapes::{CurveShape, Placement, SurfaceShape};
use crate::{ImportError, InstanceId, Part21File, Value};
use geometry::{Point3, Vector3};
use numeric::Tolerance;
use std::collections::HashMap;

/// The keywords of a body the importer reads.
const BODIES: [&str; 2] = ["MANIFOLD_SOLID_BREP", "SHELL_BASED_SURFACE_MODEL"];

/// The keywords of other kinds of body. One of these in a file is refused by
/// name, rather than reported as a file with no body.
const OTHER_BODIES: [&str; 6] = [
    "BREP_WITH_VOIDS",
    "FACETED_BREP",
    "FACE_BASED_SURFACE_MODEL",
    "GEOMETRIC_CURVE_SET",
    "GEOMETRIC_SET",
    "BREP_2D",
];

/// Where an entity came from: its instance, its keyword, and the stable ID in
/// its name, if it has one.
#[derive(Debug, Clone)]
pub(crate) struct Tag {
    pub keyword: String,
    pub instance: u32,
    pub name: Option<u64>,
}

impl Tag {
    fn of(inst: &Inst<'_>) -> Result<Self, ImportError> {
        Ok(Self {
            keyword: inst.keyword.to_string(),
            instance: inst.id,
            name: stable_number(inst.string(0)?),
        })
    }
}

pub(crate) struct Vertex {
    pub tag: Tag,
    pub position: Point3,
}

pub(crate) struct Edge {
    pub tag: Tag,
    /// The `LINE` or `CIRCLE`.
    pub curve_instance: u32,
    pub curve: CurveShape,
    /// The vertices where the curve's parameter starts and ends. They are the
    /// same vertex for a closed edge.
    pub curve_start: usize,
    pub curve_end: usize,
    /// The halfedge that runs the way the curve does.
    pub along: usize,
}

pub(crate) struct HalfEdge {
    pub tag: Tag,
    pub edge: usize,
    pub origin: usize,
    pub twin: usize,
    pub next: usize,
    pub prev: usize,
    pub parent_loop: usize,
    /// Whether it runs the way its edge's curve does.
    pub forwards: bool,
}

pub(crate) enum Boundary {
    Vertex(usize),
    /// The halfedges in order.
    HalfEdges(Vec<usize>),
}

pub(crate) struct Loop {
    pub tag: Tag,
    pub face: usize,
    pub boundary: Boundary,
}

pub(crate) struct Face {
    pub tag: Tag,
    /// The `PLANE` or `CYLINDRICAL_SURFACE`.
    pub surface_instance: u32,
    pub surface: SurfaceShape,
    pub same_sense: bool,
    /// The outer loop first, then the holes.
    pub loops: Vec<usize>,
}

/// A body's entities, read from a file. Links are indices into these lists.
pub(crate) struct Model {
    pub shell: Tag,
    pub vertices: Vec<Vertex>,
    pub edges: Vec<Edge>,
    pub halfedges: Vec<HalfEdge>,
    pub loops: Vec<Loop>,
    pub faces: Vec<Face>,
    /// The instance of the representation context, and of its length unit.
    pub context: Context,
}

/// Where the units and the uncertainty of a file are given.
#[derive(Clone, Copy)]
pub(crate) struct Context {
    pub instance: u32,
    pub length_unit: u32,
}

/// One use of an edge, as read from an `ORIENTED_EDGE`.
struct Use {
    tag: Tag,
    edge: usize,
    /// Whether it runs from the `EDGE_CURVE`'s first vertex to its second.
    orientation: bool,
}

struct Reader<'a> {
    file: &'a Part21File,
    vertices: Vec<Vertex>,
    vertex_index: HashMap<u32, usize>,
    edges: Vec<Edge>,
    edge_index: HashMap<u32, usize>,
    /// For each edge: its first and second vertex, and its `same_sense`.
    edge_ends: Vec<(usize, usize, bool)>,
    halfedges: Vec<HalfEdge>,
    loops: Vec<Loop>,
    faces: Vec<Face>,
}

/// Finds the one body in `file` and reads it.
pub(crate) fn read_model(file: &Part21File) -> Result<Model, ImportError> {
    let mut bodies = Vec::new();
    for raw in &file.instances {
        for part in &raw.parts {
            if OTHER_BODIES.contains(&part.keyword.as_str()) {
                // A complex instance is named by all its parts.
                simple(raw)?;
                return Err(ImportError::Unsupported {
                    keyword: part.keyword.clone(),
                    instance: raw.id.get(),
                });
            }
        }
        if let [only] = raw.parts.as_slice()
            && BODIES.contains(&only.keyword.as_str())
        {
            bodies.push(raw);
        }
    }
    let root = match bodies.as_slice() {
        [] => return Err(ImportError::NoBody),
        [only] => simple(only)?,
        _ => {
            return Err(ImportError::MultipleBodies {
                instances: bodies.iter().map(|b| b.id.get()).collect(),
            });
        }
    };
    let context = check_length_unit(file, &root)?;
    let shell = shell_of(file, root)?;

    let mut reader = Reader {
        file,
        vertices: Vec::new(),
        vertex_index: HashMap::new(),
        edges: Vec::new(),
        edge_index: HashMap::new(),
        edge_ends: Vec::new(),
        halfedges: Vec::new(),
        loops: Vec::new(),
        faces: Vec::new(),
    };
    for face in shell.references(1)? {
        reader.face(face)?;
    }
    if reader.faces.is_empty() {
        return Err(shell.malformed("has no faces"));
    }
    reader.pair_twins()?;
    Ok(Model {
        shell: Tag::of(&shell)?,
        vertices: reader.vertices,
        edges: reader.edges,
        halfedges: reader.halfedges,
        loops: reader.loops,
        faces: reader.faces,
        context,
    })
}

/// The tolerance the file's length uncertainty asks for, if it states one:
/// the next `f64` above the largest of the `UNCERTAINTY_MEASURE_WITH_UNIT`
/// instances that the context's `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT` lists
/// and that are in its length unit, with `angular` as its angular value, so
/// that a gap of exactly that length is under it. Others are in some other
/// unit and are left alone.
///
/// A value that is not a positive, finite length, or whose next `f64` up is
/// not finite, is an error naming its instance: the first in the list, in
/// the order the list gives them. It is not skipped.
pub(crate) fn file_uncertainty(
    file: &Part21File,
    model: &Model,
    angular: f64,
) -> Result<Option<Tolerance>, ImportError> {
    let Some(context) = file.instance(model.context.instance) else {
        return Ok(None);
    };
    let listed = context
        .parts
        .iter()
        .find(|p| p.keyword == "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT")
        .and_then(|p| match p.params.as_slice() {
            [Value::List(items)] => Some(items),
            _ => None,
        });
    let mut largest: Option<Tolerance> = None;
    for item in listed.into_iter().flatten() {
        let Value::Reference(id) = item else {
            continue;
        };
        let uncertainty = instance(file, *id)?
            .one_of(&["UNCERTAINTY_MEASURE_WITH_UNIT"])?
            .arity(4)?;
        if uncertainty.reference(1)?.get() != model.context.length_unit {
            continue;
        }
        let value = uncertainty.measure(0)?;
        // The next `f64` above a positive value is a valid tolerance unless
        // it is infinite, which it is above the largest `f64`: that value is
        // refused with the others.
        let tolerance = (value.is_finite() && value > 0.0)
            .then(|| Tolerance::new(value.next_up(), angular).ok())
            .flatten()
            .ok_or_else(|| uncertainty.malformed("is not a positive, finite length"))?;
        if largest.is_none_or(|l| tolerance.linear() > l.linear()) {
            largest = Some(tolerance);
        }
    }
    Ok(largest)
}

/// Fails unless the representation holding `root` gives lengths in
/// millimetres, the kernel's unit, and says where that context is. Angles are
/// not checked: no entity the importer reads holds one.
fn check_length_unit(file: &Part21File, root: &Inst<'_>) -> Result<Context, ImportError> {
    let holds_root = |params: &[Value]| match params {
        [_, Value::List(items), Value::Reference(_)] => items
            .iter()
            .any(|v| matches!(v, Value::Reference(id) if id.get() == root.id)),
        _ => false,
    };
    let representation = file
        .instances
        .iter()
        .find_map(|raw| match raw.parts.as_slice() {
            [only] if !raw.complex && holds_root(&only.params) => Some(simple(raw)),
            _ => None,
        })
        .ok_or_else(|| {
            root.malformed("is in no representation, so its length unit is unknown")
        })??;
    let context_id = representation.reference(2)?;
    let context = file
        .instance(context_id.get())
        .ok_or_else(|| representation.malformed("its context is not in the file"))?;
    let units = context
        .parts
        .iter()
        .find(|p| p.keyword == "GLOBAL_UNIT_ASSIGNED_CONTEXT")
        .and_then(|p| match p.params.as_slice() {
            [Value::List(units)] => Some(units),
            _ => None,
        });
    let no_unit = || ImportError::Malformed {
        keyword: "GLOBAL_UNIT_ASSIGNED_CONTEXT".to_string(),
        instance: context_id.get(),
        detail: "gives no length unit".to_string(),
    };
    for unit in units.ok_or_else(no_unit)? {
        let Value::Reference(id) = unit else {
            continue;
        };
        let Some(raw) = file.instance(id.get()) else {
            continue;
        };
        if !raw.parts.iter().any(|p| p.keyword == "LENGTH_UNIT") {
            continue;
        }
        let millimetre = raw.parts.iter().any(|p| {
            p.keyword == "SI_UNIT"
                && matches!(p.params.as_slice(),
                    [Value::Enumeration(prefix), Value::Enumeration(name)]
                        if prefix == "MILLI" && name == "METRE")
        });
        return if millimetre {
            Ok(Context {
                instance: context_id.get(),
                length_unit: id.get(),
            })
        } else {
            Err(ImportError::Unsupported {
                keyword: raw
                    .parts
                    .iter()
                    .map(|p| p.keyword.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
                instance: id.get(),
            })
        };
    }
    Err(no_unit())
}

/// The shell of a body: a solid's must be closed, and a surface model must
/// have exactly one, open or closed.
fn shell_of<'a>(file: &'a Part21File, root: Inst<'a>) -> Result<Inst<'a>, ImportError> {
    let root = root.arity(2)?;
    let shell = if root.keyword == "MANIFOLD_SOLID_BREP" {
        let shell = instance(file, root.reference(1)?)?;
        if shell.keyword == "OPEN_SHELL" {
            return Err(root.malformed("a solid's shell must be closed"));
        }
        shell.one_of(&["CLOSED_SHELL"])?
    } else {
        match root.references(1)?.as_slice() {
            [] => return Err(root.malformed("has no shell")),
            [only] => instance(file, *only)?.one_of(&["OPEN_SHELL", "CLOSED_SHELL"])?,
            _ => return Err(ImportError::MultipleShells { instance: root.id }),
        }
    };
    shell.arity(2)
}

/// A placement's origin and axes, as the file gives them. An axis left out
/// (`$`) is +z, and a reference direction left out is
/// [`default_ref_direction`]'s. One the file gives is used as it is.
pub(crate) fn placement(file: &Part21File, id: InstanceId) -> Result<Placement, ImportError> {
    let p = instance(file, id)?
        .one_of(&["AXIS2_PLACEMENT_3D"])?
        .arity(4)?;
    let origin = file::point(file, p.reference(1)?)?;
    let axis = match p.optional_reference(2)? {
        Some(axis) => file::direction(file, axis)?,
        None => Vector3::new(0.0, 0.0, 1.0),
    };
    let ref_direction = match p.optional_reference(3)? {
        Some(r) => file::direction(file, r)?,
        None => default_ref_direction(axis).map_err(|error| ImportError::Geometry {
            keyword: p.keyword.to_string(),
            instance: p.id,
            error,
        })?,
    };
    Ok(Placement {
        origin,
        axis,
        ref_direction,
    })
}

/// A direction square to `axis`, for a placement that gives none: the cross
/// product of the coordinate axis least aligned with `axis`, the last of
/// equals, and `axis`. The two are at least 54 degrees apart, so the product
/// never loses its digits. Fails if the axis has no direction.
///
/// This is the kernel's own choice. On a plane, cylinder or circle any
/// direction square to the axis gives the same shape, and only moves where
/// its parameters start. A shape that is not round about its axis, such as an
/// ellipse, must not use it.
fn default_ref_direction(axis: Vector3) -> Result<Vector3, geometry::GeometryError> {
    let (x, y, z) = (axis.x.abs(), axis.y.abs(), axis.z.abs());
    let least = if z <= x && z <= y {
        Vector3::new(0.0, 0.0, 1.0)
    } else if y <= x {
        Vector3::new(0.0, 1.0, 0.0)
    } else {
        Vector3::new(1.0, 0.0, 0.0)
    };
    least.cross(axis).normalized()
}

impl Reader<'_> {
    fn face(&mut self, id: InstanceId) -> Result<(), ImportError> {
        let face = instance(self.file, id)?
            .one_of(&["ADVANCED_FACE"])?
            .arity(4)?;
        let surface_inst =
            instance(self.file, face.reference(2)?)?.one_of(&["PLANE", "CYLINDRICAL_SURFACE"])?;
        let surface = match surface_inst.keyword {
            "PLANE" => {
                SurfaceShape::Plane(placement(self.file, surface_inst.arity(2)?.reference(1)?)?)
            }
            _ => {
                let s = surface_inst.arity(3)?;
                SurfaceShape::Cylinder {
                    placement: placement(self.file, s.reference(1)?)?,
                    radius: s.real(2)?,
                }
            }
        };

        // The outer bound first. A face with a single bound may give it as a
        // plain FACE_BOUND.
        let mut outer = Vec::new();
        let mut holes = Vec::new();
        for bound in face.references(1)? {
            let bound = instance(self.file, bound)?
                .one_of(&["FACE_OUTER_BOUND", "FACE_BOUND"])?
                .arity(3)?;
            if bound.keyword == "FACE_OUTER_BOUND" {
                outer.push(bound);
            } else {
                holes.push(bound);
            }
        }
        let bounds = match (outer.as_slice(), holes.len()) {
            ([one], _) => [*one].into_iter().chain(holes).collect::<Vec<_>>(),
            ([], 1) => holes,
            ([], 0) => return Err(face.malformed("has no bound")),
            ([], _) => return Err(face.malformed("has several bounds and none is outer")),
            _ => return Err(face.malformed("has several outer bounds")),
        };

        let index = self.faces.len();
        let mut loops = Vec::new();
        for bound in bounds {
            loops.push(self.bound(bound, index)?);
        }
        self.faces.push(Face {
            tag: Tag::of(&face)?,
            surface_instance: surface_inst.id,
            surface,
            same_sense: face.boolean(3)?,
            loops,
        });
        Ok(())
    }

    /// The loop of a bound, as a new loop of the face `face`.
    fn bound(&mut self, bound: Inst<'_>, face: usize) -> Result<usize, ImportError> {
        let along_loop = bound.boolean(2)?;
        let inst = instance(self.file, bound.reference(1)?)?
            .one_of(&["EDGE_LOOP", "VERTEX_LOOP"])?
            .arity(2)?;
        let index = self.loops.len();
        let boundary = if inst.keyword == "VERTEX_LOOP" {
            Boundary::Vertex(self.vertex(inst.reference(1)?)?)
        } else {
            let mut uses = Vec::new();
            for id in inst.references(1)? {
                uses.push(self.oriented_edge(id)?);
            }
            if uses.is_empty() {
                return Err(inst.malformed("has no edges"));
            }
            // A bound against its loop runs the loop backwards.
            if !along_loop {
                uses.reverse();
                for u in &mut uses {
                    u.orientation = !u.orientation;
                }
            }
            let ends = |u: &Use| {
                let (first, second, _) = self.edge_ends[u.edge];
                if u.orientation {
                    (first, second)
                } else {
                    (second, first)
                }
            };
            for (i, u) in uses.iter().enumerate() {
                let next = &uses[(i + 1) % uses.len()];
                if ends(u).1 != ends(next).0 {
                    return Err(inst.malformed(format!(
                        "#{} does not end where #{} starts",
                        u.tag.instance, next.tag.instance
                    )));
                }
            }
            let first = self.halfedges.len();
            let n = uses.len();
            for (i, u) in uses.into_iter().enumerate() {
                let (origin, _) = ends(&u);
                let same_sense = self.edge_ends[u.edge].2;
                self.halfedges.push(HalfEdge {
                    tag: u.tag,
                    edge: u.edge,
                    origin,
                    // Set when the edges are paired.
                    twin: usize::MAX,
                    next: first + (i + 1) % n,
                    prev: first + (i + n - 1) % n,
                    parent_loop: index,
                    forwards: u.orientation == same_sense,
                });
            }
            Boundary::HalfEdges((first..first + n).collect())
        };
        self.loops.push(Loop {
            tag: Tag::of(&inst)?,
            face,
            boundary,
        });
        Ok(index)
    }

    fn oriented_edge(&mut self, id: InstanceId) -> Result<Use, ImportError> {
        let oriented = instance(self.file, id)?
            .one_of(&["ORIENTED_EDGE"])?
            .arity(5)?;
        Ok(Use {
            tag: Tag::of(&oriented)?,
            edge: self.edge(oriented.reference(3)?)?,
            orientation: oriented.boolean(4)?,
        })
    }

    fn edge(&mut self, id: InstanceId) -> Result<usize, ImportError> {
        if let Some(&index) = self.edge_index.get(&id.get()) {
            return Ok(index);
        }
        let edge = instance(self.file, id)?.one_of(&["EDGE_CURVE"])?.arity(5)?;
        let first = self.vertex(edge.reference(1)?)?;
        let second = self.vertex(edge.reference(2)?)?;
        let same_sense = edge.boolean(4)?;
        let curve_inst = instance(self.file, edge.reference(3)?)?.one_of(&["LINE", "CIRCLE"])?;
        let curve = if curve_inst.keyword == "LINE" {
            let line = curve_inst.arity(3)?;
            let vector = instance(self.file, line.reference(2)?)?
                .one_of(&["VECTOR"])?
                .arity(3)?;
            let magnitude = vector.real(2)?;
            if !(magnitude.is_finite() && magnitude > 0.0) {
                return Err(vector.malformed("magnitude is not above zero"));
            }
            CurveShape::Line {
                origin: file::point(self.file, line.reference(1)?)?,
                direction: file::direction(self.file, vector.reference(1)?)?,
            }
        } else {
            let circle = curve_inst.arity(3)?;
            CurveShape::Circle {
                placement: placement(self.file, circle.reference(1)?)?,
                radius: circle.real(2)?,
            }
        };
        let (curve_start, curve_end) = if same_sense {
            (first, second)
        } else {
            (second, first)
        };
        let index = self.edges.len();
        self.edges.push(Edge {
            tag: Tag::of(&edge)?,
            curve_instance: curve_inst.id,
            curve,
            curve_start,
            curve_end,
            // Set when the edges are paired.
            along: usize::MAX,
        });
        self.edge_ends.push((first, second, same_sense));
        self.edge_index.insert(id.get(), index);
        Ok(index)
    }

    fn vertex(&mut self, id: InstanceId) -> Result<usize, ImportError> {
        if let Some(&index) = self.vertex_index.get(&id.get()) {
            return Ok(index);
        }
        let vertex = instance(self.file, id)?
            .one_of(&["VERTEX_POINT"])?
            .arity(2)?;
        let index = self.vertices.len();
        self.vertices.push(Vertex {
            tag: Tag::of(&vertex)?,
            position: file::point(self.file, vertex.reference(1)?)?,
        });
        self.vertex_index.insert(id.get(), index);
        Ok(index)
    }

    /// Each edge has exactly two halfedges, one running each way: they are
    /// twins, and the one running with the curve is the edge's own.
    fn pair_twins(&mut self) -> Result<(), ImportError> {
        let mut uses: Vec<Vec<usize>> = vec![Vec::new(); self.edges.len()];
        for (i, h) in self.halfedges.iter().enumerate() {
            uses[h.edge].push(i);
        }
        for (edge, used) in uses.into_iter().enumerate() {
            let not_paired = || ImportError::EdgeNotPaired {
                instance: self.edges[edge].tag.instance,
            };
            let [a, b] = used.as_slice() else {
                return Err(not_paired());
            };
            let (a, b) = (*a, *b);
            let (along, against) = match (self.halfedges[a].forwards, self.halfedges[b].forwards) {
                (true, false) => (a, b),
                (false, true) => (b, a),
                _ => return Err(not_paired()),
            };
            self.halfedges[along].twin = against;
            self.halfedges[against].twin = along;
            self.edges[edge].along = along;
        }
        Ok(())
    }
}

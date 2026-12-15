//! Reads a body's entities out of a file into plain data: which vertices,
//! edges, halfedges, loops and faces there are, how they link, and the shapes
//! they lie on. Nothing is built yet, and no record is touched.

use super::file::{self, Inst, instance, simple, stable_number};
use super::spline::{self, Spline};
use super::units::{Scale, read_units};
use crate::Value;
use crate::shapes::{CurveShape, Placement, SurfaceShape};
use crate::{ImportError, InstanceId, Part21File};
use geometry::{Point3, Vector3};
use std::collections::{HashMap, HashSet};
use topology::Fault;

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

/// The curve of an edge, as the file gives it.
pub(crate) enum EdgeCurve {
    /// A `LINE` or `CIRCLE`.
    Analytic(CurveShape),
    /// A `B_SPLINE_CURVE_WITH_KNOTS`, with `RATIONAL_B_SPLINE_CURVE` or not.
    Spline(Spline),
}

pub(crate) struct Edge {
    pub tag: Tag,
    /// The `LINE`, `CIRCLE` or spline curve.
    pub curve_instance: u32,
    pub curve: EdgeCurve,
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

/// The twin of a once-used halfedge in an open shell: the file has no entity
/// for it, so it has no tag. Its index among the halfedges is the number of
/// halfedges the file gives, plus its place in [`Model::free`].
pub(crate) struct FreeHalfEdge {
    pub edge: usize,
    pub origin: usize,
    /// The halfedge the file gives, which this one is the twin of.
    pub twin: usize,
    pub next: usize,
    pub prev: usize,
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
    /// The index in [`Model::shells`] of the shell it is in.
    pub shell: usize,
}

/// One shell of the body.
pub(crate) struct Shell {
    pub tag: Tag,
    /// Whether it is an `OPEN_SHELL`.
    pub open: bool,
}

/// A body's entities, read from a file. Links are indices into these lists.
pub(crate) struct Model {
    /// In the order the file lists them.
    pub shells: Vec<Shell>,
    pub vertices: Vec<Vertex>,
    pub edges: Vec<Edge>,
    /// The halfedges the file gives, in the order its loops give them. Every
    /// one is on a loop.
    pub halfedges: Vec<HalfEdge>,
    /// The free halfedges, in the order their edges are first met.
    pub free: Vec<FreeHalfEdge>,
    pub loops: Vec<Loop>,
    pub faces: Vec<Face>,
    /// Whether the body is a `SHELL_BASED_SURFACE_MODEL`, which is a sheet.
    /// A `MANIFOLD_SOLID_BREP` is a solid.
    pub sheet: bool,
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
    /// To millimetres.
    unit: Scale,
    vertices: Vec<Vertex>,
    vertex_index: HashMap<u32, usize>,
    edges: Vec<Edge>,
    edge_index: HashMap<u32, usize>,
    /// For each edge: its first and second vertex, and its `same_sense`.
    edge_ends: Vec<(usize, usize, bool)>,
    halfedges: Vec<HalfEdge>,
    loops: Vec<Loop>,
    faces: Vec<Face>,
    /// The shell being read.
    shell: usize,
}

/// Finds the body in `file` and reads it. A body is one `MANIFOLD_SOLID_BREP`
/// or `SHELL_BASED_SURFACE_MODEL`, or several of one kind held by the same
/// representation, which are one body with several shells.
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
            bodies.push(simple(raw)?);
        }
    }
    let Some(root) = bodies.first().copied() else {
        return Err(ImportError::NoBody);
    };
    let many = || ImportError::MultipleBodies {
        instances: bodies.iter().map(|b| b.id).collect(),
    };
    if bodies.len() > 1
        && (!bodies.iter().all(|b| b.keyword == root.keyword) || !one_representation(file, &bodies))
    {
        return Err(many());
    }
    let unit = read_units(file, &root)?.length;
    let mut shell_instances = Vec::new();
    for body in &bodies {
        shell_instances.extend(shells_of(file, *body)?);
    }
    let mut seen = HashSet::new();
    if !shell_instances.iter().all(|s| seen.insert(s.id)) {
        return Err(many());
    }

    let mut reader = Reader {
        file,
        unit,
        vertices: Vec::new(),
        vertex_index: HashMap::new(),
        edges: Vec::new(),
        edge_index: HashMap::new(),
        edge_ends: Vec::new(),
        halfedges: Vec::new(),
        loops: Vec::new(),
        faces: Vec::new(),
        shell: 0,
    };
    let mut shells = Vec::new();
    for (i, shell) in shell_instances.iter().enumerate() {
        reader.shell = i;
        let before = reader.faces.len();
        for face in shell.references(1)? {
            reader.face(face)?;
        }
        if reader.faces.len() == before {
            return Err(shell.malformed("has no faces"));
        }
        shells.push(Shell {
            tag: Tag::of(shell)?,
            open: shell.keyword == "OPEN_SHELL",
        });
    }
    let free = reader.pair_twins(&shells)?;
    Ok(Model {
        shells,
        vertices: reader.vertices,
        edges: reader.edges,
        halfedges: reader.halfedges,
        free,
        loops: reader.loops,
        faces: reader.faces,
        sheet: root.keyword == "SHELL_BASED_SURFACE_MODEL",
    })
}

/// Whether one representation lists every one of `bodies` as an item.
fn one_representation(file: &Part21File, bodies: &[Inst<'_>]) -> bool {
    file.instances.iter().any(|raw| match raw.parts.as_slice() {
        [part] if !raw.complex => match part.params.as_slice() {
            [_, Value::List(items), Value::Reference(_)] => bodies.iter().all(|b| {
                items
                    .iter()
                    .any(|v| matches!(v, Value::Reference(id) if id.get() == b.id))
            }),
            _ => false,
        },
        _ => false,
    })
}

/// The shells of a body: a solid's one must be closed, and a surface model's
/// may be open or closed, each listed once.
fn shells_of<'a>(file: &'a Part21File, root: Inst<'a>) -> Result<Vec<Inst<'a>>, ImportError> {
    let root = root.arity(2)?;
    if root.keyword == "MANIFOLD_SOLID_BREP" {
        let shell = instance(file, root.reference(1)?)?;
        if shell.keyword == "OPEN_SHELL" {
            return Err(root.malformed("a solid's shell must be closed"));
        }
        return Ok(vec![shell.one_of(&["CLOSED_SHELL"])?.arity(2)?]);
    }
    let listed = root.references(1)?;
    if listed.is_empty() {
        return Err(root.malformed("has no shell"));
    }
    let mut seen = HashSet::new();
    if !listed.iter().all(|id| seen.insert(id.get())) {
        return Err(ImportError::MultipleShells { instance: root.id });
    }
    listed
        .iter()
        .map(|id| {
            instance(file, *id)?
                .one_of(&["OPEN_SHELL", "CLOSED_SHELL"])?
                .arity(2)
        })
        .collect()
}

/// A placement's origin and axes, as the file gives them. An axis left out
/// (`$`) is +z, and a reference direction left out is
/// [`default_ref_direction`]'s. One the file gives is used as it is.
pub(crate) fn placement(
    file: &Part21File,
    id: InstanceId,
    unit: Scale,
) -> Result<Placement, ImportError> {
    let p = instance(file, id)?
        .one_of(&["AXIS2_PLACEMENT_3D"])?
        .arity(4)?;
    let origin = file::point(file, p.reference(1)?, unit)?;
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
            "PLANE" => SurfaceShape::Plane(placement(
                self.file,
                surface_inst.arity(2)?.reference(1)?,
                self.unit,
            )?),
            _ => {
                let s = surface_inst.arity(3)?;
                SurfaceShape::Cylinder {
                    placement: placement(self.file, s.reference(1)?, self.unit)?,
                    radius: s.length(2, self.unit)?,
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
            shell: self.shell,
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
        let curve_id = edge.reference(3)?;
        let curve_raw = self.file.instance(curve_id.get());
        let curve = match curve_raw {
            Some(raw) if spline::is_spline(raw) => {
                EdgeCurve::Spline(spline::read(self.file, raw, self.unit)?)
            }
            _ => EdgeCurve::Analytic(self.analytic(curve_id)?),
        };
        let (curve_start, curve_end) = if same_sense {
            (first, second)
        } else {
            (second, first)
        };
        let index = self.edges.len();
        self.edges.push(Edge {
            tag: Tag::of(&edge)?,
            curve_instance: curve_id.get(),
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

    /// The `LINE` or `CIRCLE` at `id`.
    fn analytic(&self, id: InstanceId) -> Result<CurveShape, ImportError> {
        let curve_inst = instance(self.file, id)?.one_of(&["LINE", "CIRCLE"])?;
        Ok(if curve_inst.keyword == "LINE" {
            let line = curve_inst.arity(3)?;
            let vector = instance(self.file, line.reference(2)?)?
                .one_of(&["VECTOR"])?
                .arity(3)?;
            let magnitude = vector.real(2)?;
            if !(magnitude.is_finite() && magnitude > 0.0) {
                return Err(vector.malformed("magnitude is not above zero"));
            }
            CurveShape::Line {
                origin: file::point(self.file, line.reference(1)?, self.unit)?,
                direction: file::direction(self.file, vector.reference(1)?)?,
            }
        } else {
            let circle = curve_inst.arity(3)?;
            CurveShape::Circle {
                placement: placement(self.file, circle.reference(1)?, self.unit)?,
                radius: circle.length(2, self.unit)?,
            }
        })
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
            position: file::point(self.file, vertex.reference(1)?, self.unit)?,
        });
        self.vertex_index.insert(id.get(), index);
        Ok(index)
    }

    /// Each edge has two halfedges, one running each way: they are twins,
    /// and the one running with the curve is the edge's own. In an open shell
    /// an edge used once has a free halfedge for its other side. Returns the
    /// free halfedges, linked into cycles.
    fn pair_twins(&mut self, shells: &[Shell]) -> Result<Vec<FreeHalfEdge>, ImportError> {
        let mut uses: Vec<Vec<usize>> = vec![Vec::new(); self.edges.len()];
        for (i, h) in self.halfedges.iter().enumerate() {
            uses[h.edge].push(i);
        }
        let shell_of = |h: &HalfEdge| self.faces[self.loops[h.parent_loop].face].shell;
        let shells_of_uses: Vec<Vec<usize>> = uses
            .iter()
            .map(|used| used.iter().map(|&u| shell_of(&self.halfedges[u])).collect())
            .collect();
        let first_free = self.halfedges.len();
        let mut free = Vec::new();
        for (edge, used) in uses.into_iter().enumerate() {
            let not_paired = || ImportError::EdgeNotPaired {
                instance: self.edges[edge].tag.instance,
            };
            let in_shells = &shells_of_uses[edge];
            match used.as_slice() {
                [only] if shells[in_shells[0]].open => {
                    let t = *only;
                    let f = first_free + free.len();
                    let origin = self.halfedges[self.halfedges[t].next].origin;
                    self.halfedges[t].twin = f;
                    self.edges[edge].along = if self.halfedges[t].forwards { t } else { f };
                    free.push(FreeHalfEdge {
                        edge,
                        origin,
                        twin: t,
                        // Set when the free halfedges are linked.
                        next: usize::MAX,
                        prev: usize::MAX,
                    });
                }
                [a, b] if in_shells[0] == in_shells[1] => {
                    let (a, b) = (*a, *b);
                    let (along, against) =
                        match (self.halfedges[a].forwards, self.halfedges[b].forwards) {
                            (true, false) => (a, b),
                            (false, true) => (b, a),
                            _ => return Err(not_paired()),
                        };
                    self.halfedges[along].twin = against;
                    self.halfedges[against].twin = along;
                    self.edges[edge].along = along;
                }
                _ => return Err(not_paired()),
            }
        }
        self.link_free(first_free, &mut free)?;
        Ok(free)
    }

    /// Links the free halfedges into cycles: each one's next is the free
    /// halfedge that leaves where it arrives. Uses in equal uses out at every
    /// vertex, so as long as at most one leaves each, every one has a next. A
    /// vertex that two leave is a pinched boundary, refused.
    fn link_free(&self, first_free: usize, free: &mut [FreeHalfEdge]) -> Result<(), ImportError> {
        let mut leaving: HashMap<usize, usize> = HashMap::new();
        let mut counts = vec![0_usize; self.vertices.len()];
        for (j, f) in free.iter().enumerate() {
            leaving.insert(f.origin, first_free + j);
            counts[f.origin] += 1;
        }
        // The vertex met first, if several are pinched.
        if let Some(vertex) = counts.iter().position(|&n| n > 1) {
            let tag = &self.vertices[vertex].tag;
            return Err(ImportError::Invalid {
                fault: Fault::PinchedBoundary,
                keyword: tag.keyword.clone(),
                instance: tag.instance,
            });
        }
        for j in 0..free.len() {
            // The free halfedge arrives where its twin starts.
            let arrives = self.halfedges[free[j].twin].origin;
            let next = *leaving.get(&arrives).ok_or_else(|| {
                let tag = &self.edges[free[j].edge].tag;
                ImportError::EdgeNotPaired {
                    instance: tag.instance,
                }
            })?;
            free[j].next = next;
            free[next - first_free].prev = first_free + j;
        }
        Ok(())
    }
}

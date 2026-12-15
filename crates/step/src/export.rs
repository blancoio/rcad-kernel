use crate::shapes::{
    CurveShape, Placement, SurfaceShape, curve_shape, on_one_plane, surface_shape,
};
use crate::{
    ContextIds, ExportError, Header, InstanceId, Part21Writer, ProductSpec, Value,
    write_ap242_header_and_context,
};
use geometry::Point3;
use std::collections::HashMap;
use topology::{
    Body, BodyKind, Edge, Face, HalfEdge, Handle, Loop, LoopBoundary, Shell, StableId, Vertex,
};

/// What an exported file says about itself.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportOptions {
    /// The product the body belongs to. Its `name` also names the solid or
    /// surface model.
    pub product: ProductSpec,
    /// `FILE_DESCRIPTION`'s description.
    pub description: String,
    /// `FILE_NAME`'s name.
    pub file_name: String,
    /// When the file was written, as `YYYY-MM-DDThh:mm:ss`. Given by the
    /// caller, so the same body and options always give the same file.
    pub time_stamp: String,
    /// The length uncertainty of the file's context, in millimetres.
    pub length_uncertainty_mm: f64,
}

/// Writes `body` as an AP242 Part 21 file.
///
/// The body's kind picks the model: a solid is a `MANIFOLD_SOLID_BREP` on a
/// `CLOSED_SHELL`, a sheet a `SHELL_BASED_SURFACE_MODEL`. The shell of a sheet
/// is an `OPEN_SHELL` if the body has a free halfedge and a `CLOSED_SHELL` if
/// it has none. The faces do not choose which model, but a solid whose faces
/// all lie on one plane has no volume and is refused: see
/// [`ExportError::SolidWithoutVolume`]. See docs/design.md for the rest of the
/// mapping.
///
/// Every entity that comes from a kernel entity is named `rcad:` and the
/// entity's stable ID, so that a file can be matched back to the body.
///
/// A solid with a free halfedge is not a valid body, and has no mapping onto
/// an open shell: it is written as a closed solid, which it is not.
///
/// Faces are written in the order of their stable IDs, and each loop from its
/// halfedge with the lowest one. Vertices and edges are written where a face
/// first uses them. The result depends on the body's IDs and links, and not
/// on where its entities sit in memory.
///
/// A body of several shells is written as several items, one per shell in
/// the order of the shells' IDs, in one representation.
///
/// Fails, before returning any text, if the body has no shell, if it
/// is a solid with no volume, or
/// if a curve or surface is not a line, circle, plane or cylinder. P-curves
/// are not written, so they can be of any type. It does not validate the body:
/// check [`Body::validate`] first.
pub fn export_body(body: &Body, options: &ExportOptions) -> Result<String, ExportError> {
    let mut shells: Vec<ShellFaces> = Vec::new();
    for (shell_handle, shell) in body.shells().iter() {
        let mut faces: Vec<(StableId, Handle<Face>)> = Vec::new();
        for &face in shell.faces() {
            faces.push((body.faces().id(face)?, face));
        }
        faces.sort_by_key(|&(id, _)| id);
        if faces.is_empty() {
            return Err(ExportError::EmptyShell);
        }
        shells.push(ShellFaces {
            handle: shell_handle,
            id: body.shells().id(shell_handle)?,
            faces,
        });
    }
    if shells.is_empty() {
        return Err(ExportError::NoShell);
    }
    shells.sort_by_key(|s| s.id);

    // Every surface is checked before anything is written.
    let mut surfaces = Vec::new();
    for shell in &shells {
        for &(id, face) in &shell.faces {
            let shape = surface_shape(body.faces().get(face)?.surface(), id)?;
            surfaces.push(shape);
        }
    }
    let model = if body.kind() == BodyKind::Sheet {
        Model::Surface
    } else {
        Model::Solid
    };

    let header = Header::ap242(
        &options.description,
        &options.file_name,
        &options.time_stamp,
    );
    let (writer, context) =
        write_ap242_header_and_context(header, &options.product, options.length_uncertainty_mm)?;
    let mut out = Exporter {
        body,
        w: writer,
        vertices: HashMap::new(),
        edges: HashMap::new(),
    };

    let mut written = Vec::new();
    let mut shapes = surfaces.iter();
    for shell in &shells {
        let mut face_ids = Vec::new();
        for (&(id, face), shape) in shell.faces.iter().zip(shapes.by_ref()) {
            face_ids.push(out.face(id, face, shape)?);
        }
        let open = match model {
            Model::Surface => has_free_halfedge(body, shell.handle)?,
            Model::Solid => false,
        };
        written.push((shell.id, face_ids, open));
    }
    if body.kind() != BodyKind::Sheet && on_one_plane(&surfaces, options.length_uncertainty_mm) {
        return Err(ExportError::SolidWithoutVolume);
    }
    out.finish(written, model, options.product.name.as_str(), context)
}

/// The faces of one shell, by stable ID.
struct ShellFaces {
    handle: Handle<Shell>,
    id: StableId,
    faces: Vec<(StableId, Handle<Face>)>,
}

/// What the shell is written under.
#[derive(Clone, Copy)]
enum Model {
    Solid,
    Surface,
}

/// Whether any halfedge with no loop has its twin on a face of `shell`, so
/// that the shell's faces leave an edge with nothing on its other side.
fn has_free_halfedge(body: &Body, shell: Handle<Shell>) -> Result<bool, ExportError> {
    for (_, h) in body.halfedges().iter() {
        if h.parent_loop().is_some() {
            continue;
        }
        let Some(bound) = body.halfedges().get(h.twin())?.parent_loop() else {
            continue;
        };
        let face = body.loops().get(bound)?.face();
        if body.faces().get(face)?.shell() == shell {
            return Ok(true);
        }
    }
    Ok(false)
}

fn r(id: InstanceId) -> Value {
    Value::Reference(id)
}

fn name(id: StableId) -> Value {
    Value::string(format!("rcad:{}", id.get()))
}

fn unnamed() -> Value {
    Value::string("")
}

/// Three coordinates, with a negative zero written as zero: `-0.0` is a
/// legal real, but it is rounding noise here and makes files differ for no
/// reason.
fn triple(x: f64, y: f64, z: f64) -> Value {
    let real = |v: f64| Value::Real(v + 0.0);
    Value::List(vec![real(x), real(y), real(z)])
}

struct Exporter<'a> {
    body: &'a Body,
    w: Part21Writer,
    vertices: HashMap<Handle<Vertex>, InstanceId>,
    edges: HashMap<Handle<Edge>, InstanceId>,
}

impl Exporter<'_> {
    fn point(&mut self, p: Point3) -> Result<InstanceId, ExportError> {
        Ok(self
            .w
            .add("CARTESIAN_POINT", &[unnamed(), triple(p.x, p.y, p.z)])?)
    }

    fn direction(&mut self, v: geometry::Vector3) -> Result<InstanceId, ExportError> {
        Ok(self
            .w
            .add("DIRECTION", &[unnamed(), triple(v.x, v.y, v.z)])?)
    }

    fn placement(&mut self, p: Placement) -> Result<InstanceId, ExportError> {
        let origin = self.point(p.origin)?;
        let axis = self.direction(p.axis)?;
        let reference = self.direction(p.ref_direction)?;
        Ok(self.w.add(
            "AXIS2_PLACEMENT_3D",
            &[unnamed(), r(origin), r(axis), r(reference)],
        )?)
    }

    fn vertex(&mut self, vertex: Handle<Vertex>) -> Result<InstanceId, ExportError> {
        if let Some(&id) = self.vertices.get(&vertex) {
            return Ok(id);
        }
        let position = self.body.vertices().get(vertex)?.position();
        let point = self.point(position)?;
        let id = self.w.add(
            "VERTEX_POINT",
            &[name(self.body.vertices().id(vertex)?), r(point)],
        )?;
        self.vertices.insert(vertex, id);
        Ok(id)
    }

    /// The `EDGE_CURVE` of `edge`, from the vertex its own halfedge starts at
    /// to the vertex its twin starts at, written the first time it is needed.
    fn edge(&mut self, edge: Handle<Edge>) -> Result<InstanceId, ExportError> {
        if let Some(&id) = self.edges.get(&edge) {
            return Ok(id);
        }
        let record = self.body.edges().get(edge)?;
        let edge_id = self.body.edges().id(edge)?;
        let shape = curve_shape(record.curve(), edge_id)?;
        let along = self.body.halfedges().get(record.halfedge())?;
        let back = self.body.halfedges().get(along.twin())?;
        let start = self.vertex(along.origin())?;
        let end = self.vertex(back.origin())?;
        let curve = match shape {
            CurveShape::Line { origin, direction } => {
                let origin = self.point(origin)?;
                let direction = self.direction(direction)?;
                let vector = self
                    .w
                    .add("VECTOR", &[unnamed(), r(direction), Value::Real(1.0)])?;
                self.w.add("LINE", &[unnamed(), r(origin), r(vector)])?
            }
            CurveShape::Circle { placement, radius } => {
                let placement = self.placement(placement)?;
                self.w
                    .add("CIRCLE", &[unnamed(), r(placement), Value::Real(radius)])?
            }
        };
        // The edge runs the way its curve's parameter does, so it agrees
        // with the curve.
        let id = self.w.add(
            "EDGE_CURVE",
            &[name(edge_id), r(start), r(end), r(curve), Value::bool(true)],
        )?;
        self.edges.insert(edge, id);
        Ok(id)
    }

    /// The halfedges of a loop in order, starting from the one with the
    /// lowest ID.
    fn cycle(
        &self,
        bound: Handle<Loop>,
        first: Handle<HalfEdge>,
    ) -> Result<Vec<Handle<HalfEdge>>, ExportError> {
        let mut cycle = vec![first];
        let mut at = self.body.halfedges().get(first)?.next();
        while at != first {
            // A cycle cannot be longer than the body has halfedges.
            if cycle.len() > self.body.halfedges().len() {
                return Err(ExportError::BrokenLoop {
                    id: self.body.loops().id(bound)?,
                });
            }
            cycle.push(at);
            at = self.body.halfedges().get(at)?.next();
        }
        let mut lowest = 0;
        let mut lowest_id = self.body.halfedges().id(first)?;
        for (i, &h) in cycle.iter().enumerate() {
            let id = self.body.halfedges().id(h)?;
            if id < lowest_id {
                (lowest, lowest_id) = (i, id);
            }
        }
        cycle.rotate_left(lowest);
        Ok(cycle)
    }

    /// An `EDGE_LOOP` or `VERTEX_LOOP`.
    fn bound_loop(&mut self, bound: Handle<Loop>) -> Result<InstanceId, ExportError> {
        let id = self.body.loops().id(bound)?;
        match self.body.loops().get(bound)?.boundary() {
            LoopBoundary::Vertex(vertex) => {
                let vertex = self.vertex(vertex)?;
                Ok(self.w.add("VERTEX_LOOP", &[name(id), r(vertex)])?)
            }
            LoopBoundary::HalfEdges(first) => {
                let mut oriented = Vec::new();
                for h in self.cycle(bound, first)? {
                    let halfedge = self.body.halfedges().get(h)?;
                    let edge = self.edge(halfedge.edge())?;
                    let forwards = self.body.edges().get(halfedge.edge())?.halfedge() == h;
                    let written = self.w.add(
                        "ORIENTED_EDGE",
                        &[
                            name(self.body.halfedges().id(h)?),
                            Value::Derived,
                            Value::Derived,
                            r(edge),
                            Value::bool(forwards),
                        ],
                    )?;
                    oriented.push(r(written));
                }
                Ok(self
                    .w
                    .add("EDGE_LOOP", &[name(id), Value::List(oriented)])?)
            }
        }
    }

    fn face(
        &mut self,
        id: StableId,
        face: Handle<Face>,
        surface: &SurfaceShape,
    ) -> Result<InstanceId, ExportError> {
        let record = self.body.faces().get(face)?;
        let mut inner = record.inner_loops().to_vec();
        let mut keyed = Vec::new();
        for h in inner.drain(..) {
            keyed.push((self.body.loops().id(h)?, h));
        }
        keyed.sort_by_key(|&(id, _)| id);

        let mut bounds = Vec::new();
        let outer = self.bound_loop(record.outer_loop())?;
        bounds.push(r(self.w.add(
            "FACE_OUTER_BOUND",
            &[unnamed(), r(outer), Value::bool(true)],
        )?));
        for (_, h) in keyed {
            let hole = self.bound_loop(h)?;
            bounds.push(r(self
                .w
                .add("FACE_BOUND", &[unnamed(), r(hole), Value::bool(true)])?));
        }
        let surface = match *surface {
            SurfaceShape::Plane(placement) => {
                let placement = self.placement(placement)?;
                self.w.add("PLANE", &[unnamed(), r(placement)])?
            }
            SurfaceShape::Cylinder { placement, radius } => {
                let placement = self.placement(placement)?;
                self.w.add(
                    "CYLINDRICAL_SURFACE",
                    &[unnamed(), r(placement), Value::Real(radius)],
                )?
            }
        };
        Ok(self.w.add(
            "ADVANCED_FACE",
            &[
                name(id),
                Value::List(bounds),
                r(surface),
                Value::bool(record.same_sense()),
            ],
        )?)
    }

    /// The shells, the solids or surface models on them, and their link to
    /// the product. Each shell is written with the IDs of its faces and
    /// whether it is open.
    fn finish(
        mut self,
        shells: Vec<(StableId, Vec<InstanceId>, bool)>,
        model: Model,
        product_name: &str,
        context: ContextIds,
    ) -> Result<String, ExportError> {
        let mut items = Vec::new();
        for (shell_id, faces, open) in shells {
            let faces = Value::List(faces.into_iter().map(r).collect());
            let keyword = if open { "OPEN_SHELL" } else { "CLOSED_SHELL" };
            let shell = self.w.add(keyword, &[name(shell_id), faces])?;
            let item = match model {
                Model::Solid => self.w.add(
                    "MANIFOLD_SOLID_BREP",
                    &[Value::string(product_name), r(shell)],
                )?,
                Model::Surface => self.w.add(
                    "SHELL_BASED_SURFACE_MODEL",
                    &[Value::string(product_name), Value::List(vec![r(shell)])],
                )?,
            };
            items.push(r(item));
        }
        let representation = match model {
            Model::Solid => "ADVANCED_BREP_SHAPE_REPRESENTATION",
            Model::Surface => "MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
        };
        let origin = Placement {
            origin: Point3::new(0.0, 0.0, 0.0),
            axis: geometry::Vector3::new(0.0, 0.0, 1.0),
            ref_direction: geometry::Vector3::new(1.0, 0.0, 0.0),
        };
        let origin = self.placement(origin)?;
        let rep = self.w.add(
            representation,
            &[
                Value::string(product_name),
                Value::List(items.into_iter().chain([r(origin)]).collect()),
                r(context.representation_context),
            ],
        )?;
        self.w.add(
            "SHAPE_DEFINITION_REPRESENTATION",
            &[r(context.product_definition_shape), r(rep)],
        )?;
        Ok(self.w.finish())
    }
}

use crate::shapes::{CurveShape, Placement, SurfaceShape, curve_shape, is_sheet, surface_shape};
use crate::{
    ContextIds, ExportError, Header, InstanceId, Part21Writer, ProductSpec, Value,
    context_uncertainty, write_ap242_header_and_context,
};
use geometry::Point3;
use std::collections::HashMap;
use topology::{Body, Edge, Face, HalfEdge, Handle, Loop, LoopBoundary, StableId, Vertex};

/// What an exported file says about itself.
///
/// Non-exhaustive, so that a new option is not a breaking change: start from
/// [`ExportOptions::new`] and change what you need with the `with_` setters.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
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
    /// The length uncertainty of the file's context, in millimetres. It must
    /// be positive and finite, and at least the largest tolerance stored on
    /// any vertex or edge of the body, so that the file covers the loosest
    /// geometry in it: [`export_body`] refuses a smaller one.
    pub length_uncertainty_mm: f64,
}

impl ExportOptions {
    /// Options for a file of `product` written at `time_stamp`, with no
    /// description or file name, and the kernel's linear tolerance, `1e-5`
    /// mm, as the uncertainty. Nothing is checked until
    /// [`export_body`].
    pub fn new(product: ProductSpec, time_stamp: impl Into<String>) -> Self {
        Self {
            product,
            description: String::new(),
            file_name: String::new(),
            time_stamp: time_stamp.into(),
            length_uncertainty_mm: numeric::Tolerance::default().linear(),
        }
    }

    /// These options with `description` as `FILE_DESCRIPTION`'s.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// These options with `file_name` as `FILE_NAME`'s name.
    #[must_use]
    pub fn with_file_name(mut self, file_name: impl Into<String>) -> Self {
        self.file_name = file_name.into();
        self
    }

    /// These options with `length_uncertainty_mm` as the file's length
    /// uncertainty, in millimetres.
    #[must_use]
    pub fn with_length_uncertainty_mm(mut self, length_uncertainty_mm: f64) -> Self {
        self.length_uncertainty_mm = length_uncertainty_mm;
        self
    }
}

/// Writes `body` as an AP242 Part 21 file.
///
/// One shell is one `MANIFOLD_SOLID_BREP` on a `CLOSED_SHELL`, or, if all its
/// faces lie on a single plane or cylinder and so enclose nothing, a
/// `SHELL_BASED_SURFACE_MODEL` on an `OPEN_SHELL`. See docs/design.md for the
/// rest of the mapping.
///
/// Every entity that comes from a kernel entity is named `rcad:` and the
/// entity's stable ID, so that a file can be matched back to the body.
///
/// A body with a free halfedge is written correctly only if all its faces lie
/// on one surface; any other is written as a closed solid, which it is not,
/// until export goes by free edges.
///
/// Faces are written in the order of their stable IDs, and each loop from its
/// halfedge with the lowest one. Vertices and edges are written where a face
/// first uses them. The result depends on the body's IDs and links, and not
/// on where its entities sit in memory.
///
/// The file has one length uncertainty, [`ExportOptions::length_uncertainty_mm`],
/// written as given, and a body may store a tolerance on each vertex and
/// edge. The caller's value must be at least the largest of those, or the
/// file would claim to be tighter than its geometry: a smaller one is
/// refused with [`ExportError::UncertaintyBelowTolerance`], naming both. What
/// is lost is the per-entity detail: a file read back is as loose as the
/// import measures each entity, not as loose as the stored value, and a
/// stored value that was only a claim, with no real gap behind it, does not
/// come back. See [`import_body`](crate::import_body).
///
/// Fails, before returning any text, if the body has no shell or several, if
/// a curve or surface is not a line, circle, plane or cylinder, or, after
/// those, if the uncertainty is not positive and finite
/// ([`StepError::InvalidUncertainty`](crate::StepError::InvalidUncertainty))
/// or is under a stored tolerance. P-curves are not written, so they can be
/// of any type. It does not validate the body: check [`Body::validate`]
/// first.
pub fn export_body(body: &Body, options: &ExportOptions) -> Result<String, ExportError> {
    let mut shells = body.shells().iter();
    let (shell_handle, shell) = match (shells.next(), shells.next()) {
        (None, _) => return Err(ExportError::NoShell),
        (Some(_), Some(_)) => {
            return Err(ExportError::MultipleShells {
                count: body.shells().len(),
            });
        }
        (Some(only), None) => only,
    };
    let shell_id = body.shells().id(shell_handle)?;

    let mut faces: Vec<(StableId, Handle<Face>)> = Vec::new();
    for &face in shell.faces() {
        faces.push((body.faces().id(face)?, face));
    }
    faces.sort_by_key(|&(id, _)| id);
    if faces.is_empty() {
        return Err(ExportError::EmptyShell);
    }

    // Every surface is checked before anything is written, and the whole set
    // decides whether the shell is closed.
    let mut surfaces = Vec::new();
    for &(id, face) in &faces {
        let shape = surface_shape(body.faces().get(face)?.surface(), id)?;
        surfaces.push(shape);
    }
    let closed = !is_sheet(&surfaces);

    let header = Header::ap242(
        &options.description,
        &options.file_name,
        &options.time_stamp,
    );
    let requested = options.length_uncertainty_mm;
    // A bad value is refused first, as the header would refuse it.
    context_uncertainty([requested])?;
    let largest = body
        .vertices()
        .iter()
        .filter_map(|(_, v)| v.tolerance())
        .chain(body.edges().iter().filter_map(|(_, e)| e.tolerance()))
        .reduce(f64::max);
    if let Some(largest) = largest
        && requested < largest
    {
        return Err(ExportError::UncertaintyBelowTolerance { requested, largest });
    }
    let (writer, context) = write_ap242_header_and_context(header, &options.product, requested)?;
    let mut out = Exporter {
        body,
        w: writer,
        vertices: HashMap::new(),
        edges: HashMap::new(),
    };

    let mut face_ids = Vec::new();
    for (&(id, face), shape) in faces.iter().zip(&surfaces) {
        face_ids.push(out.face(id, face, shape)?);
    }
    out.finish(
        shell_id,
        face_ids,
        closed,
        options.product.name.as_str(),
        context,
    )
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

    /// The shell, the solid or surface model on it, and their link to the
    /// product.
    fn finish(
        mut self,
        shell_id: StableId,
        faces: Vec<InstanceId>,
        closed: bool,
        product_name: &str,
        context: ContextIds,
    ) -> Result<String, ExportError> {
        let faces = Value::List(faces.into_iter().map(r).collect());
        let (item, representation) = if closed {
            let shell = self.w.add("CLOSED_SHELL", &[name(shell_id), faces])?;
            let solid = self.w.add(
                "MANIFOLD_SOLID_BREP",
                &[Value::string(product_name), r(shell)],
            )?;
            (solid, "ADVANCED_BREP_SHAPE_REPRESENTATION")
        } else {
            let shell = self.w.add("OPEN_SHELL", &[name(shell_id), faces])?;
            let model = self.w.add(
                "SHELL_BASED_SURFACE_MODEL",
                &[Value::string(product_name), Value::List(vec![r(shell)])],
            )?;
            (model, "MANIFOLD_SURFACE_SHAPE_REPRESENTATION")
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
                Value::List(vec![r(item), r(origin)]),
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

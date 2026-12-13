//! Checks that a [`Body`] is well formed. The Euler operators already keep its
//! structure so; this is a second line of defence.

use crate::{Body, Edge, Entities, Face, HalfEdge, Handle, Loop, LoopBoundary, Shell, Vertex};
use geometry::{Circle2, Curve2, Ellipse2, Line2, Point2, SignedArea, Winding};
use numeric::{Sign, Tolerance, orient2d};
use nurbs::NurbsCurve2;
use std::collections::{HashMap, HashSet};
use std::fmt;

/// What [`Body::validate`] found wrong, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationError {
    pub fault: Fault,
    /// The entity where the fault was noticed. If two disagree, either may be
    /// the wrong one.
    pub entity: Entity,
}

/// An entity of any kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entity {
    Vertex(Handle<Vertex>),
    HalfEdge(Handle<HalfEdge>),
    Edge(Handle<Edge>),
    Loop(Handle<Loop>),
    Face(Handle<Face>),
    Shell(Handle<Shell>),
}

/// A way in which a body can be malformed.
///
/// Non-exhaustive so that new checks are not a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// It refers to an entity that does not exist.
    DanglingHandle,
    /// A face and its shell, or a loop and its face, do not refer to each
    /// other exactly once.
    OwnerMismatch,
    /// Following `next` from a loop's halfedge does not visit exactly the
    /// loop's halfedges, or `prev` does not lead back.
    LoopNotClosed,
    /// A halfedge is not its twin's twin, or is its own.
    TwinNotReciprocal,
    /// An edge and a pair of twins do not refer to each other.
    EdgeMismatch,
    /// Both sides of an edge run the same way, or a halfedge does not end
    /// where the next one starts.
    InconsistentWinding,
    /// A vertex's outgoing halfedge starts elsewhere, or is missing although
    /// the vertex is not the lone vertex of exactly one loop.
    VertexMismatch,
    /// The shell's counts do not satisfy the Euler-Poincaré formula for any
    /// number of handles.
    EulerPoincare,
    /// The faces around a vertex do not form a single fan.
    NonManifoldVertex,
    /// A shell is empty, is in several parts, or shares an edge with another.
    ShellNotConnected,
    /// The vertex is coincident with two others that are not coincident with
    /// each other.
    CoincidenceNotTransitive,
    /// The vertex has a NaN or infinite coordinate.
    NonFinitePosition,
    /// A loop winds the wrong way in its face's (u, v) space for the face's
    /// sense: an outer loop must run anticlockwise about the outward normal,
    /// and a hole clockwise.
    WrongLoopWinding,
    /// A loop of straight p-curves encloses no area, so it has no winding.
    DegenerateLoop,
    /// A loop with arcs or splines encloses no more area than the bound on
    /// the rounding of its computation, so it is too thin to say which way it
    /// winds. Unlike [`DegenerateLoop`](Self::DegenerateLoop), the area may
    /// not be zero: it is not certified either way.
    LoopTooThin,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fault = match self.fault {
            Fault::DanglingHandle => "refers to an entity that does not exist",
            Fault::OwnerMismatch => "disagrees with its owner",
            Fault::LoopNotClosed => "is not in a closed loop",
            Fault::TwinNotReciprocal => "is not its twin's twin",
            Fault::EdgeMismatch => "edge and halfedges disagree",
            Fault::InconsistentWinding => "does not run opposite to its twin",
            Fault::VertexMismatch => "vertex and what it bounds disagree",
            Fault::EulerPoincare => "does not satisfy the Euler-Poincaré formula",
            Fault::NonManifoldVertex => "has faces in more than one fan",
            Fault::ShellNotConnected => "is not one connected shell",
            Fault::NonFinitePosition => "has a NaN or infinite coordinate",
            Fault::WrongLoopWinding => "winds the wrong way for its face's sense",
            Fault::DegenerateLoop => "encloses no area, so has no winding",
            Fault::LoopTooThin => "encloses too little area to judge its winding",
            Fault::CoincidenceNotTransitive => {
                "is coincident with two vertices that are not coincident"
            }
        };
        write!(f, "{:?}: {fault}", self.entity)
    }
}

impl std::error::Error for ValidationError {}

impl Body {
    /// Checks everything [`validate_structure`](Self::validate_structure) does,
    /// and that each loop of each face winds the right way in the face's
    /// (u, v) space for the face's [sense](Face::same_sense): an outer loop
    /// anticlockwise about the outward normal, and a hole clockwise. The
    /// outward normal is `S_u × S_v` when the sense is `true`, which is
    /// anticlockwise in (u, v); when the sense is `false` every loop must wind
    /// the other way. Reports the first fault found.
    ///
    /// For finished bodies: one part-built with the Euler operators has faces
    /// with spurs, or edges whose p-curves are for another face, and no
    /// winding to judge; use `validate_structure` for those.
    ///
    /// The winding is decided from the p-curves' (u, v) positions alone, by
    /// the rule that fits the loop:
    /// - a loop of straight p-curves, exactly: one that encloses no area at
    ///   its lowest corner, such as a spur, fails with
    ///   [`Fault::DegenerateLoop`];
    /// - a loop of one [`Circle2`] or [`Ellipse2`] edge, by the way the curve
    ///   turns;
    /// - a loop of several p-curves where some are arcs or splines, and a loop
    ///   of one spline, by its signed area, as [`loop_area`](Self::loop_area)
    ///   gives it, with a bound on the rounding of that computation. It is
    ///   judged only if the area is larger than its bound (`>`, not `>=`): a
    ///   loop whose area is no larger fails with [`Fault::LoopTooThin`], a
    ///   loop too thin to tell, which is not the same as one that has no
    ///   area. The bound does not cover
    ///   [`evaluate`](geometry::Curve2::evaluate) putting an end a few ulps
    ///   off.
    ///
    /// Two kinds of loop are skipped, without a fault, because there is
    /// nothing this can decide, so nothing else checks their winding:
    /// - a loop with any p-curve other than a [`Line2`], a `Circle2`, an
    ///   `Ellipse2` or a [`NurbsCurve2`], including one that cannot be saved
    ///   because it has no record;
    /// - the lone vertex of a loop with no edges, which has no extent.
    ///
    /// The first fault is the first in this order: the structure
    /// ([`validate_structure`](Self::validate_structure)), then each face in
    /// the body's order, its outer loop and then its holes, and for each loop
    /// the first halfedge, in the order the loop runs, whose start or end
    /// cannot be read, then the loop's own fault, then the wrong winding.
    /// Does not check curves, p-curves or surfaces against one another.
    pub fn validate(&self, tolerance: Tolerance) -> Result<(), ValidationError> {
        self.validate_structure(tolerance)?;
        self.check_winding()
    }

    /// Checks every link between entities, the Euler-Poincaré formula for each
    /// shell, and that coincidence of vertices within `tolerance` is
    /// transitive. Reports the first fault found.
    ///
    /// Does not check curves, p-curves or surfaces, or which way a loop winds:
    /// the Euler operators keep a body sound in this sense at every step, but
    /// a body part-built with them has no winding to check yet. For a finished
    /// body, use [`validate`](Self::validate).
    pub fn validate_structure(&self, tolerance: Tolerance) -> Result<(), ValidationError> {
        // In this order because each check relies on those before it.
        self.check_handles()?;
        self.check_owners()?;
        self.check_loops()?;
        self.check_edges()?;
        self.check_euler_poincare()?;
        self.check_fans()?;
        self.check_shells_connected()?;
        self.check_finite()?;
        self.check_coincidence(tolerance)
    }

    fn check_handles(&self) -> Result<(), ValidationError> {
        for (handle, vertex) in self.vertices.iter() {
            if let Some(outgoing) = vertex.outgoing {
                follow(&self.halfedges, outgoing, Entity::Vertex(handle))?;
            }
        }
        for (handle, halfedge) in self.halfedges.iter() {
            let holder = Entity::HalfEdge(handle);
            follow(&self.vertices, halfedge.origin, holder)?;
            for other in [halfedge.twin, halfedge.next, halfedge.prev] {
                follow(&self.halfedges, other, holder)?;
            }
            follow(&self.edges, halfedge.edge, holder)?;
            if let Some(bound) = halfedge.parent_loop() {
                follow(&self.loops, bound, holder)?;
            }
        }
        for (handle, edge) in self.edges.iter() {
            follow(&self.halfedges, edge.halfedge, Entity::Edge(handle))?;
        }
        for (handle, bound) in self.loops.iter() {
            let holder = Entity::Loop(handle);
            follow(&self.faces, bound.face, holder)?;
            match bound.boundary {
                LoopBoundary::Vertex(vertex) => {
                    follow(&self.vertices, vertex, holder)?;
                }
                LoopBoundary::HalfEdges(first) => {
                    follow(&self.halfedges, first, holder)?;
                }
            }
        }
        for (handle, face) in self.faces.iter() {
            let holder = Entity::Face(handle);
            follow(&self.shells, face.shell, holder)?;
            for bound in loops_of(face) {
                follow(&self.loops, bound, holder)?;
            }
        }
        for (handle, shell) in self.shells.iter() {
            for &face in &shell.faces {
                follow(&self.faces, face, Entity::Shell(handle))?;
            }
        }
        Ok(())
    }

    fn check_owners(&self) -> Result<(), ValidationError> {
        let mut faces = HashSet::new();
        for (handle, shell) in self.shells.iter() {
            for &listed in &shell.faces {
                let entity = Entity::Face(listed);
                let owner = follow(&self.faces, listed, entity)?.shell;
                let once = faces.insert(listed);
                require(owner == handle && once, Fault::OwnerMismatch, entity)?;
            }
        }
        let mut loops = HashSet::new();
        for (handle, face) in self.faces.iter() {
            let listed = faces.contains(&handle);
            require(listed, Fault::OwnerMismatch, Entity::Face(handle))?;
            for listed in loops_of(face) {
                let entity = Entity::Loop(listed);
                let owner = follow(&self.loops, listed, entity)?.face;
                let once = loops.insert(listed);
                require(owner == handle && once, Fault::OwnerMismatch, entity)?;
            }
        }
        for (handle, _) in self.loops.iter() {
            let listed = loops.contains(&handle);
            require(listed, Fault::OwnerMismatch, Entity::Loop(handle))?;
        }
        Ok(())
    }

    /// That every halfedge is in the cycle of its loop, and every vertex
    /// without edges is the boundary of one loop.
    fn check_loops(&self) -> Result<(), ValidationError> {
        let mut visited = HashSet::new();
        let mut lone = HashSet::new();
        for (handle, bound) in self.loops.iter() {
            match bound.boundary {
                LoopBoundary::Vertex(vertex) => {
                    let once = lone.insert(vertex);
                    require(once, Fault::VertexMismatch, Entity::Vertex(vertex))?;
                }
                LoopBoundary::HalfEdges(first) => {
                    let mut at = first;
                    loop {
                        let entity = Entity::HalfEdge(at);
                        let halfedge = follow(&self.halfedges, at, entity)?;
                        // Also ends a walk that never returns to `first`.
                        let once = visited.insert(at);
                        let here = halfedge.parent_loop() == Some(handle);
                        require(here && once, Fault::LoopNotClosed, entity)?;
                        at = halfedge.next;
                        if at == first {
                            break;
                        }
                    }
                }
            }
        }
        for (handle, halfedge) in self.halfedges.iter() {
            let entity = Entity::HalfEdge(handle);
            let next = follow(&self.halfedges, halfedge.next, entity)?;
            let closed = visited.contains(&handle) && next.prev == handle;
            require(closed, Fault::LoopNotClosed, entity)?;
        }
        for (handle, vertex) in self.vertices.iter() {
            let matches = vertex.outgoing.is_none() == lone.contains(&handle);
            require(matches, Fault::VertexMismatch, Entity::Vertex(handle))?;
        }
        Ok(())
    }

    fn check_edges(&self) -> Result<(), ValidationError> {
        for (handle, halfedge) in self.halfedges.iter() {
            let entity = Entity::HalfEdge(handle);
            let twin = follow(&self.halfedges, halfedge.twin, entity)?;
            let reciprocal = twin.twin == handle && halfedge.twin != handle;
            require(reciprocal, Fault::TwinNotReciprocal, entity)?;

            let edge = follow(&self.edges, halfedge.edge, entity)?;
            let paired = twin.edge == halfedge.edge
                && (edge.halfedge == handle || edge.halfedge == halfedge.twin);
            require(paired, Fault::EdgeMismatch, entity)?;

            let next = follow(&self.halfedges, halfedge.next, entity)?;
            let opposite = next.origin == twin.origin;
            require(opposite, Fault::InconsistentWinding, entity)?;

            let origin = follow(&self.vertices, halfedge.origin, entity)?;
            let has_edges = origin.outgoing.is_some();
            let origin = Entity::Vertex(halfedge.origin);
            require(has_edges, Fault::VertexMismatch, origin)?;
        }
        for (handle, edge) in self.edges.iter() {
            let entity = Entity::Edge(handle);
            let halfedge = follow(&self.halfedges, edge.halfedge, entity)?;
            require(halfedge.edge == handle, Fault::EdgeMismatch, entity)?;
        }
        for (handle, vertex) in self.vertices.iter() {
            if let Some(outgoing) = vertex.outgoing {
                let entity = Entity::Vertex(handle);
                let origin = follow(&self.halfedges, outgoing, entity)?.origin;
                require(origin == handle, Fault::VertexMismatch, entity)?;
            }
        }
        Ok(())
    }

    /// `V - E + F - (L - F) - 2(S - G) = 0` for each shell, where the number
    /// of handles `G` is not stored and may be any whole number from 0.
    fn check_euler_poincare(&self) -> Result<(), ValidationError> {
        for (handle, shell) in self.shells.iter() {
            let entity = Entity::Shell(handle);
            let (mut loops, mut halfedges) = (0, 0);
            let mut vertices = HashSet::new();
            for &face in &shell.faces {
                for bound in loops_of(follow(&self.faces, face, entity)?) {
                    loops += 1;
                    if let LoopBoundary::Vertex(vertex) =
                        follow(&self.loops, bound, entity)?.boundary
                    {
                        vertices.insert(vertex);
                    }
                    for halfedge in self.cycle(bound)? {
                        halfedges += 1;
                        vertices.insert(follow(&self.halfedges, halfedge, entity)?.origin);
                    }
                }
            }
            // Twice V + 2F and twice E + L + 2, which keeps everything whole
            // and positive. The first is smaller by 4G.
            let gained = 2 * vertices.len() + 4 * shell.faces.len();
            let lost = halfedges + 2 * loops + 4;
            let holds = gained <= lost && (lost - gained) % 4 == 0;
            require(holds, Fault::EulerPoincare, entity)?;
        }
        Ok(())
    }

    fn check_fans(&self) -> Result<(), ValidationError> {
        let mut starting_at = HashMap::new();
        for (_, halfedge) in self.halfedges.iter() {
            *starting_at.entry(halfedge.origin).or_insert(0) += 1;
        }
        for (handle, vertex) in self.vertices.iter() {
            let Some(first) = vertex.outgoing else {
                continue;
            };
            let entity = Entity::Vertex(handle);
            let (mut at, mut fan) = (first, 0);
            loop {
                fan += 1;
                let twin = follow(&self.halfedges, at, entity)?.twin;
                at = follow(&self.halfedges, twin, entity)?.next;
                if at == first {
                    break;
                }
            }
            let single = starting_at.get(&handle) == Some(&fan);
            require(single, Fault::NonManifoldVertex, entity)?;
        }
        Ok(())
    }

    fn check_shells_connected(&self) -> Result<(), ValidationError> {
        for (handle, shell) in self.shells.iter() {
            let entity = Entity::Shell(handle);
            let mut pending: Vec<_> = shell.faces.first().copied().into_iter().collect();
            let mut reached: HashSet<_> = pending.iter().copied().collect();
            while let Some(face) = pending.pop() {
                let face = follow(&self.faces, face, entity)?;
                require(face.shell == handle, Fault::ShellNotConnected, entity)?;
                for bound in loops_of(face) {
                    for halfedge in self.cycle(bound)? {
                        let twin = follow(&self.halfedges, halfedge, entity)?.twin;
                        let twin = follow(&self.halfedges, twin, entity)?;
                        // No face is across an open edge.
                        let Some(across) = twin.parent_loop() else {
                            continue;
                        };
                        let across = follow(&self.loops, across, entity)?.face;
                        if reached.insert(across) {
                            pending.push(across);
                        }
                    }
                }
            }
            let connected = !reached.is_empty() && reached.len() == shell.faces.len();
            require(connected, Fault::ShellNotConnected, entity)?;
        }
        Ok(())
    }

    fn check_finite(&self) -> Result<(), ValidationError> {
        for (handle, vertex) in self.vertices.iter() {
            let entity = Entity::Vertex(handle);
            require(
                vertex.position.is_finite(),
                Fault::NonFinitePosition,
                entity,
            )?;
        }
        Ok(())
    }

    /// That every vertex's coincident neighbours are coincident with each
    /// other; the first vertex in storage order where they are not is the
    /// fault.
    ///
    /// Vertices at the same position have the same neighbours, so only the
    /// first at each position is checked. Call a position *simplicial* when its
    /// coincident neighbours are all coincident with each other. Once `s` is
    /// found simplicial, a neighbour `c` of `s` is simplicial exactly when it
    /// has as many neighbours as `s`: `c` is coincident with all of `s`'s
    /// neighbourhood, so its own includes it, and if `c` is simplicial its
    /// neighbourhood, which includes `s`, is inside `s`'s. So only positions no
    /// simplicial position has covered are checked pair by pair. Those are
    /// pairwise at least the tolerance apart, so no point is within the
    /// tolerance of more than 27 of them (disjoint balls of half the tolerance
    /// inside one of one and a half), and the pairwise checks cost at most 27
    /// times the coincident pairs, plus one for the position at fault. Every
    /// decision is still `coincides_with`.
    fn check_coincidence(&self, tolerance: Tolerance) -> Result<(), ValidationError> {
        let mut positions = HashSet::new();
        let (handles, points): (Vec<_>, Vec<_>) = self
            .vertices
            .iter()
            .filter(|(_, v)| positions.insert(position_key(v.position)))
            .map(|(h, v)| (h, v.position))
            .unzip();
        let grid = Grid::new(&points, tolerance.linear());
        let coincident = |a: usize, b: usize| points[a].coincides_with(points[b], tolerance);
        // For a position next to a simplicial one, how many neighbours that
        // one has.
        let mut covered: Vec<Option<usize>> = vec![None; points.len()];
        let mut near = Vec::new();
        for (middle, &point) in points.iter().enumerate() {
            near.clear();
            grid.visit_near(point, |b| {
                if b != middle && coincident(middle, b) {
                    near.push(b);
                }
            });
            let simplicial = match covered[middle] {
                Some(count) => near.len() == count,
                None => near
                    .iter()
                    .enumerate()
                    .all(|(i, &a)| near[i + 1..].iter().all(|&b| coincident(a, b))),
            };
            let entity = Entity::Vertex(handles[middle]);
            require(simplicial, Fault::CoincidenceNotTransitive, entity)?;
            if covered[middle].is_none() {
                for &b in &near {
                    covered[b] = Some(near.len());
                }
            }
        }
        Ok(())
    }

    /// That each loop winds the way its face's sense says.
    fn check_winding(&self) -> Result<(), ValidationError> {
        for (_, face) in self.faces.iter() {
            for (index, bound) in loops_of(face).enumerate() {
                let Some(found) = self.winding(bound)? else {
                    continue;
                };
                // The first loop yielded is the outer one. An outer loop
                // winds anticlockwise when the sense is true, a hole the
                // other way, and a false sense swaps both.
                let anticlockwise = (index == 0) == face.same_sense;
                let entity = Entity::Loop(bound);
                let wanted = if anticlockwise {
                    Winding::CounterClockwise
                } else {
                    Winding::Clockwise
                };
                require(found == wanted, Fault::WrongLoopWinding, entity)?;
            }
        }
        Ok(())
    }

    /// Which way a loop winds in (u, v), or `None` for a loop this cannot
    /// decide, which is for the caller to skip. See
    /// [`validate`](Self::validate).
    fn winding(&self, bound: Handle<Loop>) -> Result<Option<Winding>, ValidationError> {
        let entity = Entity::Loop(bound);
        let steps = self.walk(bound)?;
        match Row::of(&steps) {
            Row::Skipped => Ok(None),
            // The area decides, when it is larger than its bound.
            Row::Mixed => area_of(&steps).winding().map(Some).ok_or(ValidationError {
                fault: Fault::LoopTooThin,
                entity,
            }),
            Row::OneEdge => {
                let step = &steps[0];
                let any = step.pcurve.as_any();
                // A closed edge on a circle or an ellipse: it winds as the
                // curve turns, which a halfedge against the edge reverses.
                if let Some(circle) = any.downcast_ref::<Circle2>() {
                    return Ok(Some(along(circle.winding(), step.along)));
                }
                let Some(ellipse) = any.downcast_ref::<Ellipse2>() else {
                    return Ok(None);
                };
                // The ellipse turns from `start` towards `quarter`.
                let (first, quarter) = (ellipse.start(), ellipse.quarter());
                let turn = match orient2d([0.0, 0.0], [first.u, first.v], [quarter.u, quarter.v]) {
                    Some(Sign::Positive) => Winding::CounterClockwise,
                    Some(Sign::Negative) => Winding::Clockwise,
                    // Not from an accepted `Ellipse2`.
                    _ => {
                        return Err(ValidationError {
                            fault: Fault::DegenerateLoop,
                            entity,
                        });
                    }
                };
                Ok(Some(along(turn, step.along)))
            }
            Row::Straight => straight_winding(&steps, entity).map(Some),
        }
    }

    /// The signed (u, v) area of a loop, anticlockwise positive, with a bound
    /// on its rounding; `None` for a loop that has no area to speak of: the
    /// lone vertex of a loop with no edges, and a loop with a p-curve that is
    /// not a [`Line2`](geometry::Line2), a [`Circle2`], an [`Ellipse2`] or a
    /// [`NurbsCurve2`], including one that has no record. Other loops get an
    /// area, even those [`validate`](Self::validate) judges by an exact rule
    /// instead.
    ///
    /// The area is that of the polygon through the evaluated ends of every
    /// halfedge, `[s1, e1, ..., sn, en]` in the order the loop runs from its
    /// stored first halfedge, plus, for each arc or spline, the area between
    /// it and its chord (its `chord_area`, negated for a halfedge that runs
    /// against its edge), added one at a time in that order. A spline whose
    /// chord area fails adds an area with an infinite bound, so the loop's
    /// area refuses to say which way it winds. Straight p-curves add
    /// nothing, so the area of a loop of lines is the polygon's alone. The
    /// bound covers the rounding of that arithmetic given the evaluated ends
    /// and the p-curves' stored parameters; it does not cover the error of
    /// [`evaluate`](geometry::Curve2::evaluate) itself.
    ///
    /// Fails with the walk's faults, the first in cycle order, as
    /// [`validate`](Self::validate) does: [`Fault::DanglingHandle`] for a
    /// missing loop, halfedge or edge, [`Fault::LoopNotClosed`] for a halfedge
    /// with no p-curve, and [`Fault::NonFinitePosition`] where a halfedge's
    /// start or end cannot be evaluated. Reading the area does not judge it:
    /// whether it is large enough to say which way the loop winds is for
    /// [`SignedArea::winding`].
    ///
    /// Near the ends of the `f64` range the arithmetic can overflow, and the
    /// value or the bound is then NaN or infinite, which `winding` refuses,
    /// so `validate` fails the loop with [`Fault::LoopTooThin`]. The polygon
    /// is measured from the loop's first corner, so a loop and the same loop
    /// run the other way can overflow differently there: one may be judged
    /// and the other refused, but neither is judged the wrong way.
    pub fn loop_area(&self, bound: Handle<Loop>) -> Result<Option<SignedArea>, ValidationError> {
        let steps = self.walk(bound)?;
        if matches!(Row::of(&steps), Row::Skipped) {
            return Ok(None);
        }
        Ok(Some(area_of(&steps)))
    }

    /// Every halfedge of a loop in the order the loop runs from its stored
    /// first halfedge, with where each starts and ends in (u, v): the one
    /// walk behind both [`winding`](Self::winding) and
    /// [`loop_area`](Self::loop_area). None for a lone vertex.
    ///
    /// The whole cycle is gathered first, so a missing halfedge anywhere in it
    /// is a fault at the loop before any halfedge is looked at. Then, for the
    /// halfedges in order, the first fault: a missing halfedge or edge
    /// ([`Fault::DanglingHandle`]), no p-curve ([`Fault::LoopNotClosed`]), a
    /// start that cannot be evaluated, and then an end that cannot
    /// ([`Fault::NonFinitePosition`]).
    fn walk(&self, bound: Handle<Loop>) -> Result<Vec<Step<'_>>, ValidationError> {
        let cycle = self.cycle(bound)?;
        let mut steps = Vec::with_capacity(cycle.len());
        for &handle in &cycle {
            let entity = Entity::HalfEdge(handle);
            let halfedge = follow(&self.halfedges, handle, entity)?;
            let edge = follow(&self.edges, halfedge.edge, entity)?;
            let pcurve = halfedge.pcurve().ok_or(ValidationError {
                fault: Fault::LoopNotClosed,
                entity,
            })?;
            // The p-curve has the edge's parameter, so a halfedge running
            // against the edge starts at the end of its domain.
            let along = edge.halfedge == handle;
            let domain = pcurve.domain();
            let (first, last) = if along {
                (domain.start(), domain.end())
            } else {
                (domain.end(), domain.start())
            };
            let cannot = |_| ValidationError {
                fault: Fault::NonFinitePosition,
                entity,
            };
            let start = pcurve.evaluate(first).map_err(cannot)?;
            let end = pcurve.evaluate(last).map_err(cannot)?;
            steps.push(Step {
                pcurve,
                along,
                start,
                end,
            });
        }
        Ok(steps)
    }

    /// The halfedges of a loop that is known to close; none for a lone vertex.
    fn cycle(&self, bound: Handle<Loop>) -> Result<Vec<Handle<HalfEdge>>, ValidationError> {
        let entity = Entity::Loop(bound);
        let mut cycle = Vec::new();
        if let LoopBoundary::HalfEdges(first) = follow(&self.loops, bound, entity)?.boundary {
            let mut at = first;
            loop {
                cycle.push(at);
                at = follow(&self.halfedges, at, entity)?.next;
                if at == first {
                    break;
                }
            }
        }
        Ok(cycle)
    }
}

/// One halfedge of a loop that has been walked.
struct Step<'a> {
    pcurve: &'a (dyn Curve2 + Send + Sync),
    /// Whether the halfedge runs along its edge, and so with its p-curve.
    along: bool,
    /// Where the halfedge starts and ends in (u, v).
    start: Point2,
    end: Point2,
}

/// How [`Body::validate`] judges a walked loop.
enum Row {
    /// A lone vertex, or a p-curve of a kind with no rule: not judged.
    Skipped,
    /// Only `Line2`s: the exact rule on the corners.
    Straight,
    /// One `Circle2` or `Ellipse2` closing on itself: the way it turns.
    OneEdge,
    /// Several p-curves of which some are arcs or splines, or one spline that
    /// closes on itself: judged by the signed area.
    Mixed,
}

impl Row {
    fn of(steps: &[Step<'_>]) -> Self {
        if steps.is_empty() {
            return Self::Skipped;
        }
        let (mut lines, mut arcs, mut splines) = (0, 0, 0);
        for step in steps {
            let any = step.pcurve.as_any();
            if any.is::<Line2>() {
                lines += 1;
            } else if any.is::<Circle2>() || any.is::<Ellipse2>() {
                arcs += 1;
            } else if any.is::<NurbsCurve2>() {
                splines += 1;
            } else {
                return Self::Skipped;
            }
        }
        match (lines, arcs, splines) {
            (_, 0, 0) => Self::Straight,
            (0, 1, 0) => Self::OneEdge,
            _ => Self::Mixed,
        }
    }
}

/// The area of a walked loop: see [`Body::loop_area`].
fn area_of(steps: &[Step<'_>]) -> SignedArea {
    let corners: Vec<Point2> = steps.iter().flat_map(|s| [s.start, s.end]).collect();
    let mut area = SignedArea::polygon(&corners);
    for step in steps {
        let any = step.pcurve.as_any();
        let chord = if let Some(circle) = any.downcast_ref::<Circle2>() {
            circle.chord_area()
        } else if let Some(ellipse) = any.downcast_ref::<Ellipse2>() {
            ellipse.chord_area()
        } else if let Some(spline) = any.downcast_ref::<NurbsCurve2>() {
            // A spline whose area cannot be had, for overflow or weights too
            // far apart, adds an area that refuses: it is never misjudged.
            spline
                .chord_area()
                .unwrap_or(SignedArea::new(f64::NAN, f64::INFINITY))
        } else {
            continue;
        };
        area = area.plus(if step.along { chord } else { chord.reversed() });
    }
    area
}

/// The winding of a loop of straight p-curves, exactly, from where each
/// halfedge starts.
///
/// For a simple polygon, the corner with the lowest v, and of those the lowest
/// u, is on the convex hull, so the polygon turns there the way it winds as a
/// whole. Both neighbours are strictly later in this order, so they lie in one
/// open half-plane from the corner: the turn is straight only if they lie on
/// one ray, and then the polygon doubles back on itself, and has no winding.
/// Repeated corners from zero-length edges are skipped. The rule needs a
/// simple polygon; nothing yet checks that p-curves do not cross. The sign of
/// the single determinant `orient2d` is exact, where the sign of the
/// polygon's area summed in `f64` is not: the sum rounds, and a thin sliver is
/// lost in it.
fn straight_winding(steps: &[Step<'_>], entity: Entity) -> Result<Winding, ValidationError> {
    let corners: Vec<[f64; 2]> = steps.iter().map(|s| [s.start.u, s.start.v]).collect();
    let n = corners.len();
    // `+ 0.0` turns -0.0 into 0.0: `total_cmp` sorts -0.0 below 0.0, which
    // could pick a collinear corner at the same height.
    let key = |x: f64| x + 0.0;
    let lowest = (0..n)
        .min_by(|&i, &j| {
            let (a, b) = (corners[i], corners[j]);
            key(a[1])
                .total_cmp(&key(b[1]))
                .then(key(a[0]).total_cmp(&key(b[0])))
        })
        .unwrap_or(0);
    let corner = corners[lowest];
    let different = |step: &dyn Fn(usize) -> usize| {
        (1..n)
            .map(|k| corners[step(k)])
            .find(|&other| other != corner)
    };
    let next = different(&|k| (lowest + k) % n);
    let previous = different(&|k| (lowest + n - k) % n);
    let degenerate = ValidationError {
        fault: Fault::DegenerateLoop,
        entity,
    };
    // No other corner: all the same point, so there is nothing to wind.
    let (Some(previous), Some(next)) = (previous, next) else {
        return Err(degenerate);
    };
    match orient2d(previous, corner, next) {
        Some(Sign::Positive) => Ok(Winding::CounterClockwise),
        Some(Sign::Negative) => Ok(Winding::Clockwise),
        Some(Sign::Zero) => Err(degenerate),
        // A NaN or infinite coordinate; `evaluate` refuses those, but not
        // every p-curve might.
        None => Err(ValidationError {
            fault: Fault::NonFinitePosition,
            entity,
        }),
    }
}

fn loops_of(face: &Face) -> impl Iterator<Item = Handle<Loop>> {
    [face.outer].into_iter().chain(face.inner.iter().copied())
}

/// The entity `handle` refers to, or a fault at `holder`.
fn follow<T>(
    entities: &Entities<T>,
    handle: Handle<T>,
    holder: Entity,
) -> Result<&T, ValidationError> {
    entities.get(handle).map_err(|_| ValidationError {
        fault: Fault::DanglingHandle,
        entity: holder,
    })
}

fn require(holds: bool, fault: Fault, entity: Entity) -> Result<(), ValidationError> {
    if holds {
        Ok(())
    } else {
        Err(ValidationError { fault, entity })
    }
}

/// A position's coordinates, with `-0.0` taken as `0.0`: equal keys for equal
/// positions.
fn position_key(p: geometry::Point3) -> [u64; 3] {
    let bits = |c: f64| if c == 0.0 { 0 } else { c.to_bits() };
    [bits(p.x), bits(p.y), bits(p.z)]
}

/// Points in cells of a grid `2 * linear` wide, to find those that could be
/// closer than `linear` to a point: those in the same or neighbouring cells.
///
/// Two points closer than `linear` are at most one cell apart on each axis.
/// Where a coordinate is under `2^52 * linear`, dividing it by the cell width
/// is off by at most a quarter cell, so the cells of two such points differ by
/// under one. Beyond that, neighbouring coordinates are at least `linear`
/// apart, so close points share a coordinate and so a cell. Cells are keyed by
/// the bits of the floored quotient, so no cast can saturate and merge them.
struct Grid {
    width: f64,
    cells: HashMap<[u64; 3], Vec<usize>>,
}

impl Grid {
    fn new(points: &[geometry::Point3], linear: f64) -> Self {
        let mut grid = Self {
            width: 2.0 * linear,
            cells: HashMap::new(),
        };
        for (i, &p) in points.iter().enumerate() {
            let key = Self::key(grid.cell(p));
            grid.cells.entry(key).or_default().push(i);
        }
        grid
    }

    fn cell(&self, p: geometry::Point3) -> [f64; 3] {
        let index = |c: f64| {
            let q = (c / self.width).floor();
            // -0.0 and 0.0 are one cell.
            if q == 0.0 { 0.0 } else { q }
        };
        [index(p.x), index(p.y), index(p.z)]
    }

    fn key(cell: [f64; 3]) -> [u64; 3] {
        cell.map(f64::to_bits)
    }

    /// Calls `visit` with every point in `p`'s cell or a neighbouring one,
    /// once each.
    fn visit_near(&self, p: geometry::Point3, mut visit: impl FnMut(usize)) {
        let centre = self.cell(p);
        let mut seen = Vec::with_capacity(27);
        for dx in [-1.0, 0.0, 1.0] {
            for dy in [-1.0, 0.0, 1.0] {
                for dz in [-1.0, 0.0, 1.0] {
                    // Far out, q + 1 can round to q; visit each cell once.
                    let near = Self::key([centre[0] + dx, centre[1] + dy, centre[2] + dz]);
                    if seen.contains(&near) {
                        continue;
                    }
                    seen.push(near);
                    self.cells
                        .get(&near)
                        .into_iter()
                        .flatten()
                        .for_each(|&b| visit(b));
                }
            }
        }
    }
}

/// The way a loop winds, given the way its one edge turns and whether the
/// halfedge runs along the edge.
fn along(turn: Winding, forward: bool) -> Winding {
    match (turn, forward) {
        (Winding::CounterClockwise, true) | (Winding::Clockwise, false) => {
            Winding::CounterClockwise
        }
        _ => Winding::Clockwise,
    }
}

/// Every pair of `points`, `(a, b)` with `a < b`, that the grid finds could be
/// closer than `linear`.
#[cfg(test)]
fn candidate_pairs(points: &[geometry::Point3], linear: f64) -> Vec<(usize, usize)> {
    let grid = Grid::new(points, linear);
    let mut pairs = Vec::new();
    for (a, &p) in points.iter().enumerate() {
        grid.visit_near(p, |b| {
            if b > a {
                pairs.push((a, b));
            }
        });
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::HalfEdgeSide;
    use crate::euler::tests::{plane, segment};
    use crate::{Corner, IdSource};
    use geometry::Point3;

    /// Every pair closer than `linear`, found by comparing every pair.
    fn all_close_pairs(points: &[Point3], linear: f64) -> HashSet<(usize, usize)> {
        let mut pairs = HashSet::new();
        for a in 0..points.len() {
            for b in a + 1..points.len() {
                if (points[a] - points[b]).length() < linear {
                    pairs.insert((a, b));
                }
            }
        }
        pairs
    }

    // Points spaced a little under and over the tolerance, round cell
    // boundaries and far from the origin: the candidates must include every
    // close pair.
    #[test]
    fn candidates_include_every_close_pair() {
        let linear = 1e-5;
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for centre in [0.0, 2e-5, -1e-5, 1e3, 1e6, 4.4e10, 1e12] {
            let points: Vec<_> = (0..400)
                .map(|_| {
                    let mut c = || centre + (next() - 0.5) * 8e-5;
                    Point3::new(c(), c(), c())
                })
                .collect();
            let candidates: HashSet<_> = candidate_pairs(&points, linear).into_iter().collect();
            for pair in all_close_pairs(&points, linear) {
                assert!(candidates.contains(&pair), "{centre}: {pair:?}");
            }
        }
    }

    // A plane of vertices sharing one x used to be compared pair by pair.
    #[test]
    fn candidates_grow_with_the_vertices_not_their_square() {
        let points: Vec<_> = (0..10_000)
            .map(|i| Point3::new(0.0, f64::from(i), f64::from(i % 7) * 1000.0))
            .collect();
        assert!(candidate_pairs(&points, 1e-5).is_empty());
        let stacked: Vec<_> = (0..1000)
            .map(|i| Point3::new(0.0, 0.0, f64::from(i) * 3e-5))
            .collect();
        // Each is a candidate only with its near neighbours.
        assert!(candidate_pairs(&stacked, 1e-5).len() < 2 * stacked.len());
    }

    /// Two faces between A and B, joined along both edges, and a lone vertex C
    /// as a hole in the first. All in one shell.
    struct Parts {
        /// The cycle round the first face is `ab`, `ba`.
        ab: Handle<HalfEdge>,
        ba: Handle<HalfEdge>,
        a: Handle<Vertex>,
        c: Handle<Vertex>,
        outer: Handle<Loop>,
        hole: Handle<Loop>,
        other_loop: Handle<Loop>,
        face: Handle<Face>,
        other_face: Handle<Face>,
        shell: Handle<Shell>,
    }

    fn point(x: f64) -> Point3 {
        Point3::new(x, 0.0, 0.0)
    }

    fn twin(body: &Body, halfedge: Handle<HalfEdge>) -> Handle<HalfEdge> {
        body.halfedges.get(halfedge).unwrap().twin
    }

    fn two_faces(body: &mut Body) -> Parts {
        let outer = body.make_vertex_face_shell(point(0.0), plane()).unwrap();
        let ab = body
            .make_edge_vertex(Corner::LoneVertex(outer), point(1.0), segment())
            .unwrap();
        let (from, to) = (Corner::Before(ab), Corner::Before(twin(body, ab)));
        let made = body.make_edge_face(from, to, segment(), None).unwrap();
        let spur = body.make_edge_vertex(Corner::Before(ab), point(2.0), segment());
        let spur = spur.unwrap();
        let c = body.halfedges.get(twin(body, spur)).unwrap().origin;
        let hole = body.kill_edge_make_hole(spur).unwrap();
        let other_loop = body.halfedges.get(made).unwrap().parent_loop().unwrap();
        let face = body.loops.get(outer).unwrap().face;
        Parts {
            ab,
            ba: twin(body, made),
            a: body.halfedges.get(ab).unwrap().origin,
            c,
            outer,
            hole,
            other_loop,
            face,
            other_face: body.loops.get(other_loop).unwrap().face,
            shell: body.faces.get(face).unwrap().shell,
        }
    }

    /// The fault in a body after `damage`, having checked that it had none.
    fn fault_after(damage: impl FnOnce(&mut Body, &Parts)) -> Option<ValidationError> {
        let mut body = Body::new(IdSource::new());
        let parts = two_faces(&mut body);
        assert_eq!(body.validate_structure(Tolerance::default()), Ok(()));
        damage(&mut body, &parts);
        body.validate_structure(Tolerance::default()).err()
    }

    #[test]
    fn a_non_finite_position_is_a_fault_at_its_vertex() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for axis in 0..3 {
                let mut vertex = None;
                let found = fault_after(|body, p| {
                    vertex = Some(p.a);
                    let at = &mut body.vertices.get_mut(p.a).unwrap().position;
                    match axis {
                        0 => at.x = value,
                        1 => at.y = value,
                        _ => at.z = value,
                    }
                });
                let entity = Entity::Vertex(vertex.unwrap());
                let expected = ValidationError {
                    fault: Fault::NonFinitePosition,
                    entity,
                };
                assert_eq!(found, Some(expected), "{value} {axis}");
            }
        }
    }

    #[test]
    fn a_huge_finite_position_is_not_a_fault() {
        let found = fault_after(|body, p| {
            body.vertices.get_mut(p.c).unwrap().position = Point3::new(1e300, -1e300, f64::MAX);
        });
        assert_eq!(found, None);
    }

    #[test]
    fn every_dangling_handle_is_found_at_its_holder() {
        type Damage = fn(&mut Body, &Parts, &Parts) -> Entity;
        fn halfedge<'a>(body: &'a mut Body, parts: &Parts) -> (&'a mut HalfEdge, Entity) {
            let halfedge = body.halfedges.get_mut(parts.ab).unwrap();
            (halfedge, Entity::HalfEdge(parts.ab))
        }
        let damages: [Damage; 14] = [
            |body, p, gone| {
                body.vertices.get_mut(p.a).unwrap().outgoing = Some(gone.ab);
                Entity::Vertex(p.a)
            },
            |body, p, gone| {
                let (h, entity) = halfedge(body, p);
                h.origin = gone.a;
                entity
            },
            |body, p, gone| {
                let (h, entity) = halfedge(body, p);
                h.twin = gone.ab;
                entity
            },
            |body, p, gone| {
                let (h, entity) = halfedge(body, p);
                h.next = gone.ab;
                entity
            },
            |body, p, gone| {
                let (h, entity) = halfedge(body, p);
                h.prev = gone.ab;
                entity
            },
            |body, p, gone| {
                let (h, entity) = halfedge(body, p);
                h.set_loop(gone.outer).unwrap();
                entity
            },
            |body, p, _| {
                let edge = body.halfedges.get(p.ab).unwrap().edge;
                body.edges.remove(edge).unwrap();
                // Both sides refer to it. The first one stored is reported.
                Entity::HalfEdge(p.ab)
            },
            |body, p, gone| {
                let edge = body.halfedges.get(p.ab).unwrap().edge;
                body.edges.get_mut(edge).unwrap().halfedge = gone.ab;
                Entity::Edge(edge)
            },
            |body, p, gone| {
                body.loops.get_mut(p.outer).unwrap().face = gone.face;
                Entity::Loop(p.outer)
            },
            |body, p, gone| {
                body.loops.get_mut(p.outer).unwrap().boundary = LoopBoundary::HalfEdges(gone.ab);
                Entity::Loop(p.outer)
            },
            |body, p, gone| {
                body.loops.get_mut(p.hole).unwrap().boundary = LoopBoundary::Vertex(gone.c);
                Entity::Loop(p.hole)
            },
            |body, p, gone| {
                body.faces.get_mut(p.face).unwrap().shell = gone.shell;
                Entity::Face(p.face)
            },
            |body, p, gone| {
                body.faces.get_mut(p.face).unwrap().inner.push(gone.hole);
                Entity::Face(p.face)
            },
            |body, p, gone| {
                body.shells.get_mut(p.shell).unwrap().faces.push(gone.face);
                Entity::Shell(p.shell)
            },
        ];
        for (i, damage) in damages.into_iter().enumerate() {
            let mut entity = None;
            let error = fault_after(|body, parts| {
                // A second copy, all of whose handles are then stale.
                let gone = two_faces(body);
                let halfedges: Vec<_> = body.halfedges.iter().map(|(h, _)| h).collect();
                for h in &halfedges[4..] {
                    let edge = body.halfedges.remove(*h).unwrap().edge;
                    // Removed along with the first of its halfedges.
                    let _ = body.edges.remove(edge);
                }
                let vertices: Vec<_> = body.vertices.iter().map(|(h, _)| h).collect();
                for v in &vertices[3..] {
                    body.vertices.remove(*v).unwrap();
                }
                for l in [gone.outer, gone.hole, gone.other_loop] {
                    body.loops.remove(l).unwrap();
                }
                for f in [gone.face, gone.other_face] {
                    body.faces.remove(f).unwrap();
                }
                body.shells.remove(gone.shell).unwrap();
                assert_eq!(body.validate_structure(Tolerance::default()), Ok(()));
                entity = Some(damage(body, parts, &gone));
            });
            let error = error.unwrap();
            assert_eq!(error.fault, Fault::DanglingHandle, "{i}");
            assert_eq!(Some(error.entity), entity, "{i}");
        }
    }

    #[test]
    fn links_that_disagree_are_found() {
        type Damage = fn(&mut Body, &Parts);
        let damages: [(Fault, Damage); 21] = [
            (Fault::OwnerMismatch, |body, p| {
                body.shells.get_mut(p.shell).unwrap().faces.push(p.face);
            }),
            (Fault::OwnerMismatch, |body, p| {
                body.shells.get_mut(p.shell).unwrap().faces.pop();
            }),
            (Fault::OwnerMismatch, |body, p| {
                let faces = Vec::new();
                let empty = body.shells.insert(Shell { faces }).unwrap();
                body.faces.get_mut(p.face).unwrap().shell = empty;
            }),
            (Fault::OwnerMismatch, |body, p| {
                body.faces.get_mut(p.face).unwrap().inner.push(p.hole);
            }),
            (Fault::OwnerMismatch, |body, p| {
                body.faces.get_mut(p.face).unwrap().inner.clear();
            }),
            (Fault::OwnerMismatch, |body, p| {
                body.loops.get_mut(p.hole).unwrap().face = p.other_face;
            }),
            // Never gets back to where it started.
            (Fault::LoopNotClosed, |body, p| {
                body.halfedges.get_mut(p.ba).unwrap().next = p.ba;
            }),
            // Skips a halfedge.
            (Fault::LoopNotClosed, |body, p| {
                body.halfedges.get_mut(p.ab).unwrap().next = p.ab;
            }),
            (Fault::LoopNotClosed, |body, p| {
                body.halfedges.get_mut(p.ab).unwrap().prev = p.ab;
            }),
            (Fault::LoopNotClosed, |body, p| {
                let halfedge = body.halfedges.get_mut(p.ab).unwrap();
                halfedge.set_loop(p.other_loop).unwrap();
            }),
            (Fault::TwinNotReciprocal, |body, p| {
                body.halfedges.get_mut(p.ab).unwrap().twin = p.ba;
            }),
            (Fault::TwinNotReciprocal, |body, p| {
                body.halfedges.get_mut(p.ab).unwrap().twin = p.ab;
            }),
            (Fault::EdgeMismatch, |body, p| {
                let other = body.halfedges.get(p.ba).unwrap().edge;
                body.halfedges.get_mut(p.ab).unwrap().edge = other;
            }),
            // Both pairs of twins on one edge, and nothing on the other.
            (Fault::EdgeMismatch, |body, p| {
                let other = body.halfedges.get(p.ba).unwrap().edge;
                for side in [p.ab, twin(body, p.ab)] {
                    body.halfedges.get_mut(side).unwrap().edge = other;
                }
            }),
            // The same, with the other edge gone.
            (Fault::EdgeMismatch, |body, p| {
                let other = body.halfedges.get(p.ba).unwrap().edge;
                let edge = body.halfedges.get(p.ab).unwrap().edge;
                for side in [p.ab, twin(body, p.ab)] {
                    body.halfedges.get_mut(side).unwrap().edge = other;
                }
                body.edges.remove(edge).unwrap();
            }),
            // Only the side that its edge does not name.
            (Fault::EdgeMismatch, |body, p| {
                let other = body.halfedges.get(p.ba).unwrap().edge;
                let side = twin(body, p.ab);
                body.halfedges.get_mut(side).unwrap().edge = other;
            }),
            // An edge that no halfedge refers to.
            (Fault::EdgeMismatch, |body, p| {
                let (halfedge, curve) = (p.ab, segment().curve);
                body.edges.insert(Edge { halfedge, curve }).unwrap();
            }),
            (Fault::VertexMismatch, |body, p| {
                body.vertices.get_mut(p.a).unwrap().outgoing = Some(p.ba);
            }),
            (Fault::VertexMismatch, |body, p| {
                body.vertices.get_mut(p.a).unwrap().outgoing = None;
            }),
            (Fault::VertexMismatch, |body, p| {
                body.vertices.get_mut(p.c).unwrap().outgoing = Some(p.ab);
            }),
            // A vertex that nothing refers to.
            (Fault::VertexMismatch, |body, _| {
                let (position, outgoing) = (point(9.0), None);
                let vertex = Vertex { position, outgoing };
                body.vertices.insert(vertex).unwrap();
            }),
        ];
        for (i, (fault, damage)) in damages.into_iter().enumerate() {
            let found = fault_after(damage).map(|error| error.fault);
            assert_eq!(found, Some(fault), "{i}");
        }
    }

    // One vertex bounding two loops, and one that both has edges and bounds a
    // loop alone.
    #[test]
    fn lone_vertex_bounds_one_loop_and_has_no_edges() {
        for shared_with_edges in [true, false] {
            let error = fault_after(|body, p| {
                let face = p.other_face;
                let vertex = if shared_with_edges { p.a } else { p.c };
                let boundary = LoopBoundary::Vertex(vertex);
                let extra = body.loops.insert(Loop { face, boundary }).unwrap();
                body.faces.get_mut(face).unwrap().inner.push(extra);
                if shared_with_edges {
                    body.vertices.get_mut(vertex).unwrap().outgoing = None;
                }
            });
            assert_eq!(error.unwrap().fault, Fault::VertexMismatch);
        }
    }

    // Turns one face over: its loop runs the other way round, so each of its
    // edges is used twice in the same direction.
    #[test]
    fn face_wound_against_its_neighbours_is_found() {
        let error = fault_after(|body, p| {
            let a = body.halfedges.get(p.ab).unwrap().origin;
            let b = body.halfedges.get(p.ba).unwrap().origin;
            body.halfedges.get_mut(p.ab).unwrap().origin = b;
            body.halfedges.get_mut(p.ba).unwrap().origin = a;
            for (vertex, outgoing) in [(a, p.ba), (b, p.ab)] {
                body.vertices.get_mut(vertex).unwrap().outgoing = Some(outgoing);
            }
        });
        assert_eq!(error.unwrap().fault, Fault::InconsistentWinding);
    }

    /// Moves every face of `from` into `into`.
    fn merge_shells(body: &mut Body, into: Handle<Shell>, from: Handle<Shell>) {
        for face in body.shells.remove(from).unwrap().faces {
            body.faces.get_mut(face).unwrap().shell = into;
            body.shells.get_mut(into).unwrap().faces.push(face);
        }
    }

    /// Makes the halfedges of `from` start at `into`, so that the two are one.
    fn merge_vertices(body: &mut Body, into: Handle<Vertex>, from: Handle<Vertex>) {
        let all: Vec<_> = body.halfedges.iter().map(|(h, _)| h).collect();
        for halfedge in all {
            let halfedge = body.halfedges.get_mut(halfedge).unwrap();
            if halfedge.origin == from {
                halfedge.origin = into;
            }
        }
        body.vertices.remove(from).unwrap();
    }

    // Each body passes every check of single links.
    #[test]
    fn two_closed_surfaces_in_one_shell_break_the_formula() {
        let error = fault_after(|body, p| {
            let other = two_faces(body);
            merge_shells(body, p.shell, other.shell);
        });
        assert_eq!(error.unwrap().fault, Fault::EulerPoincare);
    }

    // Pinching a surface at one vertex leaves the count odd. At two, it equals
    // that of a torus, so only the fans give it away.
    #[test]
    fn pinched_vertices_are_found() {
        for (pinches, fault) in [(1, Fault::EulerPoincare), (2, Fault::NonManifoldVertex)] {
            let error = fault_after(|body, p| {
                for i in 0..pinches {
                    let spur = body
                        .make_edge_vertex(Corner::Before(p.ab), point(f64::from(3 + i)), segment())
                        .unwrap();
                    let end = body.halfedges.get(twin(body, spur)).unwrap().origin;
                    let b = body.halfedges.get(p.ba).unwrap().origin;
                    merge_vertices(body, b, end);
                }
            });
            assert_eq!(error.unwrap().fault, fault, "{pinches}");
        }
    }

    /// One vertex, two closed edges and one face, whose loop uses each edge
    /// once in each direction.
    fn torus(body: &mut Body, at: Point3) -> Handle<Shell> {
        let outer = body.make_vertex_face_shell(at, plane()).unwrap();
        let corner = Corner::LoneVertex(outer);
        let first = body.make_edge_face(corner, corner, segment(), None);
        let first = first.unwrap();
        let first_back = twin(body, first);
        let corner = Corner::Before(first_back);
        let second = body.make_edge_face(corner, corner, segment(), None);
        let second = second.unwrap();
        for side in [first, second] {
            let bound = body.halfedges.get(side).unwrap().parent_loop().unwrap();
            let face = body.loops.remove(bound).unwrap().face;
            let shell = body.faces.remove(face).unwrap().shell;
            body.shells
                .get_mut(shell)
                .unwrap()
                .faces
                .retain(|&f| f != face);
        }
        let cycle = [first, second, first_back, twin(body, second)];
        for (i, &halfedge) in cycle.iter().enumerate() {
            let halfedge = body.halfedges.get_mut(halfedge).unwrap();
            halfedge.set_loop(outer).unwrap();
            halfedge.next = cycle[(i + 1) % 4];
            halfedge.prev = cycle[(i + 3) % 4];
        }
        let face = body.loops.get(outer).unwrap().face;
        body.faces.get(face).unwrap().shell
    }

    #[test]
    fn shell_with_a_handle_is_valid() {
        let mut body = Body::new(IdSource::new());
        torus(&mut body, point(0.0));
        assert_eq!(body.validate_structure(Tolerance::default()), Ok(()));
    }

    // All of them satisfy the formula.
    #[test]
    fn shell_must_be_one_connected_surface() {
        let disconnected = Fault::ShellNotConnected;
        // A torus adds nothing to the count, so with it the sphere still
        // counts as one sphere.
        let error = fault_after(|body, p| {
            let other = torus(body, point(5.0));
            merge_shells(body, p.shell, other);
        });
        assert_eq!(error.unwrap().fault, disconnected);
        // Two faces that share edges, in different shells.
        let error = fault_after(|body, p| {
            let faces = vec![p.other_face];
            let other = body.shells.insert(Shell { faces }).unwrap();
            body.faces.get_mut(p.other_face).unwrap().shell = other;
            body.shells.get_mut(p.shell).unwrap().faces.pop();
        });
        assert_eq!(error.unwrap().fault, disconnected);
        // The same, with a torus in each making up the number of faces.
        let error = fault_after(|body, p| {
            let faces = vec![p.other_face];
            let other = body.shells.insert(Shell { faces }).unwrap();
            body.faces.get_mut(p.other_face).unwrap().shell = other;
            body.shells.get_mut(p.shell).unwrap().faces.pop();
            for (shell, x) in [(p.shell, 5.0), (other, 6.0)] {
                let torus = torus(body, point(x));
                merge_shells(body, shell, torus);
            }
        });
        assert_eq!(error.unwrap().fault, disconnected);
        let error = fault_after(|body, _| {
            body.shells.insert(Shell { faces: Vec::new() }).unwrap();
        });
        assert_eq!(error.unwrap().fault, disconnected);
    }

    /// The shell of the face whose outer loop is `outer`.
    fn shell_of(body: &Body, outer: Handle<Loop>) -> Handle<Shell> {
        let face = body.loops.get(outer).unwrap().face;
        body.faces.get(face).unwrap().shell
    }

    // Two single-vertex faces in one shell: V = 2, E = 0, F = 2, L = 2, so
    // X = V - E + F - (L - F) = 4 and gained exceeds lost by 4. This is the
    // smallest body with X above 2, and it is rejected by the first conjunct.
    #[test]
    fn negative_genus_is_rejected() {
        let mut body = Body::new(IdSource::new());
        let first = body.make_vertex_face_shell(point(0.0), plane()).unwrap();
        let second = body.make_vertex_face_shell(point(1.0), plane()).unwrap();
        assert_eq!(body.validate_structure(Tolerance::default()), Ok(()));
        let (into, from) = (shell_of(&body, first), shell_of(&body, second));
        merge_shells(&mut body, into, from);
        let error = body.validate_structure(Tolerance::default()).unwrap_err();
        assert_eq!(error.fault, Fault::EulerPoincare);
        assert_eq!(error.entity, Entity::Shell(into));
    }

    // Identifying the two vertices of the two-faces body gives V = 2, E = 2,
    // F = 2, L = 3, so X = 1. Gained is 12 and lost 14: lost - gained = 2 is
    // not a multiple of 4, so only the parity condition fails.
    #[test]
    fn odd_parity_is_rejected() {
        let error = fault_after(|body, p| {
            let b = body.halfedges.get(p.ba).unwrap().origin;
            assert_ne!(b, p.a);
            merge_vertices(body, p.a, b);
        });
        let error = error.unwrap();
        assert_eq!(error.fault, Fault::EulerPoincare);
        assert!(matches!(error.entity, Entity::Shell(_)));
    }

    /// One vertex, four closed edges and one face, whose loop runs
    /// `a b a' b' c d c' d'`: the octagon that makes a surface of genus two.
    /// Its counts are V = 1, E = 4, F = 1, L = 1, so X = -2.
    fn genus_two(body: &mut Body, at: Point3) -> Handle<Shell> {
        let outer = body.make_vertex_face_shell(at, plane()).unwrap();
        let (mut forward, mut backward) = (Vec::new(), Vec::new());
        let mut corner = Corner::LoneVertex(outer);
        for _ in 0..4 {
            let out = body
                .make_edge_face(corner, corner, segment(), None)
                .unwrap();
            let back = twin(body, out);
            corner = Corner::Before(back);
            forward.push(out);
            backward.push(back);
        }
        // Each closed edge came with a face of its own, which is not wanted.
        for &out in &forward {
            let bound = body.halfedges.get(out).unwrap().parent_loop().unwrap();
            let face = body.loops.remove(bound).unwrap().face;
            let shell = body.faces.remove(face).unwrap().shell;
            body.shells
                .get_mut(shell)
                .unwrap()
                .faces
                .retain(|&f| f != face);
        }
        let cycle = [
            forward[0],
            forward[1],
            backward[0],
            backward[1],
            forward[2],
            forward[3],
            backward[2],
            backward[3],
        ];
        for (i, &halfedge) in cycle.iter().enumerate() {
            let halfedge = body.halfedges.get_mut(halfedge).unwrap();
            halfedge.set_loop(outer).unwrap();
            halfedge.next = cycle[(i + 1) % 8];
            halfedge.prev = cycle[(i + 7) % 8];
        }
        shell_of(body, outer)
    }

    // The genus-two count, X = -2: gained is 6 and lost 14, so lost - gained
    // is 8, a whole number of handles (two).
    #[test]
    fn shell_of_genus_two_is_valid() {
        let mut body = Body::new(IdSource::new());
        genus_two(&mut body, point(0.0));
        assert_eq!(body.validate_structure(Tolerance::default()), Ok(()));
    }

    fn free(body: &mut Body, halfedge: Handle<HalfEdge>) {
        body.halfedges.get_mut(halfedge).unwrap().side = HalfEdgeSide::Free;
    }

    /// Removes the second face and its loop, but none of its halfedges.
    fn remove_other_face(body: &mut Body, p: &Parts) {
        body.loops.remove(p.other_loop).unwrap();
        body.faces.remove(p.other_face).unwrap();
        let shell = body.shells.get_mut(p.shell).unwrap();
        shell.faces.retain(|&face| face != p.other_face);
    }

    #[test]
    fn a_free_halfedge_in_a_loop_is_found() {
        let mut entity = None;
        let found = fault_after(|body, p| {
            free(body, p.ab);
            entity = Some(Entity::HalfEdge(p.ab));
        });
        let found = found.unwrap();
        assert_eq!(found.fault, Fault::LoopNotClosed);
        assert_eq!(Some(found.entity), entity);
    }

    // One face whose whole outer boundary is open. It is a sound disc with a
    // lone vertex in it: V = 3, E = 2, F = 1, L = 2 and one boundary cycle.
    // Refused until there are rules for such cycles. They should accept it,
    // and replace this expectation.
    #[test]
    fn a_cycle_of_free_halfedges_is_refused_for_now() {
        let mut entity = None;
        let found = fault_after(|body, p| {
            for side in [p.ab, p.ba] {
                let side = twin(body, side);
                free(body, side);
            }
            remove_other_face(body, p);
            // The first free halfedge in storage order.
            entity = Some(Entity::HalfEdge(twin(body, p.ab)));
        });
        let found = found.unwrap();
        assert_eq!(found.fault, Fault::LoopNotClosed);
        assert_eq!(Some(found.entity), entity);
    }

    #[test]
    fn faces_are_not_connected_across_a_free_halfedge() {
        let mut body = Body::new(IdSource::new());
        let p = two_faces(&mut body);
        assert_eq!(body.check_shells_connected(), Ok(()));
        // The faces still meet across the other edge.
        let side = twin(&body, p.ab);
        free(&mut body, side);
        assert_eq!(body.check_shells_connected(), Ok(()));
        let side = twin(&body, p.ba);
        free(&mut body, side);
        let apart = ValidationError {
            fault: Fault::ShellNotConnected,
            entity: Entity::Shell(p.shell),
        };
        assert_eq!(body.check_shells_connected(), Err(apart));
        remove_other_face(&mut body, &p);
        assert_eq!(body.check_shells_connected(), Ok(()));
    }

    #[test]
    fn the_winding_of_a_loop_with_a_free_halfedge_is_a_fault() {
        let mut body = Body::new(IdSource::new());
        let p = two_faces(&mut body);
        free(&mut body, p.ab);
        let expected = ValidationError {
            fault: Fault::LoopNotClosed,
            entity: Entity::HalfEdge(p.ab),
        };
        assert_eq!(body.winding(p.outer), Err(expected));
    }

    /// S8rest-1 boundaries: the order of faults in the walk that `loop_area`
    /// and `validate` share. Inline because the public API cannot reach most
    /// of these states: the Euler operators keep every link, and a halfedge
    /// with no p-curve inside a loop, or with no edge, only comes from
    /// damaging the arenas. (`loop_area` is the entry that does not run
    /// `validate_structure` first, which would report the damage before the
    /// walk saw it; `validate` is used where the damage is to p-curves only,
    /// which `validate_structure` does not read.)
    ///
    /// The order, for each halfedge of a loop from the loop's stored first
    /// halfedge: `DanglingHandle` (the halfedge, then its edge), `LoopNotClosed`
    /// (no p-curve), `NonFinitePosition` where the start cannot be evaluated,
    /// then where the end cannot (new in S8: the second half). The first
    /// halfedge with any fault decides, whatever kind of fault a later one has.
    mod walk_order {
        use super::*;
        use geometry::{Circle2, Curve2, ParameterRange, Point2, Vector2, Winding};
        use std::f64::consts::FRAC_PI_2;
        use std::sync::Arc;

        type Pcurve = Arc<dyn Curve2 + Send + Sync>;

        fn first_of(body: &Body, bound: Handle<Loop>) -> Handle<HalfEdge> {
            match body.loops.get(bound).unwrap().boundary {
                LoopBoundary::HalfEdges(first) => first,
                LoopBoundary::Vertex(_) => panic!("a loop with edges"),
            }
        }

        /// The two halfedges of the first face's outer loop, in cycle order.
        fn pair(body: &Body, p: &Parts) -> [Handle<HalfEdge>; 2] {
            let first = first_of(body, p.outer);
            let second = body.halfedges.get(first).unwrap().next;
            assert_eq!(body.halfedges.get(second).unwrap().next, first);
            [first, second]
        }

        fn runs_along(body: &Body, at: Handle<HalfEdge>) -> bool {
            let edge = body.halfedges.get(at).unwrap().edge;
            body.edges.get(edge).unwrap().halfedge == at
        }

        fn walk_fault(fault: Fault, at: Handle<HalfEdge>) -> ValidationError {
            ValidationError {
                fault,
                entity: Entity::HalfEdge(at),
            }
        }

        fn loop_fault(fault: Fault, bound: Handle<Loop>) -> ValidationError {
            ValidationError {
                fault,
                entity: Entity::Loop(bound),
            }
        }

        fn set_pcurve(body: &mut Body, at: Handle<HalfEdge>, pcurve: Pcurve) {
            let halfedge = body.halfedges.get_mut(at).unwrap();
            let parent_loop = halfedge.parent_loop().expect("not free");
            halfedge.side = HalfEdgeSide::OnFace {
                parent_loop,
                pcurve,
            };
        }

        fn arc(centre: Point2, start: Vector2, winding: Winding, sweep: f64) -> Pcurve {
            let domain = ParameterRange::new(0.0, sweep).unwrap();
            Arc::new(Circle2::new(centre, start, winding, domain).unwrap())
        }

        /// A quarter turn of radius 1e308 about (1.5e308, 0). With `end_fails`
        /// its point at the start of the domain is finite and its point at
        /// the end is 2.5e308, which is not; without, the other way round.
        /// `Circle2::new` accepts both (a finite centre and start vector);
        /// `evaluate` refuses the infinite point.
        fn huge_arc(end_fails: bool) -> Pcurve {
            let centre = Point2::new(1.5e308, 0.0);
            let start = if end_fails {
                Vector2::new(0.0, -1e308)
            } else {
                Vector2::new(1e308, 0.0)
            };
            arc(centre, start, Winding::CounterClockwise, FRAC_PI_2)
        }

        /// Which end of a halfedge can be made to fail, whichever way it runs
        /// against its edge: a halfedge against its edge starts at the end of
        /// the domain of its p-curve.
        fn failing_pcurve(body: &Body, at: Handle<HalfEdge>, at_its_start: bool) -> Pcurve {
            huge_arc(runs_along(body, at) != at_its_start)
        }

        /// A quarter arc of the unit circle: out, from (1, 0) to (0, 1), or
        /// back, whichever way the halfedge runs against its edge.
        fn quarter(body: &Body, at: Handle<HalfEdge>, out: bool) -> Pcurve {
            let origin = Point2::new(0.0, 0.0);
            if runs_along(body, at) == out {
                arc(
                    origin,
                    Vector2::new(1.0, 0.0),
                    Winding::CounterClockwise,
                    FRAC_PI_2,
                )
            } else {
                arc(
                    origin,
                    Vector2::new(0.0, 1.0),
                    Winding::Clockwise,
                    FRAC_PI_2,
                )
            }
        }

        /// The outer loop of the first face as a quarter arc out and the same
        /// arc back: no area, and not straight, so row 5. The p-curves are the
        /// only thing changed, so `validate_structure` is as happy as before.
        fn out_and_back(body: &mut Body, p: &Parts) -> [Handle<HalfEdge>; 2] {
            let [first, second] = pair(body, p);
            let (out, back) = (quarter(body, first, true), quarter(body, second, false));
            set_pcurve(body, first, out);
            set_pcurve(body, second, back);
            [first, second]
        }

        fn fresh() -> (Body, Parts) {
            let mut body = Body::new(IdSource::new());
            let parts = two_faces(&mut body);
            (body, parts)
        }

        // --- one fault, at its halfedge ------------------------------------

        #[test]
        fn a_halfedge_with_no_pcurve_is_loop_not_closed_at_it() {
            for index in 0..2 {
                let (mut body, p) = fresh();
                let at = pair(&body, &p)[index];
                free(&mut body, at);
                assert_eq!(
                    body.loop_area(p.outer),
                    Err(walk_fault(Fault::LoopNotClosed, at))
                );
            }
        }

        #[test]
        fn a_halfedge_whose_edge_is_missing_is_a_dangling_handle_at_it() {
            for index in 0..2 {
                let (mut body, p) = fresh();
                let at = pair(&body, &p)[index];
                let edge = body.halfedges.get(at).unwrap().edge;
                body.edges.remove(edge).unwrap();
                assert_eq!(
                    body.loop_area(p.outer),
                    Err(walk_fault(Fault::DanglingHandle, at))
                );
            }
        }

        /// A halfedge of the cycle that is missing altogether is found while
        /// the cycle is gathered, before any halfedge is walked: the fault is
        /// at the loop, as `cycle` reports it today.
        #[test]
        fn a_missing_halfedge_in_the_cycle_is_a_dangling_handle_at_the_loop() {
            let (mut body, p) = fresh();
            let [_, second] = pair(&body, &p);
            body.halfedges.remove(second).unwrap();
            assert_eq!(
                body.loop_area(p.outer),
                Err(loop_fault(Fault::DanglingHandle, p.outer))
            );
        }

        /// The cycle is gathered whole before the walk starts: a fault on the
        /// first halfedge does not come before a missing second halfedge.
        #[test]
        fn a_missing_halfedge_is_found_before_a_fault_on_an_earlier_one() {
            let (mut body, p) = fresh();
            let [first, second] = pair(&body, &p);
            free(&mut body, first);
            body.halfedges.remove(second).unwrap();
            assert_eq!(
                body.loop_area(p.outer),
                Err(loop_fault(Fault::DanglingHandle, p.outer))
            );
        }

        /// A halfedge that has lost both its edge and its p-curve is a
        /// dangling handle: that check comes first within a halfedge.
        #[test]
        fn within_a_halfedge_the_edge_is_checked_before_the_pcurve() {
            let (mut body, p) = fresh();
            let [first, _] = pair(&body, &p);
            let edge = body.halfedges.get(first).unwrap().edge;
            body.edges.remove(edge).unwrap();
            free(&mut body, first);
            assert_eq!(
                body.loop_area(p.outer),
                Err(walk_fault(Fault::DanglingHandle, first))
            );
        }

        /// Only the start of a halfedge cannot be evaluated; only its end
        /// cannot. Either way the fault is `NonFinitePosition` at the
        /// halfedge: the new check on the end is as good as the old one on
        /// the start, and from the outside the two are not told apart.
        #[test]
        fn a_start_or_an_end_that_cannot_be_evaluated_is_a_fault_at_its_halfedge() {
            for index in 0..2 {
                for at_its_start in [true, false] {
                    let (mut body, p) = fresh();
                    let at = pair(&body, &p)[index];
                    let pcurve = failing_pcurve(&body, at, at_its_start);
                    set_pcurve(&mut body, at, pcurve);
                    assert_eq!(
                        body.loop_area(p.outer),
                        Err(walk_fault(Fault::NonFinitePosition, at)),
                        "halfedge {index}, start {at_its_start}"
                    );
                }
            }
        }

        // --- the order, as a table --------------------------------------------

        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Damage {
            None,
            Free,
            NoEdge,
            NoEdgeAndFree,
            StartFails,
            EndFails,
        }

        const DAMAGES: [Damage; 6] = [
            Damage::None,
            Damage::Free,
            Damage::NoEdge,
            Damage::NoEdgeAndFree,
            Damage::StartFails,
            Damage::EndFails,
        ];

        /// The fault the walk must report for halfedges in this order with
        /// these damages, restated from the order in the comment above
        /// rather than from the code: the first damaged halfedge, whatever
        /// the damage, and for one with two, `DanglingHandle`.
        fn expected(order: [(Handle<HalfEdge>, Damage); 2]) -> Option<ValidationError> {
            order.into_iter().find_map(|(at, damage)| match damage {
                Damage::None => None,
                Damage::NoEdge | Damage::NoEdgeAndFree => {
                    Some(walk_fault(Fault::DanglingHandle, at))
                }
                Damage::Free => Some(walk_fault(Fault::LoopNotClosed, at)),
                Damage::StartFails | Damage::EndFails => {
                    Some(walk_fault(Fault::NonFinitePosition, at))
                }
            })
        }

        /// Every pair of damages on the two halfedges, with the loop starting
        /// at either one: the fault is the first damaged halfedge's in the
        /// order the loop runs, whichever kind each has. That includes an
        /// end failure on the first halfedge against a start failure on the
        /// second (the first wins), and the reverse, and each rotated.
        #[test]
        fn the_first_damaged_halfedge_in_cycle_order_decides() {
            let mut cases = 0;
            for a in DAMAGES {
                for b in DAMAGES {
                    for rotated in [false, true] {
                        let (mut body, p) = fresh();
                        let halfedges = pair(&body, &p);
                        for (index, damage) in [a, b].into_iter().enumerate() {
                            let at = halfedges[index];
                            match damage {
                                Damage::None => {}
                                Damage::Free => free(&mut body, at),
                                Damage::NoEdge | Damage::NoEdgeAndFree => {
                                    let edge = body.halfedges.get(at).unwrap().edge;
                                    body.edges.remove(edge).unwrap();
                                    if damage == Damage::NoEdgeAndFree {
                                        free(&mut body, at);
                                    }
                                }
                                Damage::StartFails | Damage::EndFails => {
                                    let pcurve =
                                        failing_pcurve(&body, at, damage == Damage::StartFails);
                                    set_pcurve(&mut body, at, pcurve);
                                }
                            }
                        }
                        let order = if rotated {
                            [(halfedges[1], b), (halfedges[0], a)]
                        } else {
                            [(halfedges[0], a), (halfedges[1], b)]
                        };
                        body.loops.get_mut(p.outer).unwrap().boundary =
                            LoopBoundary::HalfEdges(order[0].0);
                        let result = body.loop_area(p.outer);
                        match expected(order) {
                            Some(fault) => assert_eq!(result, Err(fault), "{a:?} {b:?} {rotated}"),
                            // Whatever the loop is, it has no walk fault.
                            None => assert!(result.is_ok(), "{a:?} {b:?} {rotated}: {result:?}"),
                        }
                        cases += 1;
                    }
                }
            }
            assert_eq!(cases, 72);
        }

        // --- the walk against the verdict on the area ---------------------------

        /// A loop of a quarter arc out and the same arc back has no area and
        /// is not straight: `loop_area` has an area that refuses, and
        /// `validate` says `LoopTooThin` at the loop, never `DegenerateLoop`.
        /// (The straight loop of `two_faces` is the contrast: `DegenerateLoop`.)
        #[test]
        fn a_curved_loop_with_no_area_is_too_thin_and_a_straight_one_is_degenerate() {
            let (body, p) = fresh();
            assert_eq!(
                body.validate(Tolerance::default()),
                Err(loop_fault(Fault::DegenerateLoop, p.outer))
            );

            let (mut body, p) = fresh();
            out_and_back(&mut body, &p);
            let area = body.loop_area(p.outer).unwrap().unwrap();
            assert_eq!(area.winding(), None, "{area:?}");
            assert_eq!(
                body.validate(Tolerance::default()),
                Err(loop_fault(Fault::LoopTooThin, p.outer))
            );
            // The structure is as it was: `LoopTooThin` is not its to find.
            assert_eq!(body.validate_structure(Tolerance::default()), Ok(()));
        }

        /// Any fault in the walk beats `LoopTooThin`, whichever halfedge it
        /// is on: the loop that would be too thin is not judged if one of its
        /// halfedges cannot be walked.
        #[test]
        fn a_walk_fault_beats_too_thin() {
            for index in 0..2 {
                // No p-curve, through `loop_area`: `validate_structure` would
                // report the free halfedge first.
                let (mut body, p) = fresh();
                let halfedges = out_and_back(&mut body, &p);
                free(&mut body, halfedges[index]);
                assert_eq!(
                    body.loop_area(p.outer),
                    Err(walk_fault(Fault::LoopNotClosed, halfedges[index]))
                );

                // An end that cannot be evaluated, through both entries. The
                // first face is the first in the arena, so `validate` meets
                // this loop before any other.
                for at_its_start in [true, false] {
                    let (mut body, p) = fresh();
                    let halfedges = out_and_back(&mut body, &p);
                    let at = halfedges[index];
                    let pcurve = failing_pcurve(&body, at, at_its_start);
                    set_pcurve(&mut body, at, pcurve);
                    let fault = walk_fault(Fault::NonFinitePosition, at);
                    assert_eq!(body.loop_area(p.outer), Err(fault));
                    assert_eq!(body.validate(Tolerance::default()), Err(fault));
                }
            }
        }

        /// Row 3 shares the walk: a straight loop with one halfedge whose end
        /// cannot be evaluated is `NonFinitePosition` at that halfedge, which
        /// the old walk (starts only) could not see.
        #[test]
        fn a_straight_loop_with_an_end_that_fails_is_a_walk_fault_too() {
            let (mut body, p) = fresh();
            let [first, _] = pair(&body, &p);
            let pcurve = failing_pcurve(&body, first, false);
            set_pcurve(&mut body, first, pcurve);
            let fault = walk_fault(Fault::NonFinitePosition, first);
            assert_eq!(body.loop_area(p.outer), Err(fault));
            assert_eq!(body.validate(Tolerance::default()), Err(fault));
        }

        // --- loops that are not walked ---------------------------------------

        /// Row 1: a lone vertex has no cycle to walk. It is `Ok(None)` even
        /// when the rest of the body is damaged, and even when its vertex is
        /// gone (nothing is followed).
        #[test]
        fn a_lone_vertex_loop_is_not_walked() {
            let (mut body, p) = fresh();
            free(&mut body, p.ab);
            assert_eq!(body.loop_area(p.hole), Ok(None));
            body.vertices.remove(p.c).unwrap();
            assert_eq!(body.loop_area(p.hole), Ok(None));
        }

        /// A loop that has been removed is a dangling handle at the loop,
        /// from following the loop itself. (`validate` never sees this: it
        /// walks only the loops its faces hold.)
        #[test]
        fn a_removed_loop_is_a_dangling_handle_at_the_loop() {
            for pick in 0..2 {
                let (mut body, p) = fresh();
                let gone = [p.outer, p.hole][pick];
                body.loops.remove(gone).unwrap();
                assert_eq!(
                    body.loop_area(gone),
                    Err(loop_fault(Fault::DanglingHandle, gone))
                );
            }
        }
    }
}

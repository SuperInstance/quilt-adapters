//! # quilt-adapters
//!
//! Substrate adapters proving the Quilt polyformalism: real crates
//! implementing [`quilt_core`] traits.
//!
//! All three follow the [`quilt_core::Fabric`] contract: links are directed,
//! and each adapter keeps its own list of them where the substrate has none
//! that fits.
//!
//! ## Adapters
//!
//! - [`VibeFabric`] — wraps [`quilt_rust_vibe::Fabric`] (Q1.15 dials)
//! - [`EdgeGraphFabric`] — wraps [`quilt_edge_arch::CellGraph`] (topology only)
//! - [`PenroseFabric`] — wraps [`phi_lattice::penrose_patch_p3`] (aperiodic tiling)
//!
//! ## Where the substrates differ
//!
//! 1. **quilt-rust-vibe** links are undirected and it has no forgotten state.
//!    The adapter keeps the direction and the forgotten set itself.
//! 2. **quilt-edge-arch** has no edges and holds only a [`quilt_edge_arch::CellState`].
//!    A forgotten cell reads as `Dead`. It holds at most 1024 cells.
//! 3. **phi-lattice** gives a tiling; `tick` diffuses values over its edges.
//!
//! ## Quick start
//!
//! ```
//! use quilt_core::Fabric;
//! use quilt_adapters::{VibeFabric, EdgeGraphFabric};
//!
//! // The same program on two substrates.
//! let mut vibe = VibeFabric::new();
//! let id = vibe.bind_with([100i16; 16]);
//! assert_eq!(vibe.view(&id).unwrap()[0], 100);
//!
//! let mut edge = EdgeGraphFabric::new();
//! let eid = edge.bind_with(quilt_edge_arch::CellState::Alive);
//! assert_eq!(edge.view(&eid), Some(&quilt_edge_arch::CellState::Alive));
//! ```

use quilt_core::{Cell as CoreCell, Fabric as CoreFabric};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Directed links, kept by the adapter.
struct Links<I>(BTreeMap<I, BTreeSet<I>>);

impl<I: Copy + Ord> Links<I> {
    fn new() -> Self {
        Self(BTreeMap::new())
    }
    fn add(&mut self, a: I, b: I) {
        self.0.entry(a).or_default().insert(b);
    }
    fn from(&self, a: I) -> Vec<I> {
        self.0.get(&a).into_iter().flatten().copied().collect()
    }
    fn remove(&mut self, id: I) {
        self.0.remove(&id);
        for to in self.0.values_mut() {
            to.remove(&id);
        }
    }
}

// ---------------------------------------------------------------------------
// Adapter 1: VibeFabric — quilt-rust-vibe
//
// Value type: [i16; 16] (Q1.15 fixed-point dials)
// Native ops: bind(id, dials), link(a, b), effect(id), view(id), tick()
// Missing:    forget() and directed links; the adapter keeps both.
// ---------------------------------------------------------------------------

/// A [`quilt_core::Fabric`] adapter over [`quilt_rust_vibe::Fabric`].
///
/// `view` borrows the dials straight from the substrate, so native ticks and
/// effects (through [`VibeFabric::inner_mut`]) are seen at once.
///
/// | Quilt op | quilt-rust-vibe equivalent |
/// |----------|---------------------------|
/// | BIND     | `Fabric::bind(id, dials)` |
/// | LINK     | `Fabric::link(a, b)`, plus the direction kept here |
/// | EFFECT   | the closure, on the cell's dials |
/// | VIEW     | the cell's dials |
/// | TICK     | `Fabric::tick()` |
/// | FORGET   | dials zeroed, then `view` is `None` and `effect` does nothing |
///
/// The substrate's own links are undirected, so its native `effect` spreads
/// both ways. `neighbors` lists only links made through this adapter.
/// A forgotten cell is still in the substrate and native ops still touch it.
pub struct VibeFabric {
    inner: quilt_rust_vibe::Fabric,
    links: Links<u64>,
    forgotten: HashSet<u64>,
    next_id: u64,
}

impl VibeFabric {
    /// Create an empty dial fabric.
    pub fn new() -> Self {
        Self {
            inner: quilt_rust_vibe::Fabric::new(),
            links: Links::new(),
            forgotten: HashSet::new(),
            next_id: 0,
        }
    }

    /// Access the underlying quilt-rust-vibe Fabric.
    pub fn inner(&self) -> &quilt_rust_vibe::Fabric {
        &self.inner
    }

    /// Mutable access to the underlying fabric.
    pub fn inner_mut(&mut self) -> &mut quilt_rust_vibe::Fabric {
        &mut self.inner
    }
}

impl Default for VibeFabric {
    fn default() -> Self {
        Self::new()
    }
}

/// A dial cell viewed through the quilt-core Cell trait.
pub struct VibeCell {
    dials: [i16; 16],
    tick_count: u64,
}

impl CoreCell for VibeCell {
    type Value = [i16; 16];

    fn view(&self) -> Option<&[i16; 16]> {
        Some(&self.dials)
    }

    fn effect(&mut self, f: &mut dyn FnMut(&mut [i16; 16])) {
        f(&mut self.dials);
    }

    fn tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
    }

    fn tick_count(&self) -> u64 {
        self.tick_count
    }

    fn forget(&mut self) {
        self.dials = [0; 16];
    }
}

impl CoreFabric for VibeFabric {
    type Cell = VibeCell;
    type Id = u64;

    fn bind_with(&mut self, value: [i16; 16]) -> u64 {
        // Skip ids taken through `inner_mut`.
        while self.inner.cells.contains_key(&self.next_id) {
            self.next_id = self.next_id.wrapping_add(1);
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.inner.bind(id, value);
        id
    }

    fn link(&mut self, a: &u64, b: &u64) {
        // The substrate would create missing cells, so check first.
        if self.inner.cells.contains_key(a) && self.inner.cells.contains_key(b) {
            self.inner.link(*a, *b);
            self.links.add(*a, *b);
        }
    }

    fn view(&self, id: &u64) -> Option<&[i16; 16]> {
        if self.forgotten.contains(id) {
            return None;
        }
        self.inner.cells.get(id).map(|c| &c.dials)
    }

    fn effect(&mut self, id: &u64, f: &mut dyn FnMut(&mut [i16; 16])) {
        if self.forgotten.contains(id) {
            return;
        }
        if let Some(cell) = self.inner.cells.get_mut(id) {
            f(&mut cell.dials);
        }
    }

    fn tick(&mut self) {
        self.inner.tick();
    }

    fn forget(&mut self, id: &u64) {
        if let Some(cell) = self.inner.cells.get_mut(id) {
            cell.dials = [0; 16];
            self.forgotten.insert(*id);
        }
    }

    fn neighbors(&self, id: &u64) -> Vec<u64> {
        self.links.from(*id)
    }

    fn unlink_all(&mut self, id: &u64) {
        self.links.remove(*id);
        for cell in self.inner.cells.values_mut() {
            if cell.id == *id {
                cell.neighbors.clear();
            } else {
                cell.neighbors.retain(|n| n != id);
            }
        }
    }

    fn cell_count(&self) -> usize {
        self.inner.cells.len()
    }
}

// ---------------------------------------------------------------------------
// Adapter 2: EdgeGraphFabric — quilt-edge-arch
//
// Value type: CellState — no other payload.
// Native ops: add_cell(id), cell(id), cell_mut(id), tick_all(), len()
// Missing:    edges (kept by the adapter) and a payload beyond the state.
// ---------------------------------------------------------------------------

/// A [`quilt_core::Fabric`] adapter over [`quilt_edge_arch::CellGraph`].
///
/// | Quilt op | quilt-edge-arch equivalent |
/// |----------|---------------------------|
/// | BIND     | `CellGraph::add_cell(id)`, then the state is set |
/// | LINK     | kept by the adapter (CellGraph has no edges) |
/// | EFFECT   | the closure, on the cell's state |
/// | VIEW     | the cell's `CellState` |
/// | TICK     | `CellGraph::tick_all()` |
/// | FORGET   | `CellState::Dead`; later effects do nothing |
///
/// The graph holds at most `quilt_edge_arch` 's 1024 cells. Use
/// [`EdgeGraphFabric::try_bind`] to learn that it is full.
pub struct EdgeGraphFabric {
    inner: quilt_edge_arch::CellGraph,
    links: Links<u32>,
    forgotten: HashSet<u32>,
    next_id: u32,
}

impl EdgeGraphFabric {
    /// Create an empty edge cell graph.
    pub fn new() -> Self {
        Self {
            inner: quilt_edge_arch::CellGraph::new(),
            links: Links::new(),
            forgotten: HashSet::new(),
            next_id: 0,
        }
    }

    /// BIND that reports a full graph as `None`.
    pub fn try_bind(&mut self, value: EdgeCellValue) -> Option<u32> {
        let id = quilt_edge_arch::CellId(self.next_id);
        self.inner.add_cell(id).ok()?;
        self.inner.cell_mut(id)?.state = value;
        self.next_id += 1;
        Some(id.0)
    }
}

impl Default for EdgeGraphFabric {
    fn default() -> Self {
        Self::new()
    }
}

/// The value type for edge-arch cells: the cell's liveness state.
///
/// This is an honest mapping: the only "value" an edge-arch cell has
/// is whether it is Alive, Sleeping, or Dead.
pub type EdgeCellValue = quilt_edge_arch::CellState;

/// A cell in the edge graph.
pub struct EdgeCell {
    state: EdgeCellValue,
    tick_count: u64,
}

impl CoreCell for EdgeCell {
    /// Edge cells have no payload; we use `CellState` as the value.
    type Value = EdgeCellValue;

    fn view(&self) -> Option<&EdgeCellValue> {
        Some(&self.state)
    }

    fn effect(&mut self, f: &mut dyn FnMut(&mut EdgeCellValue)) {
        f(&mut self.state);
    }

    fn tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
    }

    fn tick_count(&self) -> u64 {
        self.tick_count
    }

    fn forget(&mut self) {
        // The closest analog to FORGET on edge-arch is death.
        self.state = quilt_edge_arch::CellState::Dead;
    }
}

impl CoreFabric for EdgeGraphFabric {
    type Cell = EdgeCell;
    type Id = u32;

    /// Returns `u32::MAX`, which names no cell, when the graph is full.
    fn bind_with(&mut self, value: EdgeCellValue) -> u32 {
        self.try_bind(value).unwrap_or(u32::MAX)
    }

    fn link(&mut self, a: &u32, b: &u32) {
        if self.view(a).is_some() && self.view(b).is_some() {
            self.links.add(*a, *b);
        }
    }

    fn view(&self, id: &u32) -> Option<&EdgeCellValue> {
        self.inner
            .cell(quilt_edge_arch::CellId(*id))
            .map(|c| &c.state)
    }

    fn effect(&mut self, id: &u32, f: &mut dyn FnMut(&mut EdgeCellValue)) {
        if self.forgotten.contains(id) {
            return;
        }
        if let Some(cell) = self.inner.cell_mut(quilt_edge_arch::CellId(*id)) {
            f(&mut cell.state);
        }
    }

    fn tick(&mut self) {
        self.inner.tick_all();
    }

    fn forget(&mut self, id: &u32) {
        if let Some(cell) = self.inner.cell_mut(quilt_edge_arch::CellId(*id)) {
            cell.state = quilt_edge_arch::CellState::Dead;
            self.forgotten.insert(*id);
        }
    }

    fn neighbors(&self, id: &u32) -> Vec<u32> {
        self.links.from(*id)
    }

    fn unlink_all(&mut self, id: &u32) {
        self.links.remove(*id);
    }

    fn cell_count(&self) -> usize {
        self.inner.len()
    }
}

// CellId is blanket-implemented for Clone+Eq+Hash+Debug types.
// u64 and u32 both qualify.

// ---------------------------------------------------------------------------
// Adapter 3: PenroseFabric — phi-lattice
//
// Value type: f64 (field value at a tiling vertex)
// Native ops: penrose_patch_p3() generates vertices, p3_edges() finds
//             nearest-neighbor edges
// Missing:    nothing — the Penrose tiling substrate supports all six ops.
//
// TICK is nontrivial here: unlike the vibe fabric (neighbor spread with
// saturating arithmetic) or edge-arch (clock only), the Penrose fabric
// has a meaningful differential operator — the graph Laplacian on the
// aperiodic tiling. Each TICK step is one explicit Euler step of the
// heat equation ∂f/∂t = ∇²f on the Penrose graph.
// ---------------------------------------------------------------------------

/// A [`quilt_core::Fabric`] adapter over [`phi_lattice::penrose_patch_p3`].
///
/// The substrate is a finite Penrose P3 rhombic tiling patch, generated
/// by the cut-and-project method. Each vertex is a cell; the value is a
/// scalar field f64. Links are nearest-neighbor edges from
/// [`phi_lattice::p3_edges`].
///
/// | Quilt op | phi-lattice equivalent |
/// |----------|----------------------|
/// | BIND     | a new cell, outside the tiling, with no links |
/// | LINK     | directed; the tiling's edges start out linked both ways |
/// | EFFECT   | mutate the `f64` value |
/// | VIEW     | read the `f64` value |
/// | TICK     | one heat step: f += dt · ∇²f |
/// | FORGET   | remove the value (the vertex and its links stay) |
///
/// # The heat step
///
/// Heat flows along a link in either direction:
///
/// ```text
/// f_new[i] = f[i] + dt · Σ_{j∈N(i)} (f[j] − f[i]),   dt = 1 / (d_max + 1)
/// ```
///
/// `d_max` is recomputed every tick, so each new value is a weighted mean of
/// old ones and cannot leave their range, however many links are added.
/// Forgotten and non-finite cells take no part and keep what they hold.
pub struct PenroseFabric {
    /// Z⁵ lattice coordinates; `None` for cells added by BIND.
    vertices: Vec<Option<phi_lattice::Z5Coord>>,
    /// Field values, parallel to `vertices`.
    values: Vec<Option<f64>>,
    links: Links<usize>,
    /// Tick counter.
    tick_count: u64,
}

impl PenroseFabric {
    /// Largest patch radius; the search covers (2·radius+1)⁵ points.
    pub const MAX_RADIUS: i32 = 8;

    /// Create a Penrose fabric from a tiling patch.
    ///
    /// Generates the patch via cut-and-project, computes nearest-neighbor
    /// edges, and initializes all field values to zero.
    ///
    /// # Arguments
    ///
    /// * `radius` — patch radius in lattice units (typically 2–4). Values
    ///   above [`PenroseFabric::MAX_RADIUS`] are cut down to it.
    pub fn new(radius: i32) -> Self {
        let window = phi_lattice::LayeredWindow::penrose();
        let patch = phi_lattice::penrose_patch_p3(&window, radius.min(Self::MAX_RADIUS));
        let (edges, _) = phi_lattice::p3_edges(&patch);

        let mut links = Links::new();
        for &(i, j) in &edges {
            links.add(i, j);
            links.add(j, i);
        }

        Self {
            vertices: patch.iter().map(|&(z, _)| Some(z)).collect(),
            values: vec![Some(0.0); patch.len()],
            links,
            tick_count: 0,
        }
    }

    /// The number of vertices in the tiling patch.
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// The physical (parallel-space) position of vertex `id`.
    pub fn position(&self, id: &usize) -> Option<(f64, f64)> {
        self.z5_coord(id).map(|z| z.physical())
    }

    /// The Z⁵ lattice coordinate of vertex `id`.
    pub fn z5_coord(&self, id: &usize) -> Option<phi_lattice::Z5Coord> {
        self.vertices.get(*id).copied().flatten()
    }

    /// Compute the graph Laplacian eigenvalue bounds.
    ///
    /// For the combinatorial Laplacian L = D − A:
    /// - Minimum eigenvalue is always 0 (constant field).
    /// - Maximum eigenvalue is bounded by 2 · d_max.
    ///
    /// Returns (lambda_min, lambda_max_bound).
    pub fn laplacian_spectrum_bounds(&self) -> (f64, f64) {
        (0.0, 2.0 * max_degree(&self.heat_edges()) as f64)
    }

    /// For each cell, the cells it exchanges heat with.
    fn heat_edges(&self) -> Vec<BTreeSet<usize>> {
        let live = |i: usize| matches!(self.values.get(i), Some(Some(v)) if v.is_finite());
        let mut edges = vec![BTreeSet::new(); self.values.len()];
        for (&a, to) in &self.links.0 {
            for &b in to {
                if a != b && live(a) && live(b) {
                    edges[a].insert(b);
                    edges[b].insert(a);
                }
            }
        }
        edges
    }

    /// One explicit Euler step of the heat equation.
    fn laplacian_step(&mut self) {
        let edges = self.heat_edges();
        let dt = 1.0 / (max_degree(&edges) + 1) as f64;
        let old = self.values.clone();
        for (i, neigh) in edges.iter().enumerate() {
            let Some(v) = old[i] else { continue };
            if neigh.is_empty() {
                continue;
            }
            let mut next = v * (1.0 - neigh.len() as f64 * dt);
            for v in neigh.iter().filter_map(|&j| old[j]) {
                next += v * dt;
            }
            self.values[i] = Some(next.clamp(-f64::MAX, f64::MAX));
        }
    }
}

fn max_degree(edges: &[BTreeSet<usize>]) -> usize {
    edges.iter().map(BTreeSet::len).max().unwrap_or(0)
}

impl Default for PenroseFabric {
    fn default() -> Self {
        Self::new(3)
    }
}

/// A cell on the Penrose tiling: one vertex with a scalar field value.
pub struct PenroseCell {
    value: f64,
    tick_count: u64,
}

impl CoreCell for PenroseCell {
    type Value = f64;

    fn view(&self) -> Option<&f64> {
        Some(&self.value)
    }

    fn effect(&mut self, f: &mut dyn FnMut(&mut f64)) {
        f(&mut self.value);
    }

    fn tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
    }

    fn tick_count(&self) -> u64 {
        self.tick_count
    }

    fn forget(&mut self) {
        self.value = 0.0;
    }
}

impl CoreFabric for PenroseFabric {
    type Cell = PenroseCell;
    type Id = usize;

    fn bind_with(&mut self, value: f64) -> usize {
        // BIND on the Penrose substrate creates a new vertex.
        // Since the tiling is generated as a unit, we append to the
        // vertex list. The new vertex has no edges until LINK is called.
        self.vertices.push(None);
        self.values.push(Some(value));
        self.vertices.len() - 1
    }

    fn link(&mut self, a: &usize, b: &usize) {
        if *a < self.values.len() && *b < self.values.len() {
            self.links.add(*a, *b);
        }
    }

    fn view(&self, id: &usize) -> Option<&f64> {
        self.values.get(*id).and_then(|v| v.as_ref())
    }

    fn effect(&mut self, id: &usize, f: &mut dyn FnMut(&mut f64)) {
        if let Some(Some(ref mut v)) = self.values.get_mut(*id) {
            f(v);
        }
    }

    fn tick(&mut self) {
        self.laplacian_step();
        self.tick_count += 1;
    }

    fn forget(&mut self, id: &usize) {
        if let Some(v) = self.values.get_mut(*id) {
            *v = None;
        }
    }

    fn neighbors(&self, id: &usize) -> Vec<usize> {
        self.links.from(*id)
    }

    fn unlink_all(&mut self, id: &usize) {
        self.links.remove(*id);
    }

    fn cell_count(&self) -> usize {
        self.vertices.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- VibeFabric tests --

    #[test]
    fn vibe_bind_and_view() {
        let mut fab = VibeFabric::new();
        let dials = [100i16; 16];
        let id = fab.bind_with(dials);
        let viewed = fab.view(&id).unwrap();
        assert_eq!(viewed[0], 100);
        assert_eq!(viewed[15], 100);
    }

    #[test]
    fn vibe_effect_mutates_dials() {
        let mut fab = VibeFabric::new();
        let id = fab.bind_with([0i16; 16]);
        fab.effect(&id, &mut |dials: &mut [i16; 16]| {
            for d in dials.iter_mut() {
                *d = 42;
            }
        });
        let viewed = fab.view(&id).unwrap();
        assert_eq!(viewed[0], 42);
    }

    #[test]
    fn vibe_tick_advances() {
        let mut fab = VibeFabric::new();
        let id = fab.bind_with([0i16; 16]);
        fab.tick();
        // Tick doesn't change dials (it triggers neighbor spread).
        // The cell still exists and is viewable.
        assert!(fab.view(&id).is_some());
    }

    // -- EdgeGraphFabric tests --

    #[test]
    fn edge_bind_creates_alive_cell() {
        let mut fab = EdgeGraphFabric::new();
        let id = fab.bind_with(quilt_edge_arch::CellState::Alive);
        assert_eq!(fab.cell_count(), 1);
        assert_eq!(fab.view(&id), Some(&quilt_edge_arch::CellState::Alive));
    }

    #[test]
    fn edge_effect_changes_state() {
        let mut fab = EdgeGraphFabric::new();
        let id = fab.bind_with(quilt_edge_arch::CellState::Alive);
        fab.effect(&id, &mut |state: &mut quilt_edge_arch::CellState| {
            *state = quilt_edge_arch::CellState::Sleeping;
        });
        assert_eq!(fab.view(&id), Some(&quilt_edge_arch::CellState::Sleeping));
    }

    #[test]
    fn edge_forget_kills_cell() {
        let mut fab = EdgeGraphFabric::new();
        let id = fab.bind_with(quilt_edge_arch::CellState::Alive);
        fab.forget(&id);
        assert_eq!(fab.view(&id), Some(&quilt_edge_arch::CellState::Dead));
    }

    #[test]
    fn edge_tick_advances() {
        let mut fab = EdgeGraphFabric::new();
        fab.bind_with(quilt_edge_arch::CellState::Alive);
        fab.bind_with(quilt_edge_arch::CellState::Alive);
        fab.tick();
        assert_eq!(fab.cell_count(), 2);
    }

    // -- Cross-substrate test: the polyformalism promise --

    /// The same program, run on multiple substrates.
    ///
    /// This is the executable proof of the polyformalism: the test
    /// body is identical regardless of which fabric it runs on.
    /// Each substrate provides its own "empty" value via the `seed` fn.
    ///
    /// Substrates that pre-allocate cells (like PenroseFabric) pass
    /// `pre_existing = true` to skip the cell_count assertion.
    fn cross_substrate_program<F: CoreFabric>(
        fab: &mut F,
        seed: impl Fn() -> <F::Cell as CoreCell>::Value,
        pre_existing: bool,
    ) where
        <F::Cell as CoreCell>::Value: std::fmt::Debug + PartialEq,
    {
        let initial_count = fab.cell_count();

        // BIND two cells.
        let a = fab.bind_with(seed());
        let b = fab.bind_with(seed());

        // TICK them both.
        fab.tick();

        // VIEW them (both should exist).
        assert!(fab.view(&a).is_some());
        assert!(fab.view(&b).is_some());

        // Cell count grew by 2 (unless substrate pre-allocates).
        if !pre_existing {
            assert_eq!(fab.cell_count(), 2);
        } else {
            assert_eq!(fab.cell_count(), initial_count + 2);
        }
    }

    #[test]
    fn cross_substrate_vibe() {
        let mut fab = VibeFabric::new();
        cross_substrate_program(&mut fab, || [0i16; 16], false);
    }

    #[test]
    fn cross_substrate_edge() {
        let mut fab = EdgeGraphFabric::new();
        cross_substrate_program(&mut fab, || quilt_edge_arch::CellState::Alive, false);
    }

    // -- PenroseFabric tests --

    #[test]
    fn penrose_constructs_valid_tiling() {
        let fab = PenroseFabric::new(2);
        // Radius-2 patch has a reasonable number of vertices.
        assert!(
            fab.vertex_count() > 10,
            "patch too small: {}",
            fab.vertex_count()
        );
        // All cells initialized to Some(0.0).
        assert_eq!(fab.cell_count(), fab.vertex_count());
        for i in 0..fab.cell_count() {
            assert!(fab.view(&i).is_some());
        }
    }

    #[test]
    fn penrose_neighbors_are_symmetric() {
        let fab = PenroseFabric::new(2);
        for i in 0..fab.vertex_count() {
            for &j in &fab.neighbors(&i) {
                // If j is a neighbor of i, i must be a neighbor of j.
                assert!(
                    fab.neighbors(&j).contains(&i),
                    "asymmetric edge: {} → {} but not back",
                    i,
                    j
                );
            }
        }
    }

    #[test]
    fn penrose_laplacian_step_is_stable() {
        let mut fab = PenroseFabric::new(2);
        // Set a hot spot at vertex 0.
        fab.effect(&0, &mut |v: &mut f64| *v = 100.0);
        // Run many ticks — CFL condition should keep it stable.
        for _ in 0..50 {
            fab.tick();
        }
        // All values should be finite and bounded.
        for i in 0..fab.vertex_count() {
            let v = *fab.view(&i).unwrap();
            assert!(v.is_finite(), "non-finite value at vertex {}", i);
            assert!(v >= 0.0, "negative value at vertex {}: {}", i, v);
            assert!(
                v <= 100.0 + 1e-10,
                "value exceeded initial max at vertex {}: {}",
                i,
                v
            );
        }
    }

    #[test]
    fn penrose_heat_diffuses_from_hot_spot() {
        let mut fab = PenroseFabric::new(2);
        // Find a vertex that has neighbors (diffusion needs edges).
        let center = (0..fab.vertex_count())
            .find(|i| !fab.neighbors(i).is_empty())
            .expect("no vertex has neighbors");
        fab.effect(&center, &mut |v: &mut f64| *v = 1.0);
        // Record initial state (all others zero).
        let initial_others: f64 = (0..fab.vertex_count())
            .filter(|i| *i != center)
            .map(|i| *fab.view(&i).unwrap())
            .sum();
        assert!(initial_others.abs() < 1e-15);
        // Run diffusion.
        for _ in 0..20 {
            fab.tick();
        }
        // Heat should have spread — some other vertex is now nonzero.
        let later_others: f64 = (0..fab.vertex_count())
            .filter(|i| *i != center)
            .map(|i| *fab.view(&i).unwrap())
            .sum();
        assert!(later_others > 0.0, "heat did not diffuse from hot spot");
        // Total heat is approximately conserved (explicit Euler on graph).
        let total: f64 = (0..fab.vertex_count())
            .map(|i| *fab.view(&i).unwrap())
            .sum();
        assert!(
            (total - 1.0).abs() < 0.01,
            "total heat not conserved: {}",
            total
        );
    }

    #[test]
    fn penrose_forget_clears_value() {
        let mut fab = PenroseFabric::new(2);
        fab.effect(&0, &mut |v: &mut f64| *v = 42.0);
        fab.forget(&0);
        assert!(fab.view(&0).is_none());
        assert_eq!(fab.cell_count(), fab.vertex_count()); // topology intact
    }

    #[test]
    fn penrose_positions_are_physical() {
        let fab = PenroseFabric::new(2);
        // All positions should be finite and within a reasonable range.
        for i in 0..fab.vertex_count() {
            let (x, y) = fab.position(&i).unwrap();
            assert!(x.is_finite() && y.is_finite());
            assert!(x.abs() < 100.0 && y.abs() < 100.0);
        }
    }

    #[test]
    fn penrose_laplacian_bounds() {
        let fab = PenroseFabric::new(2);
        let (min, max) = fab.laplacian_spectrum_bounds();
        assert_eq!(min, 0.0); // constant field is always eigenvalue 0
        assert!(max > 0.0);
    }

    #[test]
    fn cross_substrate_penrose() {
        let mut fab = PenroseFabric::new(2);
        cross_substrate_program(&mut fab, || 0.0_f64, true);
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    /// The trait's own words, checked against a plain list of edges.
    fn follows_the_contract<F>(
        f: &mut F,
        value: impl Fn() -> <F::Cell as CoreCell>::Value,
        is_gone: impl Fn(Option<&<F::Cell as CoreCell>::Value>) -> bool,
    ) where
        F: CoreFabric,
        F::Id: Ord + std::hash::Hash + Clone + std::fmt::Debug,
    {
        let ids: Vec<F::Id> = (0..5).map(|_| f.bind_with(value())).collect();
        let base: Vec<BTreeSet<F::Id>> = ids
            .iter()
            .map(|i| f.neighbors(i).into_iter().collect())
            .collect();
        assert!(base.iter().all(BTreeSet::is_empty));
        let mut edges = BTreeSet::new();
        let mut gone = HashSet::new();
        let mut seed = 13u64;
        for _ in 0..2000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let (op, a, b) = ((seed >> 33) % 20, (seed >> 45) % 5, (seed >> 55) % 5);
            let (a, b) = (ids[a as usize].clone(), ids[b as usize].clone());
            match op {
                0 => {
                    f.unlink_all(&a);
                    edges.retain(|(x, y)| x != &a && y != &a);
                }
                1 => {
                    f.forget(&a);
                    gone.insert(a.clone());
                }
                2 => f.tick(),
                _ => {
                    f.link(&a, &b);
                    edges.insert((a.clone(), b.clone()));
                }
            }
            for i in &ids {
                let mut got = f.neighbors(i);
                got.sort();
                let want: Vec<F::Id> = edges
                    .iter()
                    .filter(|(x, _)| x == i)
                    .map(|(_, y)| y.clone())
                    .collect();
                assert_eq!(got, want);
                assert_eq!(is_gone(f.view(i)), gone.contains(i), "{i:?}");
            }
        }
        assert_eq!(f.cell_count(), 5);
    }

    #[test]
    fn vibe_follows_the_contract() {
        follows_the_contract(&mut VibeFabric::new(), || [1; 16], |v| v.is_none());
    }

    #[test]
    fn edge_graph_follows_the_contract() {
        use quilt_edge_arch::CellState::{Dead, Sleeping};
        follows_the_contract(
            &mut EdgeGraphFabric::new(),
            || Sleeping,
            |v| v == Some(&Dead),
        );
    }

    #[test]
    fn penrose_follows_the_contract() {
        // Radius 0 keeps the starting patch small; new cells start unlinked.
        follows_the_contract(&mut PenroseFabric::new(0), || 1.0, |v| v.is_none());
    }

    #[test]
    fn vibe_view_shows_what_the_substrate_holds_after_a_tick() {
        let mut f = VibeFabric::new();
        let id = f.bind_with([100; 16]);
        f.tick();
        assert_eq!(f.view(&id), f.inner().view(id).as_ref());
    }

    #[test]
    fn diffusion_stays_bounded_around_a_new_hub() {
        let mut f = PenroseFabric::new(3);
        let hub = f.bind_with(100.0);
        for v in 0..60 {
            f.link(&hub, &v);
        }
        for _ in 0..30 {
            f.tick();
        }
        for id in 0..f.vertex_count() {
            let v = *f.view(&id).unwrap();
            assert!((-1e-9..=100.0 + 1e-9).contains(&v), "{v}");
        }
    }
}

#[cfg(test)]
mod limit_tests {
    use super::*;
    use quilt_edge_arch::CellState;

    #[test]
    fn full_edge_graph_is_reported() {
        let mut f = EdgeGraphFabric::new();
        for _ in 0..1024 {
            assert!(f.try_bind(CellState::Alive).is_some());
        }
        assert_eq!(f.try_bind(CellState::Alive), None);
        let id = f.bind_with(CellState::Alive);
        assert_eq!(f.view(&id), None);
    }

    #[test]
    fn bound_cells_have_no_tiling_position_and_huge_values_stay_finite() {
        let mut f = PenroseFabric::new(0);
        let a = f.bind_with(f64::MAX);
        let b = f.bind_with(f64::MAX);
        assert_eq!(f.position(&a), None);
        f.link(&a, &b);
        f.tick();
        assert!(f.view(&a).unwrap().is_finite());
    }
}

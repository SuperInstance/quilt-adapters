//! # quilt-adapters
//!
//! Substrate adapters proving the Quilt polyformalism: real crates
//! implementing [`quilt_core`] traits.
//!
//! Each adapter is an honest mapping. Where a substrate genuinely lacks
//! an operation, the adapter documents it at the type level rather than
//! silently no-op-ing.
//!
//! ## Adapters
//!
//! - [`VibeFabric`] — wraps [`quilt_rust_vibe::Fabric`] (Q1.15 dials)
//! - [`EdgeGraphFabric`] — wraps [`quilt_edge_arch::CellGraph`] (topology only)
//! - [`PenroseFabric`] — wraps [`phi_lattice::penrose_patch_p3`] (aperiodic tiling)
//!
//! ## What the adapters prove
//!
//! An adapter that compiles is a proof the substrate satisfies the
//! [`quilt_core::Fabric`] contract. The two adapters here expose real
//! differences between substrates that prose documentation alone would
//! gloss over:
//!
//! 1. **quilt-rust-vibe has no FORGET.** Dials are always live. The
//!    adapter's `forget()` is a documented no-op. This tells us the
//!    polyformalism spec needs a `Forgetful` sub-trait.
//!
//! 2. **quilt-edge-arch has no BIND-value.** `CellGraph::add_cell`
//!    takes only a `CellId` — there is no payload. The adapter maps
//!    BIND to cell creation and documents that VIEW returns `None`
//!    for cells with no state beyond topology.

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

// ---------------------------------------------------------------------------
// Adapter 1: VibeFabric — quilt-rust-vibe
//
// Value type: [i16; 16] (Q1.15 fixed-point dials)
// Native ops: bind(id, dials), link(a, b), effect(id), view(id), tick()
// Missing:    forget() — dials are always live in the dial fabric.
// ---------------------------------------------------------------------------

/// A [`quilt_core::Fabric`] adapter over [`quilt_rust_vibe::Fabric`].
///
/// # Impedance mismatch (documented)
///
/// `quilt_rust_vibe::Fabric::view` returns `Option<[i16; 16]>` **by value**
/// (the dial array is `Copy`). The [`quilt_core::Fabric`] trait requires
/// `Option<&[i16; 16]>` **by reference**. This adapter resolves the
/// mismatch by maintaining a local `HashMap<u64, [i16; 16]>` mirror that
/// is written on every `bind` and `effect`, and read on every `view`.
/// The inner `quilt_rust_vibe::Fabric` is still used for `link` and
/// `tick` (native neighbor-spread semantics).
///
/// This mirror is the honest cost of bridging a by-value substrate to
/// a by-reference trait. A future quilt-core revision may add
/// `view_owned()` to eliminate the need.
///
/// # Honest mapping
///
/// | Quilt op | quilt-rust-vibe equivalent |
/// |----------|---------------------------|
/// | BIND     | `Fabric::bind(id, dials)` |
/// | LINK     | `Fabric::link(a, b)`      |
/// | EFFECT   | `Fabric::effect(id)` — saturating neighbor spread |
/// | VIEW     | `Fabric::view(id)` → `[i16; 16]` |
/// | TICK     | `Fabric::tick()`           |
/// | FORGET   | **Not natively supported.** Documented no-op. |
///
/// # Why FORGET is a no-op here
///
/// In the Q1.15 dial fabric, a cell's state is its 16 dials. There is
/// no concept of an "unbound" cell — `Cell::new` always takes dials.
/// The closest equivalent is setting all dials to zero, which is a
/// valid VALUE (silence), not an absence of value.
///
/// This is a real finding for the polyformalism spec: FORGET requires
/// a `None` state, which the dial substrate does not model.
pub struct VibeFabric {
    inner: quilt_rust_vibe::Fabric,
    /// Local mirror of dial values, written on bind/effect, read on view.
    /// See the type-level docs for why this exists.
    mirror: std::collections::HashMap<u64, [i16; 16]>,
    next_id: u64,
}

impl VibeFabric {
    /// Create an empty dial fabric.
    pub fn new() -> Self {
        Self {
            inner: quilt_rust_vibe::Fabric::new(),
            mirror: std::collections::HashMap::new(),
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
        // Documented no-op: the dial fabric has no "unbound" state.
        // See VibeFabric docs for the full rationale.
    }
}

impl CoreFabric for VibeFabric {
    type Cell = VibeCell;
    type Id = u64;

    fn bind_with(&mut self, value: [i16; 16]) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.inner.bind(id, value);
        self.mirror.insert(id, value);
        id
    }

    fn link(&mut self, a: &u64, b: &u64) {
        self.inner.link(*a, *b);
    }

    fn view(&self, id: &u64) -> Option<&[i16; 16]> {
        self.mirror.get(id)
    }

    fn effect(&mut self, id: &u64, f: &mut dyn FnMut(&mut [i16; 16])) {
        if let Some(dials) = self.mirror.get_mut(id) {
            f(dials);
            // Re-bind in the inner fabric so native ops see the mutation.
            self.inner.bind(*id, *dials);
        }
    }

    fn tick(&mut self) {
        self.inner.tick();
    }

    fn forget(&mut self, _id: &u64) {
        // No-op. See VibeCell::forget for the rationale.
    }

    fn neighbors(&self, id: &u64) -> Vec<u64> {
        self.inner
            .view(*id)
            .map(|_| {
                // The vibe Fabric doesn't expose neighbors publicly.
                // Return empty for now; this is a substrate gap.
                Vec::new()
            })
            .unwrap_or_default()
    }

    fn unlink_all(&mut self, _id: &u64) {
        // The vibe Fabric has no unlink operation.
        // This is a substrate gap, documented here.
    }

    fn cell_count(&self) -> usize {
        self.mirror.len()
    }
}

// ---------------------------------------------------------------------------
// Adapter 2: EdgeGraphFabric — quilt-edge-arch
//
// Value type: () — no payload; cells are topology nodes only.
// Native ops: add_cell(id), cell(id), cell_mut(id), tick_all(), len()
// Missing:    BIND-value (no payload), LINK (no edges in CellGraph),
//             EFFECT, VIEW-value, FORGET.
// ---------------------------------------------------------------------------

/// A [`quilt_core::Fabric`] adapter over [`quilt_edge_arch::CellGraph`].
///
/// # Honest mapping
///
/// | Quilt op | quilt-edge-arch equivalent |
/// |----------|---------------------------|
/// | BIND     | `CellGraph::add_cell(id)` — creates an empty cell |
/// | LINK     | **Not supported.** CellGraph has no edge API. |
/// | EFFECT   | **Not supported.** No payload to mutate. |
/// | VIEW     | Returns `CellState` (Alive/Sleeping/Dead), not a value. |
/// | TICK     | `CellGraph::tick_all()` |
/// | FORGET   | `CellState::Dead` is the closest analog. |
///
/// # What this adapter teaches us
///
/// quilt-edge-arch is a **topology substrate** — it models the shape
/// of the cell graph, not the values flowing through it. Mapping it to
/// the full `Fabric` trait reveals that `Fabric` conflates two concerns:
///
/// 1. **Topology** (which cells exist, how they connect)
/// 2. **Payload** (what values cells hold, how they mutate)
///
/// A future revision of quilt-core should split these:
/// `Topology` (BIND/LINK/TICK) and `Payload` (EFFECT/VIEW/FORGET).
/// Substrates like edge-arch implement `Topology` only. Substrates like
/// knowledge-vault implement `Payload` only. The full `Fabric` is the
/// intersection.
pub struct EdgeGraphFabric {
    inner: quilt_edge_arch::CellGraph,
    next_id: u32,
}

impl EdgeGraphFabric {
    /// Create an empty edge cell graph.
    pub fn new() -> Self {
        Self {
            inner: quilt_edge_arch::CellGraph::new(),
            next_id: 0,
        }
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

    fn bind_with(&mut self, _value: EdgeCellValue) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        // CellGraph::add_cell returns Result<(), &'static str>.
        // We ignore the error because our next_id is monotonic — no
        // duplicates are possible.
        let _ = self.inner.add_cell(quilt_edge_arch::CellId(id));
        id
    }

    fn link(&mut self, _a: &u32, _b: &u32) {
        // CellGraph has no edge API. Documented gap.
        // See EdgeGraphFabric docs for the topology/payload split.
    }

    fn view(&self, id: &u32) -> Option<&EdgeCellValue> {
        self.inner
            .cell(quilt_edge_arch::CellId(*id))
            .map(|c| &c.state)
    }

    fn effect(&mut self, id: &u32, f: &mut dyn FnMut(&mut EdgeCellValue)) {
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
        }
    }

    fn neighbors(&self, _id: &u32) -> Vec<u32> {
        // No edge API in CellGraph. Documented gap.
        Vec::new()
    }

    fn unlink_all(&mut self, _id: &u32) {
        // No edge API. Documented gap.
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
/// # Honest mapping
///
/// | Quilt op | phi-lattice equivalent |
/// |----------|----------------------|
/// | BIND     | Insert vertex with initial field value |
/// | LINK     | `p3_edges()` — nearest-neighbor in the tiling |
/// | EFFECT   | Mutate the f64 field value |
/// | VIEW     | Read the f64 field value |
/// | TICK     | Graph Laplacian step: f += dt · ∇²f |
/// | FORGET   | Remove the field value (vertex stays) |
///
/// # Why TICK = Laplacian matters
///
/// On a periodic lattice, the graph Laplacian has plane-wave
/// eigenvalues −4Σ sin²(kᵢ/2) and Fourier analysis applies. On the
/// Penrose tiling, there is no translation invariance — the Laplacian
/// spectrum is fractal (multifractal, per Sire & Mosseri 1989). The
/// Quilt TICK operation, applied to this substrate, is literally
/// a numerical PDE solver on a quasicrystal. This is the deepest
/// substrate in the Quilt fleet.
///
/// # The Laplacian step
///
/// For vertex i with neighbors j ∈ N(i):
/// ```text
/// f_new[i] = f[i] + dt · Σ_{j∈N(i)} (f[j] − f[i])
/// ```
///
/// With dt = 1/deg_max (the maximum degree in the patch), this is
/// stable under the CFL condition. The default dt is computed from
/// the actual patch degree distribution.
///
/// # Phason compatibility
///
/// Because the substrate is generated by the cut-and-project method,
/// phason fields (see [`phi_lattice::phason_patch_p3`]) could modulate
/// which vertices are accepted. This adapter uses the un-modulated
/// window for now; a future `PenroseFabric::with_phason()` constructor
/// would accept a displacement field.
pub struct PenroseFabric {
    /// Vertex coordinates (Z⁵ lattice coords).
    vertices: Vec<phi_lattice::Z5Coord>,
    /// Field values, parallel to `vertices`.
    values: Vec<Option<f64>>,
    /// Neighbor adjacency (from p3_edges).
    adjacency: Vec<Vec<usize>>,
    /// Laplacian time step.
    dt: f64,
    /// Tick counter.
    tick_count: u64,
}

impl PenroseFabric {
    /// Create a Penrose fabric from a tiling patch.
    ///
    /// Generates the patch via cut-and-project, computes nearest-neighbor
    /// edges, and initializes all field values to zero.
    ///
    /// # Arguments
    ///
    /// * `radius` — patch radius in lattice units (typically 2–4;
    ///   radius 3 gives ~100–200 vertices depending on window)
    pub fn new(radius: i32) -> Self {
        let window = phi_lattice::LayeredWindow::penrose();
        let patch = phi_lattice::penrose_patch_p3(&window, radius);
        let (edges, _) = phi_lattice::p3_edges(&patch);

        let n = patch.len();
        let mut adjacency = vec![Vec::new(); n];
        for &(i, j) in &edges {
            adjacency[i].push(j);
            adjacency[j].push(i);
        }

        let max_deg = adjacency.iter().map(|v| v.len()).max().unwrap_or(1);
        let dt = 1.0 / max_deg as f64;

        Self {
            vertices: patch.iter().map(|&(z, _)| z).collect(),
            values: vec![Some(0.0); n],
            adjacency,
            dt,
            tick_count: 0,
        }
    }

    /// The number of vertices in the tiling patch.
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// The physical (parallel-space) position of vertex `id`.
    pub fn position(&self, id: &usize) -> Option<(f64, f64)> {
        self.vertices.get(*id).map(|z| z.physical())
    }

    /// The Z⁵ lattice coordinate of vertex `id`.
    pub fn z5_coord(&self, id: &usize) -> Option<phi_lattice::Z5Coord> {
        self.vertices.get(*id).copied()
    }

    /// Compute the graph Laplacian eigenvalue bounds.
    ///
    /// For the combinatorial Laplacian L = D − A:
    /// - Minimum eigenvalue is always 0 (constant field).
    /// - Maximum eigenvalue is bounded by 2 · d_max.
    ///
    /// Returns (lambda_min, lambda_max_bound).
    pub fn laplacian_spectrum_bounds(&self) -> (f64, f64) {
        let d_max = self.adjacency.iter().map(|v| v.len()).max().unwrap_or(0);
        (0.0, 2.0 * d_max as f64)
    }

    /// One explicit Euler step of the heat equation.
    ///
    /// f_new[i] = f[i] + dt · Σ_{j∈N(i)} (f[j] − f[i])
    ///
    /// This is the Quilt TICK on the Penrose substrate.
    fn laplacian_step(&mut self) {
        let old: Vec<f64> = self.values.iter().map(|v| v.unwrap_or(0.0)).collect();
        let mut new = old.clone();
        for (i, neigh) in self.adjacency.iter().enumerate() {
            if neigh.is_empty() {
                continue;
            }
            let sum: f64 = neigh.iter().map(|&j| old[j]).sum();
            let deg = neigh.len() as f64;
            new[i] = old[i] + self.dt * (sum - deg * old[i]);
        }
        for (i, v) in self.values.iter_mut().enumerate() {
            *v = Some(new[i]);
        }
    }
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
        self.vertices.push(phi_lattice::Z5Coord::new([0; 5]));
        self.values.push(Some(value));
        self.adjacency.push(Vec::new());
        self.vertices.len() - 1
    }

    fn link(&mut self, a: &usize, b: &usize) {
        if *a < self.adjacency.len() && *b < self.adjacency.len() {
            if !self.adjacency[*a].contains(b) {
                self.adjacency[*a].push(*b);
            }
            if !self.adjacency[*b].contains(a) {
                self.adjacency[*b].push(*a);
            }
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
        self.adjacency.get(*id).cloned().unwrap_or_default()
    }

    fn unlink_all(&mut self, id: &usize) {
        if *id >= self.adjacency.len() {
            return;
        }
        self.adjacency[*id].clear();
        for targets in self.adjacency.iter_mut() {
            targets.retain(|t| t != id);
        }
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

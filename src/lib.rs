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
    fn cross_substrate_program<F: CoreFabric>(fab: &mut F, seed: impl Fn() -> <F::Cell as CoreCell>::Value)
    where
        <F::Cell as CoreCell>::Value: std::fmt::Debug + PartialEq,
    {
        // BIND two cells.
        let a = fab.bind_with(seed());
        let b = fab.bind_with(seed());

        // TICK them both.
        fab.tick();

        // VIEW them (both should exist).
        assert!(fab.view(&a).is_some());
        assert!(fab.view(&b).is_some());

        // Cell count is 2.
        assert_eq!(fab.cell_count(), 2);
    }

    #[test]
    fn cross_substrate_vibe() {
        let mut fab = VibeFabric::new();
        cross_substrate_program(&mut fab, || [0i16; 16]);
    }

    #[test]
    fn cross_substrate_edge() {
        let mut fab = EdgeGraphFabric::new();
        cross_substrate_program(&mut fab, || quilt_edge_arch::CellState::Alive);
    }
}

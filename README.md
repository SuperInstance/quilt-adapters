# quilt-adapters

Substrate adapters proving the Quilt polyformalism: real crates implementing [`quilt-core`] traits.

Each adapter follows the `Fabric` contract: links are directed, `view` shows the current value, and a forgotten cell stays forgotten. Where a substrate lacks something, the adapter keeps it itself and says so in its docs.

## Adapters

| Adapter | Crate | Value type | Notes |
|---------|-------|-----------|-------|
| `VibeFabric` | quilt-rust-vibe | `[i16; 16]` (Q1.15 dials) | The substrate's links are undirected; direction and FORGET are kept by the adapter. |
| `EdgeGraphFabric` | quilt-edge-arch | `CellState` | Links are kept by the adapter. A forgotten cell reads `Dead`. At most 1024 cells. |
| `PenroseFabric` | phi-lattice | `f64` | A Penrose tiling patch. `tick` diffuses values along the links. |

## The point

An adapter that compiles only shows that the types fit. The tests check what the methods do, and the gaps they found in each substrate are the finding: the polyformalism spec may want sub-traits (e.g. `Forgetful` vs `Persistent` substrates).

## License

MIT

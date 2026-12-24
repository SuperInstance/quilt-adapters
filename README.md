# quilt-adapters

Substrate adapters proving the Quilt polyformalism: real crates implementing [`quilt-core`] traits.

Each adapter is an honest mapping — it documents what the substrate **can** do natively and what requires a shim. Where a substrate genuinely lacks an operation (e.g. no FORGET in quilt-rust-vibe), the adapter says so in its type-level docs rather than silently no-op-ing.

## Adapters

| Adapter | Crate | Value type | Notes |
|---------|-------|-----------|-------|
| `VibeFabric` | quilt-rust-vibe | `[i16; 16]` (Q1.15 dials) | No FORGET — dials are always live. `forget()` is a no-op by design. |
| `EdgeGraphFabric` | quilt-edge-arch | `()` (state only) | Topology-only substrate. BIND stores nothing; VIEW returns `None` for cells with no advanced tick state. |

## The point

An adapter that compiles is a proof that the substrate satisfies the trait contract. An adapter that **cannot** implement a method honestly is a finding — it tells us the polyformalism spec needs a sub-trait (e.g. `Forgetful` vs `Persistent` substrates).

## License

MIT

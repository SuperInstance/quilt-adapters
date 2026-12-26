# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0]

### Fixed

- `link`, `neighbors` and `unlink_all` now work on all three fabrics, and links are directed.
- `VibeFabric::view` reads the substrate, so ticks and native effects show. `forget` works.
- `EdgeGraphFabric::bind_with` stores the given state. A full graph is reported by the new `try_bind`.
- `PenroseFabric` diffusion stays in range after new links. Forgotten cells no longer come back on `tick`.
- Bound cells no longer report the origin as their position. Very large radii are capped at `MAX_RADIUS`.

## [0.1.0] - 2026-12-24

### Added

- Initial crates.io release.
- `VibeFabric` — adapter over `quilt-rust-vibe::Fabric`. Documents the
  by-value vs by-reference impedance mismatch (solved with a local
  dial mirror). FORGET is a documented no-op (dial fabric has no
  unbound state).
- `EdgeGraphFabric` — adapter over `quilt-edge-arch::CellGraph`.
  Maps BIND to cell creation, FORGET to CellState::Dead. Documents
  the topology/payload split finding (CellGraph has no edges, no
  payload).
- Cross-substrate generic test: same program body runs unmodified on
  both substrates — the executable proof of the polyformalism.
- 9 unit tests + 1 doctest.

[0.1.0]: https://github.com/SuperInstance/quilt-adapters/releases/tag/v0.1.0

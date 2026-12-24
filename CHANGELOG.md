# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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

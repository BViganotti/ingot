# Ingot

Ingot is a local CAD and manufacturability workbench. It ships a geometry
kernel written from scratch in Rust using only the standard library, plus a
browser Studio that renders meshes with raw WebGL and reports wall thickness,
draft, undercuts, tool reachability, and recognized manufacturing features.

## What is included

- Robust geometric predicates (adaptive floating point with exact fallback).
- Vertex welding, half-edge topology, manifold and orientation validation.
- STL (binary and ASCII) and OBJ import/export with hard parser limits.
- BVH ray casting, solid classification, signed distance queries.
- Wall-thickness analysis from inward/outward multi-ray sampling.
- Mesh booleans (union, subtract, intersect) with watertightness checks.
- DFM checks: minimum wall thickness, draft angle, undercuts, tool reach.
- Deterministic, rule-based recognition of holes, pockets, bosses, ribs, slots.
- Parametric sketch/extrude/revolve feature tree with rebuild.
- 2.5D CAM contour and pocket toolpaths, interference checks, G-code export.
- A Studio served on `127.0.0.1` with an embedded HTTP server and WebGL viewer.

## Build and run

```sh
cargo build --release
cargo test
cargo run --release -- studio
```

The Studio launcher binds to an ephemeral port on loopback, prints the tokenized
URL, and opens the default browser. Pass `--no-open` to suppress the browser.

Batch analysis is available for tests and reports:

```sh
cargo run --release -- analyze examples/parts/bracket.stl --json report.json
```

## Design principles

Soundness over speed. Every parser has explicit limits. Every geometric result
carries tolerances. Unsupported input is refused with a typed error instead of
being silently approximated. No external geometry, mesh, CAD, or rendering
engine is used.

See `docs/` for architecture, tolerances, and the analysis methods, and
`LIMITATIONS.md` for the documented envelope of the v1 kernel.

## License

MIT. See `LICENSE`.

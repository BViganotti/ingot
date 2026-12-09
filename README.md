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
URL, and opens the default browser. Pass `--no-open` to suppress the browser and
`--port N` to choose a fixed port.

Batch analysis is available for tests, reports, and scripts:

```sh
cargo run --release -- analyze examples/parts/bracket.stl
cargo run --release -- info examples/parts/bracket.stl
cargo run --release -- cam examples/parts/pocket_plate.stl --out /tmp/pocket.nc
cargo run --release -- parts
```

## Examples

```sh
cargo run --example make_parts        # regenerate examples/parts
cargo run --example analyze_part -- examples/parts/plate_hole.stl
cargo run --example boolean_demo
cargo run --example feature_tree
cargo run --example cam_demo
```

## Tests

```sh
cargo test
cargo test --release
cargo run --release -p ingot-bench
cargo run --release -p ingot-fuzz -- --iterations 10000
```

The acceptance suite covers 50 analytic thickness parts, 1,000-face booleans,
a labeled feature corpus at 95% precision/recall, 30 draft/undercut parts,
1,000 malformed parser inputs, and a 100k-triangle performance budget. The
Studio scenario is in `e2e/` and uses Playwright against the release binary.

## Documentation

- `docs/architecture.md` — crates, data flow, invariants.
- `docs/numerics.md` — tolerances, exact predicates, sampling.
- `docs/formats.md` — STL/OBJ limits and export.
- `docs/manufacturability.md` — thickness, draft, undercut, reach, features.
- `docs/cam.md` — slicing, offsets, toolpaths, interference, G-code.
- `docs/studio.md` — launcher, security, viewer, API.
- `docs/testing.md` — test layers and acceptance corpus.
- `docs/performance.md` — benchmark baseline.
- `docs/report-schema.md` — DFM JSON.
- `LIMITATIONS.md` — the documented v1 soundness envelope.

## Design principles

Soundness over speed. Every parser has explicit limits. Every geometric result
carries tolerances. Unsupported input is refused with a typed error instead of
being silently approximated. No external geometry, mesh, CAD, or rendering
engine is used.

## License

MIT. See `LICENSE`.

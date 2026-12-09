# Final report

## Summary

Ingot v0.1.0 is a local CAD and manufacturability workbench built from scratch
with the Rust standard library. It includes a robust geometry kernel, mesh
import/export, half-edge topology, BVH ray casting, signed distances, wall
thickness, validated mesh booleans, draft/undercut/reachability DFM, rule-based
feature recognition, a parametric feature tree, 2.5D CAM, and a browser Studio
with a raw WebGL viewer.

No external geometry, mesh, CAD, rendering, JSON, or HTTP library is used.

## Delivery metrics

| Metric | Value |
|---|---|
| Rust LOC (source + tests + examples + bench + fuzz) | 18,142 |
| Hand-written source including JS/CSS/HTML | ~19,300 |
| Commits | 101 |
| Tests | 328 |
| Integration test files | 38 |
| Library source files with embedded unit tests | 33 of 44 |
| `cargo build --release` warnings | 0 |
| `cargo test` / `cargo test --release` | 328 passed, 0 failed |
| Studio E2E | 1 Playwright scenario passed |
| Fuzz | 10,000 iterations, 0 panics |
| Repository | https://github.com/BViganotti/ingot |

Coverage is not instrumented with an external coverage crate or tool, because
the project deliberately has no external crates. Coverage is tracked as module
and acceptance coverage: 33 of 44 library source files contain embedded unit
tests, and 38 cross-crate files exercise every public subsystem plus the
acceptance corpus. The remaining source files are re-export, asset, or small
entry-point modules exercised by the integration suite.

## Acceptance evidence

| Requirement | Result |
|---|---|
| Wall thickness within 0.01 mm on 50 analytic parts | Passed: hollow boxes, rectangular shells, tubes, plates with holes |
| 1,000-face booleans watertight, volume error <0.1% | Passed: 1,024-triangle cylinder minus 512-triangle cylinder |
| Feature precision and recall ≥95% | Passed on holes, pockets, bosses, ribs, slots, and negatives |
| Draft/undercut correct on 30 known pulls | Passed: 15 parts × 2 pull directions |
| 100k triangles analyzed under 5 s | Passed in release; full DFM measured at ~0.29 s |
| 1,000 malformed STL/OBJ inputs fail cleanly | Passed: no panic, bounded work |
| Studio heatmap/DFM/cross-section/undercut demo | Passed in Playwright against the release binary |
| No external kernel, mesh, CAD, or rendering library | Policy test over all manifests |
| No CI or workflow files | Policy test |
| README, LICENSE, CHANGELOG, docs, examples, fuzz, bench | Present |

## Benchmarks

Release run on an Apple Silicon macOS laptop, single-threaded:

```text
orient2d exact/fallback             433.887ms 2000000 it
BVH build (100k tris)                 6.966ms 32767 nodes
BVH ray cast (100k tris)             66.722ms 200000 it
thickness 20000 samples             128.708ms min=94.86
full DFM (100k tris)                288.816ms 0 features
boolean subtract (1000 faces)        50.514ms 18880 tris
CAM pocket toolpath                 651.958µs 48 segments
```

The 100k-triangle mesh is a 49,954-vertex, 99,904-triangle sphere.

## What works

- Exact `orient2d`/`orient3d` with dyadic bigint fallback.
- Deterministic welding, half-edge topology, manifold and orientation checks.
- Bounded binary/ASCII STL and OBJ import/export.
- Arena BVH with watertight ray/triangle intersection and closest point.
- Point classification with winding fallback for grazing rays.
- Analytic and tessellated signed distance queries and grid sampling.
- Area-stratified multi-ray wall thickness with per-face heatmap.
- BSP union/subtract/intersect with coplanar handling, T-junction repair,
  ear-clipping triangulation, and independent watertight validation.
- Draft, undercut, cylindrical tool reachability, and min feature size.
- Deterministic recognition of holes, pockets, bosses, ribs, and slots.
- Constrained sketches, extrude/revolve, feature tree, and parametric rebuild.
- 2.5D slicing, validated polygon offsets, pocket/contour paths, interference,
  and G-code.
- Loopback tokenized HTTP server, embedded assets, and a live WebGL Studio.

## Gaps and limitations

- The model is a triangle mesh. There is no B-rep, NURBS, STEP, IGES, assembly,
  fillet, or shell modeling.
- BSP booleans require closed oriented two-manifold input. Thin features near
  the split epsilon and some near-degenerate coplanar cases are refused.
- Wall thickness is directional multi-ray, not a medial-axis/rolling-ball field.
- Feature recognition is limited to the documented axis-aligned interior
  feature envelope; edge-touching features can be missed.
- DFM uses one explicit pull direction; side actions/sliders are not modeled.
- CAM is 2.5D with one outer loop plus holes. It is a preview, not a machine
  post-processor or material-removal simulation.
- The Studio is single-user and non-persistent; authentication is a loopback
  token.
- The server handles requests sequentially to keep concurrency bounded.
- Coverage is measured by module/acceptance coverage rather than an external
  line-coverage tool.

The full envelope and refusal behavior are in `LIMITATIONS.md` and the `docs/`
pages. No unsupported geometry is silently approximated.

## Reproduce

```sh
cargo build --release
cargo test --release
cargo run --release -p ingot-bench
cargo run --release -p ingot-fuzz -- --iterations 10000
cargo run --release -- studio
```

Studio end-to-end:

```sh
cd e2e && npm install && npx playwright test
```

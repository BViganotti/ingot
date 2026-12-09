# Testing

## Running

```sh
cargo test
cargo test --release
cargo run --release -p ingot-bench
cargo run --release -p ingot-fuzz -- --iterations 10000
```

## Layers

### Unit tests

Each crate tests its own invariants: vector/matrix identities, predicate
antisymmetry, weld idempotence, half-edge Euler characteristic, BVH versus brute
force, parser round trips, boolean volume identities, thickness analytic parts,
feature rules, sketch constraints, offset collapse, and G-code formatting.

### Analytic acceptance tests

`tests/` contains the cross-crate acceptance suite:

- `acceptance_thickness.rs`: 50 generated parts against known wall thickness,
  0.01 mm tolerance.
- `acceptance_boolean.rs`: 1,000+ face booleans, watertight output, volume error
  below 0.1%.
- `acceptance_features.rs`: labeled holes/pockets/bosses/ribs/slots corpus,
  95% precision and recall.
- `acceptance_dfm.rs`: 30 draft/undercut classifications with known pulls.
- `acceptance_performance.rs`: 100k-triangle DFM under 5 seconds in release.
- `malformed.rs`: 1,000 mutated STL/OBJ buffers, no panic.
- `http_api.rs`: Studio auth, JSON, error contracts.
- `property_predicates.rs`, `property_mesh.rs`, `property_boolean.rs`,
  `json_contract.rs`, `model_cam.rs`, `robustness.rs`.

### Fuzzing

The fuzz binary is deterministic: a seed drives byte-soup and structured
mutations of STL, OBJ, and JSON, plus random mesh/ray/SDF queries. Every case is
wrapped in `catch_unwind`; any panic is counted and exits non-zero. No external
fuzzing runtime is required.

### Studio end-to-end

`e2e/` contains Playwright scenarios against a locally launched Studio. The
scenario loads the bracket, checks that the heatmap and DFM report appear, moves
the cross-section, highlights an undercut, and generates a toolpath.

## What is not used

There is no external test oracle, no downloaded reference model, no commercial
kernel, and no mesh library. Reference values are analytic: box volumes, cylinder
and tube formulas, plate-minus-hole areas, and explicit boolean identities.

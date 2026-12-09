# Verification checklist

This document records how the v1 Definition of Done was verified.

## Build

```sh
cargo build --release
```

Expected: success with zero warnings. The workspace forbids `unsafe_code` and
inherits the workspace lint configuration in every crate.

## Tests

```sh
cargo test
cargo test --release
```

The suite includes unit tests in every crate and the cross-crate acceptance
tests in `tests/`.

## Acceptance evidence

| Requirement | Evidence |
|---|---|
| Thickness within 0.01 mm on 50 analytic parts | `tests/acceptance_thickness.rs` |
| 1,000-face booleans watertight, volume error <0.1% | `tests/acceptance_boolean.rs` |
| Feature precision and recall ≥95% | `tests/acceptance_features.rs` |
| Draft/undercut correct on 30 known pulls | `tests/acceptance_dfm.rs` |
| 100k triangles analyzed under 5 s | `tests/acceptance_performance.rs` (release) |
| 1,000 malformed STL/OBJ inputs fail cleanly | `tests/malformed.rs` |
| Studio loads, heatmap, cross-section, report, undercut | `e2e/studio.spec.js` |
| Studio CAM preview and G-code | `e2e/studio.spec.js` + `tests/studio_api.rs` |
| No external kernel/library | `Cargo.toml` files contain only path dependencies |
| No CI workflow | `.github/workflows` does not exist |

## Fuzz

```sh
cargo run --release -p ingot-fuzz -- --iterations 10000
```

A panic count other than zero exits non-zero. The harness covers byte soup,
structured mutations, random rays, closest points, classification, and SDF.

## Studio manual smoke test

```sh
cargo run --release -- studio --no-open
```

Open the printed tokenized URL, select each part, run analysis, move the clip
slider, click a feature and an undercut highlight, and generate both CAM
operations.

## Repository

- `LICENSE`, `README.md`, `CHANGELOG.md`, `LIMITATIONS.md`, `FINAL_REPORT.md`.
- `docs/`, `examples/`, `tests/`, `fuzz/`, `bench/`, `e2e/`.
- No `AGENTS.md`, `.claude/`, skills, workflow files, or CI configuration.
- Local planning files remain ignored by `.gitignore`.

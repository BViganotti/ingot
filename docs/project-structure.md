# Project structure

```text
Cargo.toml                 workspace and root launcher package
src/
  main.rs                  CLI / Studio launcher
  lib.rs                   re-exports for integration tests and examples
crates/
  ingot-math/              vec, mat, exact, predicates, interval, tolerance
  ingot-mesh/              mesh, halfedge, manifold, bvh, stl, obj, primitives
  ingot-field/             raycast, sdf, thickness
  ingot-bool/              arrangement, boolean, classify
  ingot-dfm/               draft, undercut, reach, features, report
  ingot-model/             sketch, feature, rebuild
  ingot-cam/               toolpath, interference, gcode
  ingot-json/              value, parser, serializer
  ingot-studio/            server, parts, embedded assets
    assets/                index.html, app.js, style.css
assets/                    workspace-level asset directory
docs/                      architecture and method documentation
examples/                  runnable examples and generated STL parts
tests/                     cross-crate acceptance and property tests
fuzz/                      deterministic fuzz harness
bench/                     deterministic benchmark suite
e2e/                       Playwright Studio scenario
```

## Dependency direction

```text
math <- mesh <- field <- dfm
                 ^        ^
                 |        |
               bool <-----+
                 ^
                 |
               model <- studio -> cam
                 ^                 ^
                 +----- json <-----+
```

There are no cycles and no external crates. `ingot-studio` depends on the
kernel and JSON; `ingot-cam` depends on field for point classification.

## Where to change things

- New predicate or transform: `ingot-math`.
- New mesh format: `ingot-mesh/src/<format>.rs` plus limits and tests.
- New DFM rule: `ingot-dfm`, with an acceptance corpus entry.
- New CAM operation: `ingot-cam/toolpath.rs` plus an interference test.
- New Studio view: `assets/` plus a Playwright assertion.
- New part: `ingot-studio/src/parts.rs`, tests, and regenerated STL.

## Build artifacts

`target/` is ignored. Example STL and G-code files are intentionally checked in
because they are deterministic and small enough to serve as fixtures.

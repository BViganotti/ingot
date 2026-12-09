# Benchmark record

Command:

```sh
cargo run --release -p ingot-bench
```

Host: Apple Silicon macOS, single-threaded, Rust stable, release profile.
This file records a representative run; absolute numbers vary by machine.

```text
# Ingot benchmark suite
case                                       time     detail
------------------------------------------------------------
orient2d exact/fallback             407.862ms 2000000 it, checksum=-16384
mesh: 49954 vertices, 99904 triangles
BVH build (100k tris)                 6.842ms 32767 nodes
BVH ray cast (100k tris)             60.207ms 200000 it, hits=200000
thickness 20000 samples             125.156ms  min=94.86
full DFM (100k tris)                276.989ms 0 features
boolean subtract (1000 faces)        47.803ms 18880 tris
CAM pocket toolpath                 663.042µs 48 segments
```

## Notes

- The 100k-triangle mesh is a UV sphere with 49,954 vertices and 99,904
  triangles.
- The thickness run uses 20,000 area-stratified samples and multi-ray probing.
- The full DFM run adds draft, undercut, reachability, and feature recognition.
- The boolean case subtracts a 512-triangle cylinder from a 1,024-triangle
  cylinder and validates the watertight result.
- The CAM case slices a pocketed plate and generates a pocket clearing path with
  a 1.5 mm tool.

The release acceptance test enforces a 5-second budget for the 100k-triangle DFM
case. The observed time is well inside that budget.

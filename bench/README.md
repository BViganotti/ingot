# Benchmarks

```sh
cargo run --release -p ingot-bench
cargo run --release -p ingot-bench -- --quick
```

The suite measures:

- exact/fallback 2D orientation;
- BVH build on a 100k-triangle sphere;
- BVH ray casting;
- wall-thickness sampling;
- the full DFM pipeline on the same mesh;
- a 1,000-face boolean subtract;
- pocket toolpath generation.

Output is a fixed-width table; numbers are machine dependent. `docs/benchmarks.md`
records a representative run. The suite has no external benchmark framework and
does not use the network.

# Performance

Benchmarks are deterministic and run with the standard library only:

```sh
cargo run --release -p ingot-bench
```

Reference numbers on an Apple Silicon laptop, single-threaded:

| Case | Time | Detail |
|---|---:|---|
| orient2d with exact fallback | ~0.4 s | 2,000,000 checks |
| BVH build, 100k triangles | ~7 ms | 32,767 nodes |
| BVH ray cast, 100k triangles | ~60 ms | 200,000 rays |
| Thickness, 20k samples | ~190 ms | 100k-triangle sphere |
| Full DFM, 100k triangles | ~0.8 s | 20k samples |
| Boolean subtract, 1,000 faces | ~48 ms | 18,880 output triangles |
| Pocket toolpath | <1 ms | 48 segments |

The 100k-triangle acceptance test uses a 5-second budget in a release build.
The number is measured on the analysis path, not on rendering.

## Design choices

- BVH traversal uses a heap stack, not recursion.
- BSP trees use an arena and explicit work stacks, so convex meshes with many
  distinct face planes cannot overflow the call stack.
- Splitting allocates only polygons that are actually produced; every stage is
  bounded by node, polygon, depth, and arity limits.
- Thickness uses area-stratified sampling rather than every triangle for large
  meshes; the sample count is explicit in the result.
- The Studio serves sequentially and renders independently in the browser.

## Known costs

Booleans are the most expensive operation. BSP splitting can produce many
polygons for non-convex input, and the T-junction repair and ear clipping add
work proportional to output size. This is intentional: the kernel validates the
output rather than trading soundness for speed.

# Architecture

Ingot is a Cargo workspace with a small number of focused crates. The root
crate re-exports the kernel and provides the launcher/batch binary.

```text
ingot-math   vectors, matrices, frames, intervals, tolerances, robust predicates
ingot-mesh   indexed meshes, welding, half-edge topology, manifold checks, BVH,
             STL/OBJ import and export, analytic primitives
ingot-field  ray casting, point classification, signed distance, thickness
ingot-bool   BSP polygon arrangement and validated mesh booleans
ingot-dfm    draft, undercut, reachability, feature recognition, DFM report
ingot-model  constrained sketches, extrude/revolve, ordered feature tree
ingot-cam    2.5D slicing, polygon offsets, toolpaths, interference, G-code
ingot-json   bounded JSON value/parser/serializer
ingot-studio loopback HTTP server, part library, embedded WebGL Studio
```

## Data flow

The canonical geometry type is an indexed triangle mesh:

```text
positions: Vec<Vec3>
triangles: Vec<[u32; 3]>
```

All importers build this representation, weld duplicate vertices, remove
degenerate triangles, and then validate it. Half-edge topology is derived on
demand and never becomes a second source of truth.

```text
STL / OBJ -> Mesh -> weld -> HalfEdgeMesh -> ManifoldReport
                         \-> Bvh -> ray/closest queries
                                     \-> SDF, thickness, undercut, reach
Mesh + Mesh -> BSP arrangement -> watertight check -> BooleanResult
FeatureTree -> sketch -> extrude/revolve -> boolean rebuild -> Mesh
Mesh -> slice -> offset -> toolpath -> interference -> G-code
```

## Invariants

- Every analytic public operation either returns a typed error or a result that
  has been re-checked. Booleans and rebuilds never claim watertightness without
  the independent edge-incidence check.
- Parsers allocate only after a limit check. The declared triangle count in a
  binary STL is not trusted for allocation or indexing.
- Geometric tolerances are explicit values in options or results. No DFM
  number is produced without recording the tolerance or sampling method.
- The Studio is a presentation layer. All analysis runs in the Rust kernel and
  is returned as JSON; the browser does not invent measurements.

## Concurrency

The kernel is single-threaded and deterministic. The Studio accepts loopback
HTTP connections sequentially, which keeps memory bounded and avoids shared
mutable state. The browser may render continuously while requests are idle.

## Dependency policy

There are no external crates. JSON, HTTP, WebGL shaders, binary/ASCII mesh
formats, linear algebra, and polygon operations are implemented in the
workspace. The only build tools required are a stable Rust toolchain and a
modern browser.

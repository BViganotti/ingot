# Changelog

All notable changes to Ingot are documented here. The format follows
Keep a Changelog and the project uses semantic versioning.

## [0.1.0] - 2026-12-09

### Added

- Cargo workspace with a standard-library-only geometry kernel.
- Math primitives, affine transforms, frames, intervals, explicit tolerances.
- Robust `orient2d`/`orient3d` predicates with exact dyadic bigint fallback.
- Indexed mesh, deterministic vertex welding, compact and degenerate cleanup.
- Half-edge topology, boundary loops, face adjacency, connected components.
- Manifold, orientation, Euler, and independent watertightness checks.
- Binary/ASCII STL and OBJ import/export with hard limits and typed errors.
- Analytic primitives: box, tetrahedron, cylinder, frustum, cone, sphere,
  torus, hollow box, tube, plate with hole, pocket, boss, and rib.
- BVH build, ray casting, all-hits queries, closest point, and overlap queries.
- Ray casting, point classification with winding tie break, and SDF sampling.
- Wall-thickness analysis with area-stratified multi-ray sampling and heatmap.
- BSP polygon arrangement with arena storage and bounded work stacks.
- Union, subtract, and intersect with coplanar handling, T-junction repair,
  ear-clipping triangulation, and independent watertight validation.
- Draft angle, undercut visibility, tool reachability, and minimum feature size.
- Rule-based feature recognition for holes, pockets, bosses, ribs, and slots.
- Aggregated DFM report with per-face arrays and deterministic JSON.
- Constrained sketch solver (distance, horizontal, vertical, coincident,
  equal length, radius, fixed points).
- Extrude and revolve, ordered feature tree, and deterministic rebuild.
- 2.5D slicing, polygon offset validation, contour/pocket toolpaths,
  interference checks, and deterministic G-code.
- Embedded loopback HTTP server with random token and bounded HTTP parser.
- Original WebGL Studio: orbit/pan/zoom, thickness heatmap, clipping plane,
  feature/undercut/draft highlights, pull-direction gizmo, DFM report, CAM
  preview, G-code download, and part library.
- Analytic, property, malformed-input, acceptance, and Studio end-to-end tests.
- Deterministic fuzz harness and benchmark suite.
- Examples, generated example parts, documentation, and limitations.

### Security

- Studio binds only to `127.0.0.1`, requires a random token, caps header and
  body sizes, and serves assets from compile-time strings.
- Parsers enforce byte, vertex, face, line, nesting, and recursion limits.

### Known limitations

See `LIMITATIONS.md` for the exact v1 envelope. Booleans, feature recognition,
thickness, and CAM all refuse unsupported input rather than approximating it.

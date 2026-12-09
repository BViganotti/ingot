# Data model

## Mesh

```rust
pub struct Mesh {
    positions: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}
```

The mesh is the single source of geometric truth. It is validated on
construction and at the entry of expensive operations. A mesh can be flipped,
welded, compacted, transformed, and checked for closedness.

## Topology

`HalfEdgeMesh` is derived, not stored in the mesh. Each half-edge has an origin,
twin, next, previous, and face. Boundary loops are extracted from half-edges with
no twin. Non-manifold and inconsistent orientation counts are part of the derived
structure.

## Spatial index

`Bvh` stores an arena of nodes, a triangle order, and the source triangle count.
Queries take the mesh explicitly, so the index never owns a second copy of the
geometry. Ray hits carry the triangle id, `t`, point, barycentric weights, normal,
and front-face flag.

## Thickness

`ThicknessResult` holds per-sample measurements and a per-face array. A sample
records face id, position, normal, curvature proxy, thickness, and the direction
that produced the minimum. Statistics record percentiles, threshold counts,
validity, tolerance, and trust.

## DFM

`DfmReport` composes thickness, draft, undercut, reach, feature, and issue data.
`to_json` is the interchange form. The JSON includes per-face arrays needed by
the viewer; the viewer never recomputes a measurement.

## Model

`Sketch` stores 2D points, lines, circles, constraints, and fixed flags.
`ShapeKind` stores an extrude or revolve parameterization. `FeatureTree` is an
ordered list of `Feature` records with an operation, shape, and enabled flag.
`RebuildResult` records the final mesh, per-step triangle/volume values, and
warnings.

## CAM

`Toolpath` stores typed segments (`Rapid`, `Plunge`, `Cut`), levels, lengths,
bounds, and warnings. `PathSegment` points are world-space `Vec3`. Interference
is a separate result with gouge samples and minimum clearance.

## Errors

Every crate has a typed error enum. Errors implement `Display` and
`std::error::Error`. Public operations never panic for malformed or unsupported
input; they return the relevant variant. Parser errors include line numbers where
possible, and geometry errors include the failing condition rather than a generic
message.

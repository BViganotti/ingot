# Parametric model

## Sketches

A sketch is a 2D frame plus points, line segments, circles, constraints, and a
fixed-point mask. Supported constraints:

- distance between two points;
- horizontal and vertical between two points;
- coincident points;
- equal length between two point pairs;
- radius of a circle;
- fixed points.

The solver is iterative projection. Each constraint computes a residual and
moves the least-constrained points. Fixed points are never moved. The solver
stops when the maximum residual is below `scale * 1e-10`, and returns
`SketchError::Unsolved` if the residual is still above `scale * 1e-7` after 200
iterations. Conflicting fixed constraints therefore fail rather than returning a
wrong sketch.

## Profiles

`Sketch::loops` walks the line graph and requires every vertex to have degree 2.
Open or branching sketches are refused. Circles are converted to polygons with
a caller-selected segment count at profile resolution time, so the same sketch
can be extruded at different tessellation levels.

## Extrude

A single closed profile is oriented counter-clockwise, triangulated with ear
clipping, and extruded along the sketch frame's local Z. Side quads are generated
with a consistent winding; the result is welded, degenerate faces are removed,
and closedness is checked. Concave profiles are supported.

Multiple disjoint profiles are refused; a hole is modeled as a subtract feature,
not as a multi-loop cap.

## Revolve

A single profile is swept around the sketch frame's local Y axis. The profile
must lie strictly away from the axis (`x > 0`). Full 360-degree sweeps are closed
without caps; partial sweeps add planar caps. The result is welded and checked
for closedness. Profiles that cross the axis are refused.

## Feature tree

A `FeatureTree` is an ordered history:

```text
base -> add/subtract/intersect -> add/subtract/intersect -> ...
```

The first enabled feature must have `FeatureOp::Base`. Later features build their
own shape and are combined with the current mesh using the validated boolean
kernel. Disabled features are skipped. Every step records its triangle count and
volume; the result records warnings, including a non-watertight rebuild.

Rebuild is deterministic. Changing a sketch dimension, circle radius, height,
revolve angle, or segment count and calling `rebuild` produces a new mesh without
any cached state.

## Example

```rust
let mut tree = FeatureTree::plate_with_hole(Vec2::new(40.0, 30.0), 6.0, 4.0)?;
if let ShapeKind::Extrude { sketch, .. } = &mut tree.features[1].shape {
    sketch.circles[0].radius = 6.0;
}
let rebuilt = tree.rebuild()?;
```

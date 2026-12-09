# Manufacturability analysis

## Wall thickness

For each selected surface sample the analyzer casts a set of inward rays:

- the primary ray is the inward face normal;
- additional rays fan out in a cone; the cone half-angle grows with local
  normal variation (a curvature proxy);
- the first hit on an opposite-facing surface is accepted;
- the reported thickness is the shortest valid hit plus the start offset.

Samples are selected by surface area, so large flat faces are not
over-represented. `ThicknessResult` contains per-face values, per-sample values,
percentiles, the threshold count, the tolerance, and the method string.

The 50-part analytic corpus checks hollow boxes, rectangular shells, tubes, and
plates with holes against known wall dimensions with a 0.01 mm tolerance.

## Draft

Draft is measured relative to an explicit pull direction:

```text
draft_angle = 90 degrees - angle(face_normal, pull)
```

- A face parallel to the pull has 0 degrees.
- A face pointing toward the pull has 90 degrees.
- A face pointing away has negative draft and is back-facing.

The report includes per-face angles, offending faces, offending area, and
minimum/mean/maximum angles. Back-facing faces are always offending.

## Undercuts

A face is an undercut when it cannot be released along the pull:

- back-facing faces are immediate undercuts;
- other faces are tested by a ray from just outside the surface along the pull;
  a hit means another part of the solid blocks release.

The report includes face ids, area, reason, and a total ratio.

## Tool reachability

The reachability check sweeps a cylindrical cutter along the pull. It tests the
tool centerline plus eight points on the tool circle. A face is blocked when any
of those rays intersects the part. This is a conservative check: it may reject a
reachable wall that can be approached from the side, but it does not claim
reachability that was not verified.

## Feature recognition

Recognition is deterministic and rule based:

1. Group adjacent faces whose normals agree within 20 degrees.
2. Planar patches are tested for horizontal interior elevation or depression.
3. Cylindrical patches are fitted with a covariance axis and a least-squares
   circle. Concave cylinders become holes.
4. Footprint aspect ratio separates pockets from slots and bosses from ribs.
5. Patches touching the part's lateral envelope are treated as base surfaces,
   not features.

The labeled corpus covers holes, pockets, bosses, ribs, slots, plus plain and
curved negatives. Precision and recall are asserted at 95% in the acceptance
tests.

## Report

`DfmReport::to_json` is the stable interchange format for the Studio and batch
tools. It includes the mesh-independent measurements, per-face arrays for
heatmap and highlight rendering, feature records, and typed issues with severity,
value, and limit.

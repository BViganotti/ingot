# Feature recognition rules

Recognition is deterministic. It never uses training data, learned weights, or
an external oracle. The implementation is in `crates/ingot-dfm/src/features.rs`.

## Patch segmentation

Adjacent faces whose normals agree within `normal_group_deg` (default 20°) are
grouped into a patch. The patch records area, area-weighted normal, centroid,
bounds, and its pull-coordinate range. A patch is planar when every face normal
agrees with the patch normal within `planar_deg` (default 10°).

## Cylinders and holes

For a non-planar patch the covariance of its face normals is computed. A
cylinder is accepted when the smallest eigenvalue is at most 2% of the largest.
The axis is the smallest eigenvector. Vertices are projected to the plane
perpendicular to the axis and a circle is fitted by least squares (Kasa). The
fit is rejected when the RMS radial error exceeds `max(0.04 * radius, 0.05)`.

The signed area-weighted dot product of face normal and radial direction decides
concavity:

- normals point toward the axis: concave cylinder, candidate hole;
- normals point away: convex cylinder, treated as boss geometry and recognized
  from its top face instead.

A hole is accepted when its diameter and depth exceed the configured minimums.
The depth is measured along the fitted axis, not along the pull.

## Planar features

A planar patch is a candidate when:

- its normal points along the pull (`dot > 0.9`);
- it does not touch the part's lateral envelope (base surfaces are excluded);
- its neighbors are all below it (elevated) or all above it (depressed);
- the elevation/depression exceeds `min_height`;
- its area exceeds `min_area`.

An elevated patch becomes a **boss** or **rib**; a depressed patch becomes a
**pocket** or **slot**. The footprint is measured in the plane perpendicular to
the pull. An aspect ratio above 2.5 selects the elongated class (slot or rib).

## Deliberate exclusions

- Base top faces and faces touching the part's outer envelope are not features.
- Convex cylinder side walls are not emitted as bosses; the boss top face is.
- Freeform, nested, compound, and edge-touching features are outside the v1
  envelope and are documented in `LIMITATIONS.md`.

## Precision and recall

The labeled acceptance corpus contains holes, pockets, bosses, ribs, slots, a
plain box, and a sphere. Precision and recall must both be at least 95%. The test
counts a true positive when the expected class is present, and counts every other
emitted feature as a false positive.

## Confidence

Each feature carries a confidence in `[0,1]`. Cylinder features combine fit
quality with a base score; planar features report a conservative rule-match
score. Confidence is informational; it is not a probability and is not used to
hide an uncertain feature.

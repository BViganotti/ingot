# 2.5D CAM

## Slicing

A horizontal plane intersects each mesh triangle and produces one or more line
segments. Endpoints are welded with a spatial hash, segments are deduplicated,
and the graph is walked into closed loops. Loops with a vertex degree other than
two are rejected as open contours.

The largest loop is oriented counter-clockwise (the outer boundary). Other loops
are oriented clockwise and treated as holes/islands. Disjoint outer profiles are
outside the documented 2.5D envelope.

## Offsets

`offset_polygon` moves each directed edge along its left normal and intersects
consecutive offset lines. Collinear vertices are removed first. The result is
rejected when:

- the offset collapses below three vertices;
- the polygon orientation flips;
- any vertex comes closer than `|distance|` to the original boundary.

This prevents a collapsed inward offset from producing a small square on the
wrong side of the original boundary.

## Toolpaths

Two operations are implemented:

- **Contour**: offset the outer boundary away from the material by the tool
  radius, at each Z level.
- **Pocket**: use the hole loops in the cross-section, offset into the void by
  the tool radius, then repeat with the stepover until the region collapses.

Levels are generated from the top of the mesh downward by `stepdown`, clamped
above the bottom to avoid a coplanar slice. Each pass has an explicit rapid,
plunge, closed cut, and retract. The toolpath records cutting length, rapid
length, levels, bounds, and warnings.

## Interference

The checker samples each cutting/plunge segment. A sample is a gouge when:

- the point is strictly inside the solid; or
- the nearest surface is a vertical wall closer than the tool radius; or
- the nearest surface above the tool tip is closer than the tool radius.

Material below the tool tip is treated as already removed, and a horizontal
floor at the tip is the surface being cut, not a gouge. This matches a flat end
mill in 2.5D and avoids false positives on pocket floors.

## G-code

G-code is deterministic: `G21`, `G90`, `G17`, spindle on, rapid/cut/plunge moves,
spindle off, `M30`. Coordinates are written with a configurable number of
decimals. The export is a preview, not a post-processor: it does not model
machine acceleration, tool changes, fixtures, or coolant.

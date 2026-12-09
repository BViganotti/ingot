# Mesh booleans

## Algorithm

Each input mesh is converted to convex planar polygons (the source triangles),
and a BSP tree is built with the first polygon's plane at each node. Polygons are
split with an explicit epsilon. Clipping removes the parts of one solid that lie
inside the other, using the standard union/subtract/intersection sequences.

The tree is stored in an arena and traversed with explicit heap work stacks.
A convex 1,000-face cylinder is a deep chain of distinct face planes; a recursive
implementation would be a stack hazard. The iterative design supports that input
while node, depth, polygon, and arity limits remain enforced.

## Coplanar handling

A polygon exactly on a split plane is routed to `coplanar_front` or
`coplanar_back` based on the normals. Both lists are retained by the node during
construction. During clipping, coplanar-front polygons follow the front branch
and coplanar-back polygons follow the back branch. This is the standard BSP CSG
rule and is what makes face-to-face unions and subtractions close.

## T-junction repair

Splitting one polygon can introduce a vertex in the middle of a neighboring
polygon's edge. The output would then have a crack even though its volume is
correct. Before triangulation, every long edge is split at any output vertex that
lies on it. A spatial hash finds unique vertices and an x-sorted candidate index
keeps the repair practical.

## Triangulation

Repaired polygons may contain collinear boundary vertices. A fan from vertex 0
would discard them and reintroduce a crack. The output uses ear clipping with
an explicit orientation sign and an area tolerance, so boundary vertices are
preserved in the final triangles.

## Validation

Before returning, the boolean output is checked without the BSP:

- every undirected edge has exactly two incident triangles;
- every directed edge appears once, so orientation is consistent;
- signed volume is positive;
- diagnostics are attached to the result.

If validation fails, the API returns `BooleanError::NonWatertightOutput` with
the diagnostics. It never returns a mesh labeled watertight when the check
failed. `BooleanOptions::validate = false` is an explicit opt-out for diagnostics
work, and the result still carries the `watertight` flag.

## Envelope

Closed, outward-oriented two-manifold input is required. Self-intersecting,
open, or non-manifold input is refused. Very thin features near the split
epsilon can be refused. See `LIMITATIONS.md`.

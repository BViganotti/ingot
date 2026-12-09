# Glossary

**Half-edge** — a directed edge with a twin, next, previous, and face. Used for
adjacency, boundary loops, and manifold checks.

**Manifold** — a mesh where every edge has exactly two incident faces and every
vertex neighborhood is a disk. Ingot's validator also checks orientation and
positive volume.

**Watertight** — closed, two-manifold, consistently oriented outward, positive
volume. The boolean and rebuild paths use an independent incidence check.

**Weld** — merge positions within a tolerance. STL has no shared indices, so
importers weld.

**BVH** — bounding volume hierarchy. An arena of boxes over triangles used for
ray casting and closest-point queries.

**SDF** — signed distance field. Negative inside, positive outside. Ingot samples
an exact closest-triangle distance and a robust inside/outside sign.

**Multi-ray thickness** — shortest distance to the opposite surface along the
inward normal plus a curvature-adjusted cone of directions.

**Pull direction** — the direction a mold half moves to release the part.

**Draft angle** — `90° - angle(face_normal, pull)`. A vertical wall has zero
draft; a face pointing away has negative draft.

**Undercut** — a face that cannot be released along the pull, either because it
is back-facing or because another part of the solid occludes it.

**Patch** — a connected set of faces with similar normals. The feature
recognizer fits planes and cylinders to patches.

**BSP** — binary space partition. Ingot uses it to split polygons and classify
inside/outside for booleans.

**Coplanar** — lying on the split plane within epsilon. Coplanar handling is the
part of boolean CSG most sensitive to numerical policy.

**T-junction** — a vertex in the middle of a neighboring edge, which leaves a
crack if not repaired before triangulation.

**Ear clipping** — polygon triangulation that removes one convex ear at a time.
Ingot uses it so collinear boundary vertices are preserved.

**Feature tree** — an ordered history of base/add/subtract/intersect features
whose meshes are rebuilt from parameters.

**Contour** — a 2.5D toolpath around the outer boundary.

**Pocket** — a 2.5D toolpath clearing a hole loop in the cross-section.

**Gouge** — a toolpath point that intrudes into the final part beyond the tool
radius.

**CAM** — computer-aided manufacturing. Ingot's CAM is a 2.5D preview, not a
machine controller.

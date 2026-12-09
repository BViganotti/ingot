# Design decisions

## Triangle mesh, not B-rep

A triangle kernel can be implemented honestly with the standard library and can
be validated by independent edge incidence. A B-rep/NURBS kernel would require a
much larger surface-intersection and tolerance story; claiming one without that
work would be false. The mesh kernel is the product's actual geometry truth.

## Exact predicates via dyadic bigints

The static floating-point filter handles almost every call. The fallback converts
finite `f64` coordinates to exact integer multiples of a common power of two and
evaluates the determinant with a sign-magnitude bigint. This avoids a
floating-point ambiguity without an external exact-arithmetic crate. The
exponent spread is bounded, and the refusal is typed.

## Iterative BSP with an arena

A convex mesh creates a deep BSP chain, one level per distinct face plane. A
recursive tree would put a 1,000-face input near the host stack limit. An arena
plus heap work stacks keeps the same algorithm while making the depth limit a
resource limit rather than a crash risk.

## T-junction repair before triangulation

BSP clipping splits polygons and leaves vertices on neighboring edges. Volume is
correct even with the crack, but watertightness is not. Repairing long edges and
using ear clipping is the smallest sound fix; fan triangulation would discard the
inserted vertices again.

## Conservative wall thickness

A rolling-ball or medial-axis thickness field is more expensive and has its own
tolerance questions. Multi-ray inward sampling with a curvature-scaled cone gives
a conservative, explainable number and a method string. The 50-part analytic
corpus sets a concrete 0.01 mm accuracy bar on flat and cylindrical references.

## Rule-based features with an interior-boundary rule

The base top face of a plate would otherwise look like a boss. The rule that a
candidate planar feature must not touch the part's lateral envelope keeps the
false-positive rate low on the corpus. The cost is that edge-touching pockets and
bosses are outside the envelope; this is documented rather than hidden.

## Sequential loopback server

The Studio is a local single-user tool. A sequential server keeps shared state
out of the kernel, bounds concurrency, and makes the HTTP layer easy to audit.
The browser renders continuously on its own thread; analysis requests are short
and explicit.

## Raw WebGL with per-face expansion

The viewer expands the indexed mesh to per-triangle attributes. That makes
per-face thickness and feature highlights crisp and avoids a second topology in
the browser. WebGL 1 is sufficient for flat/Lambert technical rendering; a
rendering engine would add a large dependency for no product value here.

## Typed refusal over approximation

Every hard case has an error variant and a documented envelope. A refused boolean
or feature is visible and testable. A silently rounded result would contaminate
the heatmap, report, or G-code and is unacceptable.

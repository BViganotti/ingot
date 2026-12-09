# Limitations

Ingot v1 is deliberately a bounded, sound kernel. This file lists what it does
not do and where the documented envelope ends. Unsupported input is refused with
a typed error; it is never silently approximated.

## Geometry and meshes

- The canonical model is a triangle mesh. There is no B-rep, NURBS, STEP, IGES,
  assemblies, fillets, shells, or history-free direct editing.
- STL and OBJ are the only import formats. STL carries no units; Ingot uses
  millimetres by convention.
- Booleans require closed, outward-oriented two-manifold inputs. Open,
  non-manifold, or self-intersecting meshes are refused.
- BSP booleans depend on the split epsilon. Inputs with features thinner than
  the epsilon, or with many near-coincident surfaces, may be refused rather than
  risk an unsound result.
- The boolean output is independently checked for boundary edges, non-manifold
  edges, directed-edge consistency, and positive volume. A failed check is an
  error, not a warning.
- Exact predicates refuse an exponent spread beyond 4096 bits; normal CAD
  coordinates are far inside this limit.
- Weld tolerance is `1e-9`. Distinct vertices closer than that are merged.

## Wall thickness

- Thickness is a directional, multi-ray measurement. It is not a full medial-axis
  or rolling-ball thickness field.
- The reported minimum is conservative but can be larger than the true local
  wall in highly concave or self-occluded regions.
- Curved parts are sampled; tolerance is published in the result. The acceptance
  corpus uses analytic flat, cylindrical, and shell parts.
- Only a single closed solid (including a sealed cavity) is analyzed. Interfering
  separate bodies are outside the envelope.
- Open meshes are refused.

## DFM

- Draft and undercut checks use one explicit pull direction. Sliders, side
  actions, lifters, and multi-part molds are not modeled.
- Undercut detection is visibility based. It can be conservative for grazing
  rays and does not compute exact shadow volumes.
- Tool reachability uses a cylindrical cutter and a conservative swept-ray test.
  It does not simulate a specific machine, holder, or fixture.
- Minimum feature size is derived from wall thickness and recognized feature
  dimensions; it is not a general curvature/medial-axis feature-size field.

## Feature recognition

- Recognition is deterministic and rule based. There is no machine learning.
- The implemented classes are holes, pockets, bosses, ribs, and slots.
- Features that touch the part's lateral envelope are treated as base surfaces
  and can be missed. This is intentional to keep the base-face false-positive
  rate low.
- Only axis-aligned pull features with planar floors/caps and cylindrical or
  prismatic walls are recognized. Freeform, compound, and nested features are
  outside the corpus.
- The labeled acceptance corpus covers 20 feature parts plus two negatives;
  95% precision and recall is asserted on that corpus, not on arbitrary CAD.

## CAM

- 2.5D contour and pocket operations only.
- One outer cross-section loop and any number of hole loops are supported.
  Disjoint outer profiles are outside the envelope.
- Offsets are mitered and validated; very sharp concave corners may collapse and
  are reported as a warning rather than producing an invalid path.
- G-code is a deterministic preview. It has no machine acceleration model,
  post-processor, tool changer, coolant, fixture, or material-removal simulation.
- Interference checking is geometric and conservative; it is not a collision
  simulation of a real machine.

## Studio

- Local single-user application. It does not persist projects or upload data.
- Authentication is a random loopback token; there is no user account system.
- The viewer is WebGL 1 with a simple Lambert shader. It is a technical viewer,
  not a photoreal renderer.
- Clipping is a shader discard. It does not rebuild a capped cross-section solid.
- The UI exposes the kernel's part library and a subset of analysis options; the
  full kernel API is available to Rust callers.

## Performance

- The kernel is single-threaded and deterministic. The 100k-triangle acceptance
  budget is met in release builds on a modern laptop.
- Booleans can produce many polygons for non-convex input. Depth, node, polygon,
  and arity limits are enforced and reported as errors.

## Compatibility

- Rust stable, standard library only. No external crates are used at build or
  runtime.
- The Studio is tested with current Chrome/Chromium via Playwright.

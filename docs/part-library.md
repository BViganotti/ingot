# Part library

The Studio library is generated analytically at request time. There is no
downloaded model, no customer CAD, and no opaque fixture. Every part is
watertight and covered by `tests/studio_parts.rs`.

| Id | Shape | Purpose |
|---|---|---|
| `bracket` | 60×40×6 plate, two through holes | multi-feature DFM / heatmap demo |
| `plate_hole` | 20×20×4 plate, 6 mm hole | hole recognition and wall thickness |
| `pocket_plate` | 30×24×8 plate, 14×10×3 pocket | pocket recognition and CAM |
| `boss_plate` | 30×30×5 plate, cylindrical boss | boss recognition |
| `rib_plate` | 50×30×5 plate, thin rib | rib recognition |
| `slot_plate` | 40×24×8 plate, 26×6 slot | slot recognition and CAM |
| `tube` | ⌀20×30 tube, 1.5 mm wall | curved wall thickness |
| `hollow_box` | 40×30×20 sealed shell, 2 mm wall | cavity handling |
| `sphere_shell` | ⌀24 tessellated sphere | curvature sampling / negative feature |

The bracket is built with two validated cylinder subtractions. The shell and
tube are direct analytic meshes, not boolean results. The pocket/boss/rib/slot
parts are direct parametric meshes so their walls and floors are exact.

The bullet STL files in `examples/parts` are produced by
`cargo run --example make_parts`.

## Adding a part

1. Add a `PartInfo` entry to `PARTS`.
2. Add a match arm in `part_mesh` returning a watertight `Mesh`.
3. Add it to the watertightness test.
4. Add an acceptance feature expectation if it exercises a new class.
5. Regenerate the example STL files.

Do not add a part whose watertightness or analysis is hand-waved.

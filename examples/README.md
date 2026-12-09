# Examples

Run examples from the repository root:

```sh
cargo run --example make_parts
cargo run --example analyze_part -- examples/parts/bracket.stl
cargo run --example boolean_demo
cargo run --example feature_tree
cargo run --example cam_demo
cargo run --example sdf_grid
cargo run --example undercut_report
```

`make_parts` regenerates the binary STL files in `examples/parts`. The checked-in
parts are deterministic output from the Studio part library:

| File | Description |
|---|---|
| `bracket.stl` | 60×40×6 plate with two through holes |
| `plate_hole.stl` | plate with a through hole |
| `pocket_plate.stl` | pocketed plate |
| `boss_plate.stl` | plate with a boss |
| `rib_plate.stl` | plate with a rib |
| `slot_plate.stl` | plate with a slot |
| `tube.stl` | hollow cylinder |
| `hollow_box.stl` | sealed shell |
| `sphere_shell.stl` | tessellated sphere |

`cam_demo` also writes `examples/parts/pocket_plate.nc`, a deterministic G-code
preview.

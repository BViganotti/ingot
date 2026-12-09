//! 2.5D CAM demonstration: pocket toolpath, interference check, G-code.
//!
//! Run with `cargo run --example cam_demo`.

use ingot::cam::{
    check_interference, generate, to_gcode, GcodeOptions, InterferenceOptions, Operation,
    ToolpathOptions,
};
use ingot::mesh::primitives;

fn main() {
    let plate = primitives::plate_with_rect_pocket(40.0, 30.0, 8.0, 20.0, 14.0, 3.0, 96).unwrap();
    let path = generate(
        &plate,
        ToolpathOptions {
            operation: Operation::Pocket,
            tool_radius: 2.0,
            stepdown: 1.0,
            stepover: 1.5,
            ..ToolpathOptions::default()
        },
    )
    .expect("toolpath");
    let check = check_interference(
        &path,
        &plate,
        InterferenceOptions {
            tool_radius: 2.0,
            tolerance: 1e-4,
            sample_spacing: 0.5,
        },
    )
    .expect("interference check");
    println!(
        "levels {} segments {} cutting {:.1} mm rapid {:.1} mm",
        path.levels.len(),
        path.segments.len(),
        path.cutting_length,
        path.rapid_length
    );
    println!(
        "interference: pass {} gouges {} min clearance {:.4}",
        check.pass,
        check.gouges.len(),
        check.min_clearance
    );
    let gcode = to_gcode(&path, GcodeOptions::default());
    println!("G-code lines: {}", gcode.lines().count());
    println!("{}", gcode.lines().take(12).collect::<Vec<_>>().join("\n"));
    std::fs::write("examples/parts/pocket_plate.nc", gcode).expect("write G-code");
    println!("wrote examples/parts/pocket_plate.nc");
}

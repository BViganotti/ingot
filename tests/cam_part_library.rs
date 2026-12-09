//! CAM across the Studio part library.

use ingot::cam::{
    check_interference, generate, to_gcode, GcodeOptions, InterferenceOptions, MoveKind, Operation,
    ToolpathOptions,
};
use ingot::studio::part_mesh;

#[test]
fn contour_paths_are_clear_on_library_parts() {
    for id in ["bracket", "plate_hole", "boss_plate", "rib_plate", "tube", "hollow_box"] {
        let m = part_mesh(id).unwrap();
        let path = generate(
            &m,
            ToolpathOptions {
                operation: Operation::Contour,
                tool_radius: 2.0,
                stepdown: 2.0,
                stepover: 2.0,
                ..ToolpathOptions::default()
            },
        )
        .unwrap();
        assert!(!path.segments.is_empty(), "{id}");
        assert!(path.segments.iter().any(|s| s.kind == MoveKind::Cut), "{id}");
        assert!(path.cutting_length > 0.0, "{id}");
        let check = check_interference(
            &path,
            &m,
            InterferenceOptions {
                tool_radius: 2.0,
                tolerance: 1e-3,
                sample_spacing: 0.75,
            },
        )
        .unwrap();
        assert!(check.pass, "{id}: gouges={}", check.gouges.len());
        let g = to_gcode(&path, GcodeOptions::default());
        assert!(g.contains("M30"), "{id}");
    }
}

#[test]
fn pocket_paths_are_clear_on_pocket_library_parts() {
    for id in ["pocket_plate", "slot_plate"] {
        let m = part_mesh(id).unwrap();
        let path = generate(
            &m,
            ToolpathOptions {
                operation: Operation::Pocket,
                tool_radius: 1.5,
                stepdown: 1.0,
                stepover: 1.5,
                ..ToolpathOptions::default()
            },
        )
        .unwrap();
        assert!(!path.segments.is_empty(), "{id}");
        let check = check_interference(
            &path,
            &m,
            InterferenceOptions {
                tool_radius: 1.5,
                tolerance: 1e-3,
                sample_spacing: 0.75,
            },
        )
        .unwrap();
        assert!(check.pass, "{id}: gouges={}", check.gouges.len());
    }
}

#[test]
fn too_large_a_tool_produces_no_pocket_or_a_warning() {
    let m = part_mesh("slot_plate").unwrap();
    let path = generate(
        &m,
        ToolpathOptions {
            operation: Operation::Pocket,
            tool_radius: 20.0,
            stepdown: 1.0,
            stepover: 1.0,
            ..ToolpathOptions::default()
        },
    );
    match path {
        Ok(p) => assert!(!p.warnings.is_empty()),
        Err(_) => {}
    }
}

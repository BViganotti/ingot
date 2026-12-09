//! G-code and interference contracts.

use ingot::cam::{
    check_interference, generate, to_gcode, GcodeOptions, InterferenceOptions, MoveKind, Operation,
    ToolpathOptions,
};
use ingot::math::Vec3;
use ingot::mesh::primitives;

#[test]
fn gcode_contains_expected_blocks_and_no_non_finite() {
    let m = primitives::box_mesh(Vec3::new(10.0, 8.0, 4.0)).unwrap();
    let path = generate(
        &m,
        ToolpathOptions {
            operation: Operation::Contour,
            tool_radius: 1.0,
            stepdown: 2.0,
            stepover: 2.0,
            ..ToolpathOptions::default()
        },
    )
    .unwrap();
    let g = to_gcode(
        &path,
        GcodeOptions {
            feed: 500.0,
            plunge_feed: 100.0,
            spindle: 9000.0,
            decimals: 3,
        },
    );
    assert!(g.contains("G21"));
    assert!(g.contains("G90"));
    assert!(g.contains("G17"));
    assert!(g.contains("M3 S9000"));
    assert!(g.contains("G0 X"));
    assert!(g.contains("G1 X"));
    assert!(g.contains("F500.0"));
    assert!(g.contains("F100.0"));
    assert!(g.contains("M5"));
    assert!(g.contains("M30"));
    assert!(!g.contains("NaN"));
    assert!(!g.contains("inf"));
    assert!(g.lines().count() > 10);
}

#[test]
fn zero_spindle_is_clamped_to_non_negative() {
    let m = primitives::box_mesh(Vec3::splat(4.0)).unwrap();
    let path = generate(&m, ToolpathOptions::default()).unwrap();
    let g = to_gcode(
        &path,
        GcodeOptions {
            spindle: -5.0,
            ..GcodeOptions::default()
        },
    );
    assert!(g.contains("M3 S0"));
}

#[test]
fn pocket_interference_passes_and_manual_gouge_fails() {
    let m = primitives::plate_with_rect_pocket(30.0, 24.0, 8.0, 14.0, 10.0, 3.0, 96).unwrap();
    let path = generate(
        &m,
        ToolpathOptions {
            operation: Operation::Pocket,
            tool_radius: 1.5,
            stepdown: 1.0,
            stepover: 1.0,
            ..ToolpathOptions::default()
        },
    )
    .unwrap();
    let ok = check_interference(
        &path,
        &m,
        InterferenceOptions {
            tool_radius: 1.5,
            tolerance: 1e-4,
            sample_spacing: 0.5,
        },
    )
    .unwrap();
    assert!(ok.pass, "gouges={}", ok.gouges.len());

    let mut bad_path = path.clone();
    bad_path.segments.push(ingot::cam::PathSegment {
        kind: MoveKind::Cut,
        points: vec![Vec3::new(-10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0)],
    });
    let bad = check_interference(
        &bad_path,
        &m,
        InterferenceOptions {
            tool_radius: 1.5,
            tolerance: 1e-4,
            sample_spacing: 0.5,
        },
    )
    .unwrap();
    assert!(!bad.pass);
}

#[test]
fn interference_limits_and_inputs() {
    let m = primitives::box_mesh(Vec3::splat(4.0)).unwrap();
    let path = generate(&m, ToolpathOptions::default()).unwrap();
    assert!(check_interference(
        &path,
        &m,
        InterferenceOptions {
            tool_radius: 0.0,
            ..InterferenceOptions::default()
        }
    )
    .is_err());
    assert!(check_interference(
        &path,
        &m,
        InterferenceOptions {
            sample_spacing: 0.0,
            ..InterferenceOptions::default()
        }
    )
    .is_err());
}

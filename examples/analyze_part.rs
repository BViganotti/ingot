//! Analyze an STL or OBJ file and print a concise DFM summary.
//!
//! Run with `cargo run --example analyze_part -- examples/parts/bracket.stl`.

use ingot::dfm::{analyze, DfmOptions};
use ingot::math::Vec3;
use ingot::mesh::{obj, stl};

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "examples/parts/bracket.stl".to_string());
    let mesh = if path.ends_with(".obj") {
        obj::read_file(&path).expect("read OBJ")
    } else {
        stl::read_file(&path).expect("read STL").0
    };
    println!("file: {path}");
    println!(
        "mesh: {} vertices, {} triangles, volume {:.3} mm^3",
        mesh.vertex_count(),
        mesh.triangle_count(),
        mesh.volume()
    );
    let report = analyze(
        &mesh,
        DfmOptions {
            pull: Vec3::Z,
            min_wall_thickness: 1.0,
            min_draft_deg: 1.0,
            tool_radius: 2.0,
            ..DfmOptions::default()
        },
    )
    .expect("DFM analysis");
    println!(
        "wall: min {:.3} / median {:.3} / max {:.3} mm",
        report.thickness.stats.min,
        report.thickness.stats.median,
        report.thickness.stats.max
    );
    println!(
        "draft: min {:.2} deg, undercut area {:.1} mm^2",
        report.draft.min_angle_deg,
        report.undercut.undercut_area
    );
    println!(
        "features: {} ({}), min feature {:.2} mm",
        report.features.features.len(),
        report
            .features_summary
            .iter()
            .map(|f| f.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        report.min_feature_size
    );
    println!("pass: {}", report.pass);
    for issue in &report.issues {
        println!("  [{}] {}", issue.severity, issue.message);
    }
}

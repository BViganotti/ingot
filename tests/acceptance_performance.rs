//! Acceptance: 100k-triangle analysis time (release builds).

use ingot::dfm::{analyze, DfmOptions};
use ingot::mesh::primitives;
use std::time::Instant;

#[test]
fn hundred_thousand_triangle_analysis_under_five_seconds() {
    if cfg!(debug_assertions) {
        // Timing is only meaningful in the release acceptance run.
        return;
    }
    let mesh = primitives::sphere(50.0, 224, 224).unwrap();
    assert!(mesh.triangle_count() >= 99_000, "tris={}", mesh.triangle_count());
    let options = DfmOptions {
        max_samples: 5000,
        tool_radius: 5.0,
        ..DfmOptions::default()
    };
    let start = Instant::now();
    let report = analyze(&mesh, options).unwrap();
    let elapsed = start.elapsed();
    assert!(report.thickness.stats.valid > 0);
    assert!(
        elapsed.as_secs_f64() < 5.0,
        "100k-triangle DFM took {:.3} s",
        elapsed.as_secs_f64()
    );
}

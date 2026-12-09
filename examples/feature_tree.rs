//! Parametric feature-tree demonstration.
//!
//! Run with `cargo run --example feature_tree`.

use ingot::math::Vec2;
use ingot::model::{FeatureTree, ShapeKind};

fn main() {
    let mut tree = FeatureTree::plate_with_hole(Vec2::new(40.0, 30.0), 6.0, 4.0).unwrap();
    let first = tree.rebuild().unwrap();
    println!(
        "initial: {} triangles, volume {:.3}, steps {}",
        first.mesh.triangle_count(),
        first.mesh.volume(),
        first.steps.len()
    );
    for step in &first.steps {
        println!(
            "  {} {}: {} triangles, volume {:.3}",
            step.op.as_str(),
            step.name,
            step.triangles,
            step.volume
        );
    }
    // Change the hole radius parameter and rebuild the whole tree.
    if let ShapeKind::Extrude { sketch, .. } = &mut tree.features[1].shape {
        sketch.circles[0].radius = 6.0;
    }
    let second = tree.rebuild().unwrap();
    println!(
        "rebuild with r=6: {} triangles, volume {:.3}",
        second.mesh.triangle_count(),
        second.mesh.volume()
    );
    assert!(second.mesh.volume() < first.mesh.volume());
    assert!(ingot::mesh::is_watertight_independent(&second.mesh));
}

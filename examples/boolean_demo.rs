//! Mesh boolean demonstration with analytic volume checks.
//!
//! Run with `cargo run --example boolean_demo`.

use ingot::boolean::{boolean, BooleanOp, BooleanOptions};
use ingot::math::Vec3;
use ingot::mesh::primitives;

fn shifted(size: Vec3, center: Vec3) -> ingot::mesh::Mesh {
    let mut m = primitives::box_mesh(size).unwrap();
    m.transform(|p| p + center).unwrap();
    m
}

fn main() {
    let a = shifted(Vec3::new(40.0, 30.0, 10.0), Vec3::ZERO);
    let b = shifted(Vec3::new(20.0, 20.0, 20.0), Vec3::new(10.0, 0.0, 0.0));
    println!(
        "A volume {:.3}, B volume {:.3}",
        a.volume(),
        b.volume()
    );
    for op in [BooleanOp::Union, BooleanOp::Subtract, BooleanOp::Intersect] {
        let r = boolean(&a, &b, op, BooleanOptions::default()).expect("boolean");
        println!(
            "{:<9} volume {:>10.3}  watertight {}  triangles {}",
            op.to_string(),
            r.volume,
            r.watertight,
            r.mesh.triangle_count()
        );
    }
    let cylinder = primitives::cylinder(4.0, 20.0, 96).unwrap();
    let result = boolean(
        &a,
        &cylinder,
        BooleanOp::Subtract,
        BooleanOptions::default(),
    )
    .expect("drilled plate");
    println!(
        "plate with a drilled hole: volume {:.3}, watertight {}",
        result.volume, result.watertight
    );
}

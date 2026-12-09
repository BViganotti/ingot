//! Ingot benchmark suite (standard library only).

use ingot::boolean::{boolean, BooleanOp, BooleanOptions};
use ingot::cam::{generate, Operation, ToolpathOptions};
use ingot::dfm::{analyze as dfm, DfmOptions};
use ingot::field::{analyze as thickness, ThicknessOptions};
use ingot::math::{orient2d, Vec2, Vec3};
use ingot::mesh::{bvh::Ray, primitives, Bvh};
use std::time::Instant;

fn main() {
    let quick = std::env::args().any(|a| a == "--quick" || a == "-q");
    let scale = if quick { 1 } else { 4 };
    println!("# Ingot benchmark suite");
    println!("{:<34} {:>12} {:>10}", "case", "time", "detail");
    println!("{}", "-".repeat(60));

    bench("orient2d exact/fallback", 500_000 * scale, || {
        let mut acc = 0i64;
        for i in 0..(500_000 * scale) {
            let f = i as f64;
            acc += orient2d(
                Vec2::new(f, f * 0.5),
                Vec2::new(f + 1.0, f * 0.5 + 1.0),
                Vec2::new(f + 0.5 + 1.0e-12, f * 0.5 + 0.5),
            ) as i64;
        }
        format!("checksum={acc}")
    });

    let sphere = primitives::sphere(50.0, 224, 224).unwrap();
    println!("mesh: {} vertices, {} triangles", sphere.vertex_count(), sphere.triangle_count());
    let bvh_time = Instant::now();
    let bvh = Bvh::build(&sphere).unwrap();
    println!(
        "{:<34} {:>10.3?} {:>10}",
        "BVH build (100k tris)",
        bvh_time.elapsed(),
        format!("{} nodes", bvh.stats().nodes)
    );

    let ray_count = 50_000 * scale;
    bench("BVH ray cast (100k tris)", ray_count, || {
        let mut hits = 0;
        for i in 0..ray_count {
            let f = i as f64;
            let o = Vec3::new(f.sin() * 80.0, f.cos() * 60.0, 80.0);
            let d = Vec3::new(-o.x, -o.y, -o.z);
            if let Some(ray) = Ray::new(o, d) {
                if bvh.raycast(&sphere, ray).is_some() {
                    hits += 1;
                }
            }
        }
        format!("hits={hits}")
    });

    let sample_count = 5000 * scale;
    let thick_time = Instant::now();
    let thick = thickness(
        &sphere,
        ThicknessOptions {
            max_samples: sample_count,
            ..ThicknessOptions::default()
        },
    )
    .unwrap();
    println!(
        "{:<34} {:>10.3?} {:>10}",
        format!("thickness {sample_count} samples"),
        thick_time.elapsed(),
        format!("min={:.2}", thick.stats.min)
    );

    let dfm_time = Instant::now();
    let report = dfm(
        &sphere,
        DfmOptions {
            max_samples: sample_count,
            ..DfmOptions::default()
        },
    )
    .unwrap();
    println!(
        "{:<34} {:>10.3?} {:>10}",
        "full DFM (100k tris)",
        dfm_time.elapsed(),
        format!("{} features", report.features.features.len())
    );

    let outer = primitives::cylinder(5.0, 20.0, 256).unwrap();
    let inner = primitives::cylinder(3.0, 30.0, 128).unwrap();
    let bool_time = Instant::now();
    let b = boolean(
        &outer,
        &inner,
        BooleanOp::Subtract,
        BooleanOptions::default(),
    )
    .unwrap();
    println!(
        "{:<34} {:>10.3?} {:>10}",
        "boolean subtract (1000 faces)",
        bool_time.elapsed(),
        format!("{} tris", b.mesh.triangle_count())
    );

    let plate = primitives::plate_with_rect_pocket(30.0, 24.0, 8.0, 14.0, 10.0, 3.0, 96).unwrap();
    let cam_time = Instant::now();
    let path = generate(
        &plate,
        ToolpathOptions {
            operation: Operation::Pocket,
            tool_radius: 1.5,
            stepdown: 1.0,
            stepover: 1.0,
            ..ToolpathOptions::default()
        },
    )
    .unwrap();
    println!(
        "{:<34} {:>10.3?} {:>10}",
        "CAM pocket toolpath",
        cam_time.elapsed(),
        format!("{} segments", path.segments.len())
    );
}

fn bench(label: &str, iterations: usize, mut f: impl FnMut() -> String) {
    let start = Instant::now();
    let detail = f();
    let elapsed = start.elapsed();
    println!(
        "{:<34} {:>10.3?} {:>10}",
        label,
        elapsed,
        format!("{iterations} it, {detail}")
    );
}

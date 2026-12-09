//! Sample a signed distance grid and report its bounds and zero crossings.
//!
//! Run with `cargo run --example sdf_grid`.

use ingot::field::{sample_grid, signed_distance, GridOptions, RayCaster};
use ingot::math::{Tolerance, Vec3};
use ingot::mesh::primitives;

fn main() {
    let mesh = primitives::sphere(10.0, 32, 48).unwrap();
    let caster = RayCaster::build(&mesh, Tolerance::default()).unwrap();
    println!("center sdf: {:.4}", signed_distance(&caster, Vec3::ZERO));
    println!(
        "outside sdf: {:.4}",
        signed_distance(&caster, Vec3::new(12.0, 0.0, 0.0))
    );
    let grid = sample_grid(
        &caster,
        GridOptions {
            nx: 32,
            ny: 32,
            nz: 32,
            max_cells: 100_000,
            padding: 1.0,
        },
    )
    .expect("grid");
    println!(
        "grid {}x{}x{} cells={} min={:.3} max={:.3} crossings={}",
        grid.nx,
        grid.ny,
        grid.nz,
        grid.values.len(),
        grid.min_value(),
        grid.max_value(),
        grid.crossing_cells()
    );
    for (x, y, z) in [(0, 0, 0), (31, 31, 31), (16, 16, 16)] {
        println!(
            "  cell ({x},{y},{z}) sdf {:.3}",
            grid.value(x, y, z)
        );
    }
}

//! Generate the deterministic example part library as STL files.
//!
//! Run with `cargo run --example make_parts`.

use ingot::mesh::stl;
use ingot::studio::{part_mesh, parts};
use std::path::Path;

fn main() {
    let out = Path::new("examples/parts");
    std::fs::create_dir_all(out).expect("create examples/parts");
    for p in parts() {
        let mesh = part_mesh(p.id).expect("library part");
        let path = out.join(format!("{}.stl", p.id));
        let file = std::fs::File::create(&path).expect("create STL");
        stl::write_binary(&mesh, file).expect("write STL");
        println!(
            "{:<16} {:>6} triangles  {}",
            path.display(),
            mesh.triangle_count(),
            p.description
        );
    }
}

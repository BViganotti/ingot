//! Convert between STL and OBJ and verify the round trip.
//!
//! Run with `cargo run --example export_formats -- examples/parts/plate_hole.stl`.

use ingot::mesh::{obj, stl};

fn main() {
    let input = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "examples/parts/plate_hole.stl".to_string());
    let (mesh, format) = stl::read_file(&input).expect("read STL");
    println!(
        "input: {} {:?}, {} triangles, volume {:.3}",
        input,
        format,
        mesh.triangle_count(),
        mesh.volume()
    );
    let ascii = stl::to_ascii_string(&mesh);
    let (back, _) = stl::parse(ascii.as_bytes()).expect("reparse ASCII STL");
    println!("ASCII STL reparse: {} triangles", back.triangle_count());
    let obj_text = obj::to_obj_string(&mesh);
    let obj_mesh = obj::parse(obj_text.as_bytes()).expect("reparse OBJ");
    println!(
        "OBJ reparse: {} vertices, {} triangles, volume {:.3}",
        obj_mesh.vertex_count(),
        obj_mesh.triangle_count(),
        obj_mesh.volume()
    );
    std::fs::write("examples/parts/plate_hole.obj", obj_text).expect("write OBJ");
    println!("wrote examples/parts/plate_hole.obj");
}

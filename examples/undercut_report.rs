//! Draft and undercut report for the Studio bracket.
//!
//! Run with `cargo run --example undercut_report`.

use ingot::dfm::{draft, undercut};
use ingot::math::Vec3;
use ingot::studio::part_mesh;

fn main() {
    let mesh = part_mesh("bracket").expect("bracket");
    for pull in [Vec3::Z, -Vec3::Z, Vec3::X] {
        let d = draft::analyze(&mesh, pull, 1.0).expect("draft");
        let u = undercut::analyze(&mesh, pull, 1e-6).expect("undercut");
        println!(
            "pull {:?}: draft min {:.2} max {:.2} offending {} ({:.1} mm^2); undercut {} faces {:.1} mm^2 ({:.1}%)",
            pull,
            d.min_angle_deg,
            d.max_angle_deg,
            d.offending_faces.len(),
            d.offending_area,
            u.faces.len(),
            u.undercut_area,
            u.ratio() * 100.0
        );
    }
    let top = draft::analyze(&mesh, Vec3::Z, 1.0).unwrap();
    let worst = top
        .faces
        .iter()
        .min_by(|a, b| a.angle_deg.partial_cmp(&b.angle_deg).unwrap())
        .unwrap();
    println!(
        "worst +Z face {} angle {:.2} status {:?}",
        worst.face, worst.angle_deg, worst.status
    );
}

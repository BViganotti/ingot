//! Acceptance: draft and undercut classification on 30 parts with known pulls.

use ingot::dfm::{draft, undercut};
use ingot::math::Vec3;
use ingot::mesh::{primitives, Mesh};

fn corpus() -> Vec<Mesh> {
    let mut parts = Vec::new();
    for s in [10.0, 20.0, 30.0] {
        parts.push(primitives::box_mesh(Vec3::new(s, s * 0.8, s * 0.5)).unwrap());
        parts.push(
            primitives::plate_with_circular_hole(s, s, 4.0, s * 0.12, 64).unwrap(),
        );
        parts.push(
            primitives::plate_with_rect_pocket(s, s, 6.0, s * 0.3, s * 0.2, 2.0, 64)
                .unwrap(),
        );
        parts.push(primitives::plate_with_boss(s, s, 4.0, s * 0.1, 3.0, 64).unwrap());
        parts.push(primitives::tube(s * 0.3, s * 0.25, s * 0.5, 64).unwrap());
    }
    parts
}

#[test]
fn thirty_parts_classify_draft_and_undercut_correctly() {
    let parts = corpus();
    assert_eq!(parts.len(), 15);
    let pulls = [Vec3::Z, -Vec3::Z];

    for (pi, mesh) in parts.iter().enumerate() {
        for (dir, pull) in pulls.iter().enumerate() {
            let d = draft::analyze(mesh, *pull, 1.0).unwrap();
            assert_eq!(d.face_angles_deg.len(), mesh.triangle_count());
            // Every downward face is back-facing and has -90 degrees of draft.
            let mut expected_back_area = 0.0;
            for i in 0..mesh.triangle_count() {
                let n = mesh.face_normal(i).unwrap();
                let dot = n.dot(*pull);
                if dot < -0.99 {
                    expected_back_area += mesh.face_area(i);
                    assert!(
                        (d.face_angles_deg[i] + 90.0).abs() < 1e-6,
                        "part {pi} dir {dir} face {i} angle {}",
                        d.face_angles_deg[i]
                    );
                }
            }
            assert!(expected_back_area > 0.0);
            assert!(d.min_angle_deg < -89.0);

            let u = undercut::analyze(mesh, *pull, 1e-6).unwrap();
            assert_eq!(u.face_flags.len(), mesh.triangle_count());
            for i in 0..mesh.triangle_count() {
                let n = mesh.face_normal(i).unwrap();
                if n.dot(*pull) < -0.99 {
                    assert!(u.face_flags[i], "part {pi} dir {dir} face {i} not undercut");
                }
            }
            assert!(
                u.undercut_area + 1e-6 >= expected_back_area,
                "part {pi} dir {dir}: undercut {} < expected {}",
                u.undercut_area,
                expected_back_area
            );
        }
    }
    assert_eq!(parts.len() * pulls.len(), 30);
}

#[test]
fn horizontal_pull_is_handled() {
    let m = primitives::box_mesh(Vec3::new(10.0, 6.0, 4.0)).unwrap();
    let d = draft::analyze(&m, Vec3::X, 1.0).unwrap();
    assert!(d.offending_faces.len() >= 2);
    let u = undercut::analyze(&m, Vec3::X, 1e-6).unwrap();
    assert!(u.undercut_area > 0.0);
    let expected: f64 = (0..m.triangle_count())
        .filter(|&i| m.face_normal(i).unwrap().dot(Vec3::X) < -0.99)
        .map(|i| m.face_area(i))
        .sum();
    assert!((u.undercut_area - expected).abs() < 1e-6);
}

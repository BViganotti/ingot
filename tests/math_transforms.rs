//! Matrix, affine, and frame invariants.

use ingot::math::{Affine3, Frame, Mat3, Mat4, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;

fn close(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-10, "{a:?} != {b:?}");
}

#[test]
fn matrix_inverse_and_composition() {
    let m = Mat3::from_rows(
        Vec3::new(3.0, 1.0, 0.0),
        Vec3::new(1.0, 4.0, 1.0),
        Vec3::new(0.0, 1.0, 2.0),
    );
    let inv = m.inverse().unwrap();
    for p in [
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(-2.0, 5.0, 1.0),
        Vec3::new(0.3, -0.2, 0.9),
    ] {
        close(inv.mul_vec(m.mul_vec(p)), p);
    }
    let r = Mat3::axis_angle(Vec3::Z, FRAC_PI_2);
    close(r.mul_vec(Vec3::X), Vec3::Y);
    close(r.mul_vec(Vec3::Y), -Vec3::X);
}

#[test]
fn affine_rotation_about_point_and_inverse() {
    let a = Affine3::rotation_about(Vec3::Z, FRAC_PI_2, Vec3::new(1.0, 2.0, 0.0));
    close(a.transform_point(Vec3::new(2.0, 2.0, 0.0)), Vec3::new(1.0, 3.0, 0.0));
    let b = Affine3::translation(Vec3::new(5.0, -2.0, 1.0));
    let p = Vec3::new(0.5, 0.25, -3.0);
    close(a.then(b).transform_point(p), b.transform_point(a.transform_point(p)));
    close(a.inverse().unwrap().transform_point(a.transform_point(p)), p);
}

#[test]
fn frame_round_trip_and_orthonormality() {
    let f = Frame::from_normal(Vec3::new(1.0, -2.0, 3.0), Vec3::new(1.0, 1.0, 1.0));
    assert!((f.x.length() - 1.0).abs() < 1e-12);
    assert!((f.y.length() - 1.0).abs() < 1e-12);
    assert!((f.z.length() - 1.0).abs() < 1e-12);
    assert!(f.x.dot(f.y).abs() < 1e-12);
    assert!(f.y.dot(f.z).abs() < 1e-12);
    let local = Vec3::new(2.0, -1.0, 0.5);
    close(f.to_local(f.to_world3(local)), local);
    let d = Vec3::new(0.2, 0.4, -0.8);
    close(f.direction_to_local(f.direction_to_world(d)), d);
}

#[test]
fn mat4_perspective_and_look_at_are_finite() {
    let view = Mat4::look_at(Vec3::new(8.0, 6.0, 5.0), Vec3::ZERO, Vec3::Z);
    let proj = Mat4::perspective(FRAC_PI_2, 1.5, 0.1, 500.0);
    let mvp = proj.mul(view);
    let p = mvp.transform_point(Vec3::ZERO);
    assert!(p.is_finite());
    let col = mvp.to_col_major();
    let back = Mat4::from_cols_array(col);
    assert_eq!(mvp, back);
}

#[test]
fn vec2_helpers() {
    let a = Vec2::new(3.0, 4.0);
    assert_eq!(a.length(), 5.0);
    assert_eq!(a.perp(), Vec2::new(-4.0, 3.0));
    assert_eq!(a.dot(Vec2::new(1.0, 2.0)), 11.0);
    assert_eq!(a.cross(Vec2::new(1.0, 2.0)), 2.0);
    assert!(a.lerp(Vec2::ZERO, 0.5).distance(Vec2::new(1.5, 2.0)) < 1e-12);
}

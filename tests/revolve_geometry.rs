//! Revolve geometry and feature-tree revolve volumes.

use ingot::math::{Frame, Vec2};
use ingot::mesh::primitives;
use ingot::model::{revolve, Sketch};

#[test]
fn full_revolve_of_rectangle_matches_tube() {
    let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(4.0, 0.0), 2.0, 10.0).unwrap();
    let m = revolve(&s, 360.0, 128, 64).unwrap();
    let expected = std::f64::consts::PI * (25.0 - 9.0) * 10.0;
    assert!((m.volume() / expected - 1.0).abs() < 2e-3);
    assert!(ingot::mesh::is_watertight_independent(&m));

    let mut t = primitives::tube(5.0, 3.0, 10.0, 128).unwrap();
    // The direct tube and the revolve should agree in volume.
    assert!((m.volume() / t.volume() - 1.0).abs() < 2e-3);
    t.weld(1e-9).unwrap();
}

#[test]
fn partial_revolve_scales_with_angle() {
    let s = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(4.0, 0.0), 2.0, 10.0).unwrap();
    let full = revolve(&s, 360.0, 128, 64).unwrap();
    for (angle, factor) in [(90.0, 0.25), (180.0, 0.5), (270.0, 0.75)] {
        let part = revolve(&s, angle, 128, 64).unwrap();
        assert!(ingot::mesh::is_watertight_independent(&part));
        assert!(
            (part.volume() / full.volume() - factor).abs() < 5e-3,
            "angle {angle}: ratio {}",
            part.volume() / full.volume()
        );
    }
}

#[test]
fn revolve_refuses_axis_crossing_and_invalid_angles() {
    let crossing = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 4.0, 2.0).unwrap();
    assert!(revolve(&crossing, 360.0, 64, 64).is_err());
    let profile = Sketch::rectangle(Frame::WORLD_XY, Vec2::new(4.0, 0.0), 2.0, 10.0).unwrap();
    assert!(revolve(&profile, 0.0, 64, 64).is_err());
    assert!(revolve(&profile, 360.0, 2, 64).is_err());
    assert!(revolve(&profile, 361.0, 64, 64).is_err());
}

#[test]
fn revolved_sphere_like_profile_is_closed() {
    let mut s = Sketch::new(Frame::WORLD_XY);
    // A half-disc approximated by a polygon, away from the axis.
    let r = 3.0;
    let cx = 5.0;
    for k in 0..32 {
        let a = std::f64::consts::PI * k as f64 / 31.0 - std::f64::consts::FRAC_PI_2;
        s.add_point(Vec2::new(cx + r * a.cos(), r * a.sin()), false)
            .unwrap();
    }
    // Close the profile with a base line.
    let n = s.points.len();
    for k in 0..n {
        s.add_line(k, (k + 1) % n).unwrap();
    }
    let m = revolve(&s, 360.0, 96, 64).unwrap();
    assert!(ingot::mesh::is_watertight_independent(&m));
    assert!(m.volume() > 0.0);
}

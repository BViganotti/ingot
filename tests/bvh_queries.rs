//! BVH query integration checks.

use ingot::math::Vec3;
use ingot::mesh::{bvh::raycast_bruteforce, primitives, Bvh, Ray};

#[test]
fn raycast_all_orders_hits_and_finds_hollow_shell() {
    let m = primitives::hollow_box(Vec3::new(10.0, 10.0, 10.0), 1.0).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    let ray = Ray::new(Vec3::new(0.3, 0.2, 20.0), -Vec3::Z).unwrap();
    let hits = bvh.raycast_all(&m, ray);
    assert_eq!(hits.len(), 4);
    for w in hits.windows(2) {
        assert!(w[0].t <= w[1].t);
    }
    assert!(hits[0].front_face);
    assert!(!hits[1].front_face);
}

#[test]
fn closest_point_and_distance_bounds() {
    let m = primitives::sphere(2.0, 24, 32).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    let p = Vec3::new(5.0, 0.0, 0.0);
    let hit = bvh.closest_point(&m, p, f64::INFINITY).unwrap();
    assert!((hit.distance - 3.0).abs() < 0.01);
    assert!(hit.point.is_finite());
    assert!(bvh.closest_point(&m, p, 1.0).is_none());
}

#[test]
fn raycast_max_and_any_hit() {
    let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    let ray = Ray::new(Vec3::ZERO, Vec3::X).unwrap();
    assert!(bvh.any_hit(&m, ray, 10.0));
    assert!(bvh.raycast_max(&m, ray, 0.5).is_none());
    assert!(bvh.raycast_max(&m, ray, 1.5).is_some());
}

#[test]
fn overlap_query_matches_bounds() {
    let m = primitives::box_mesh(Vec3::new(10.0, 10.0, 10.0)).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    let mut out = Vec::new();
    let bounds = m.bounds();
    bvh.overlapping(&m, &bounds, &mut out);
    assert_eq!(out.len(), m.triangle_count());
    let small = ingot::math::Bounds3 {
        min: Vec3::new(100.0, 100.0, 100.0),
        max: Vec3::new(101.0, 101.0, 101.0),
    };
    bvh.overlapping(&m, &small, &mut out);
    assert!(out.is_empty());
}

#[test]
fn brute_force_and_bvh_agree_for_axis_rays() {
    let m = primitives::cylinder(3.0, 8.0, 32).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    for z in [-3.0, 0.0, 3.0] {
        let ray = Ray::new(Vec3::new(0.1, 0.2, z), Vec3::X).unwrap();
        let a = bvh.raycast(&m, ray);
        let b = raycast_bruteforce(&m, ray);
        assert_eq!(a.is_some(), b.is_some());
        if let (Some(a), Some(b)) = (a, b) {
            assert!((a.t - b.t).abs() < 1e-9);
        }
    }
}

#[test]
fn bvh_stats_are_bounded() {
    let m = primitives::sphere(5.0, 32, 48).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    let s = bvh.stats();
    assert_eq!(s.triangles, m.triangle_count());
    assert!(s.nodes < 2 * m.triangle_count());
    assert!(s.max_depth < 64);
}

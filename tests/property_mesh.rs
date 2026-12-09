//! Property tests for mesh invariants, welding, and BVH traversal.

use ingot::math::{Affine3, Vec3};
use ingot::mesh::bvh::{raycast_bruteforce, Bvh, Ray};
use ingot::mesh::{obj, primitives, stl, Mesh};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (self.next() as f64 / u64::MAX as f64) * (hi - lo)
    }
}

#[test]
fn rigid_transforms_preserve_measure() {
    let mut rng = Rng(0x1234_abcd_9876_4321);
    let base = primitives::box_mesh(Vec3::new(3.0, 5.0, 7.0)).unwrap();
    for _ in 0..100 {
        let angle = rng.f(0.0, std::f64::consts::TAU);
        let axis = Vec3::new(rng.f(-1.0, 1.0), rng.f(-1.0, 1.0), rng.f(-1.0, 1.0));
        if axis.length_sq() < 1.0e-6 {
            continue;
        }
        let t = Vec3::new(rng.f(-10.0, 10.0), rng.f(-10.0, 10.0), rng.f(-10.0, 10.0));
        let xf = Affine3::rotation(axis, angle).then(Affine3::translation(t));
        let mut m = base.clone();
        m.transform(|p| xf.transform_point(p)).unwrap();
        assert!((m.volume() - base.volume()).abs() < 1e-9);
        assert!((m.area() - base.area()).abs() < 1e-9);
        assert!(ingot::mesh::is_watertight_independent(&m));
    }
}

#[test]
fn weld_is_idempotent_and_flip_negates_volume() {
    let mut m = primitives::tetrahedron(3.0).unwrap();
    let v = m.signed_volume();
    m.flip();
    assert!((m.signed_volume() + v).abs() < 1e-12);
    m.flip();
    let first = m.weld(1.0e-6).unwrap();
    let second = m.weld(1.0e-6).unwrap();
    assert_eq!(second.merged_vertices, 0);
    assert_eq!(first.output_vertices, second.output_vertices);
}

#[test]
fn bvh_matches_brute_force_on_random_rays() {
    let m = primitives::sphere(3.0, 20, 28).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    let mut rng = Rng(0xfeed_face_1234_5678);
    for _ in 0..500 {
        let origin = Vec3::new(rng.f(-8.0, 8.0), rng.f(-8.0, 8.0), rng.f(-8.0, 8.0));
        let target = Vec3::new(rng.f(-3.0, 3.0), rng.f(-3.0, 3.0), rng.f(-3.0, 3.0));
        let dir = target - origin;
        if dir.length_sq() < 1.0e-9 {
            continue;
        }
        let ray = Ray::new(origin, dir).unwrap();
        let a = bvh.raycast(&m, ray);
        let b = raycast_bruteforce(&m, ray);
        match (a, b) {
            (Some(a), Some(b)) => assert!((a.t - b.t).abs() < 1e-9),
            (None, None) => {}
            _ => panic!("BVH mismatch"),
        }
    }
}

#[test]
fn closest_point_is_nearer_than_every_vertex() {
    let m = primitives::box_mesh(Vec3::new(4.0, 6.0, 8.0)).unwrap();
    let bvh = Bvh::build(&m).unwrap();
    let mut rng = Rng(0x0f0f_0f0f_dead_beef);
    for _ in 0..300 {
        let p = Vec3::new(rng.f(-20.0, 20.0), rng.f(-20.0, 20.0), rng.f(-20.0, 20.0));
        let hit = bvh.closest_point(&m, p, f64::INFINITY).unwrap();
        let vertex_min = m
            .positions()
            .iter()
            .map(|q| q.distance(p))
            .fold(f64::INFINITY, f64::min);
        assert!(hit.distance <= vertex_min + 1e-12);
        assert!(hit.point.is_finite());
    }
}

#[test]
fn stl_and_obj_round_trip_preserve_volume() {
    let m = primitives::sphere(4.0, 24, 32).unwrap();
    let stl_bytes = stl::to_binary_bytes(&m).unwrap();
    let (back, _) = stl::parse(&stl_bytes).unwrap();
    assert!((back.volume() / m.volume() - 1.0).abs() < 1e-5);
    let obj_text = obj::to_obj_string(&m);
    let obj_back = obj::parse(obj_text.as_bytes()).unwrap();
    assert!((obj_back.volume() / m.volume() - 1.0).abs() < 1e-9);
}

#[test]
fn empty_meshes_are_rejected_by_bvh() {
    let m = Mesh::new();
    assert!(Bvh::build(&m).is_err());
}

//! Bounding volume hierarchy for ray casting and closest-point queries.

use crate::mesh::{Mesh, MeshError};
use ingot_math::{Bounds3, Vec3};

/// A ray with a parameter range. `dir` is expected to be normalized for
/// distances to be in model units; `Ray::new` normalizes it.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
    pub tmin: f64,
    pub tmax: f64,
}

impl Ray {
    pub fn new(origin: Vec3, dir: Vec3) -> Option<Self> {
        let dir = dir.normalized()?;
        Some(Self {
            origin,
            dir,
            tmin: 0.0,
            tmax: f64::INFINITY,
        })
    }

    pub fn from_to(origin: Vec3, target: Vec3) -> Option<Self> {
        Self::new(origin, target - origin)
    }

    pub fn with_range(mut self, tmin: f64, tmax: f64) -> Self {
        self.tmin = tmin;
        self.tmax = tmax;
        self
    }

    pub fn at(self, t: f64) -> Vec3 {
        self.origin + self.dir * t
    }
}

/// A ray/triangle intersection result.
#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub t: f64,
    pub triangle: u32,
    pub point: Vec3,
    /// Barycentric weights for the three triangle vertices.
    pub barycentric: [f64; 3],
    pub normal: Vec3,
    pub front_face: bool,
}

/// A closest-point result.
#[derive(Clone, Copy, Debug)]
pub struct ClosestHit {
    pub distance: f64,
    pub triangle: u32,
    pub point: Vec3,
    pub barycentric: [f64; 3],
}

#[derive(Clone, Copy, Debug)]
struct Node {
    bounds: Bounds3,
    /// Index of the left child for internal nodes; unused for leaves.
    left: u32,
    /// Index of the right child for internal nodes; unused for leaves.
    right: u32,
    /// Number of triangles for leaves, zero for internal nodes.
    count: u32,
    /// Start offset into `order`.
    start: u32,
}

/// A binary BVH over triangles.
#[derive(Clone, Debug)]
pub struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
    triangle_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BvhStats {
    pub nodes: usize,
    pub leaves: usize,
    pub max_depth: usize,
    pub triangles: usize,
}

impl Bvh {
    pub fn build(mesh: &Mesh) -> Result<Self, MeshError> {
        if mesh.is_empty() {
            return Err(MeshError::EmptyMesh);
        }
        mesh.validate(crate::mesh::MeshLimits::default())?;
        let n = mesh.triangle_count();
        let mut order: Vec<u32> = (0..n as u32).collect();
        let mut nodes = Vec::with_capacity(n / 2 + 1);
        let mut centroids = Vec::with_capacity(n);
        let mut bounds = Vec::with_capacity(n);
        for i in 0..n {
            let [a, b, c] = mesh.triangle_points(i).ok_or(MeshError::EmptyMesh)?;
            let tri_bounds = Bounds3::from_points([a, b, c]);
            centroids.push(tri_bounds.center());
            bounds.push(tri_bounds);
        }
        build_node_range(
            &mut order,
            0,
            n,
            &centroids,
            &bounds,
            &mut nodes,
            8,
            0,
        );
        Ok(Self {
            nodes,
            order,
            triangle_count: n,
        })
    }

    pub fn stats(&self) -> BvhStats {
        let mut leaves = 0;
        let mut max_depth = 0;
        for (i, n) in self.nodes.iter().enumerate() {
            if n.count > 0 {
                leaves += 1;
                let mut depth = 0;
                let mut stack = vec![(i as u32, 0usize)];
                while let Some((idx, d)) = stack.pop() {
                    depth = depth.max(d);
                    let node = self.nodes[idx as usize];
                    if node.count == 0 {
                        stack.push((node.left, d + 1));
                        stack.push((node.right, d + 1));
                    }
                }
                max_depth = max_depth.max(depth);
            }
        }
        BvhStats {
            nodes: self.nodes.len(),
            leaves,
            max_depth,
            triangles: self.triangle_count,
        }
    }

    fn traverse_ray(
        &self,
        mesh: &Mesh,
        ray: Ray,
        mut visit: impl FnMut(&RayHit) -> bool,
    ) -> Option<RayHit> {
        let inv = Vec3::new(1.0 / ray.dir.x, 1.0 / ray.dir.y, 1.0 / ray.dir.z);
        let mut best: Option<RayHit> = None;
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() && aabb_hit(&self.nodes[0].bounds, ray, inv) {
            stack.push(0u32);
        }
        while let Some(index) = stack.pop() {
            let node = self.nodes[index as usize];
            let tmax = best.map(|h| h.t).unwrap_or(ray.tmax);
            if !aabb_hit(&node.bounds, ray.with_range(ray.tmin, tmax), inv) {
                continue;
            }
            if node.count > 0 {
                let start = node.start as usize;
                let end = start + node.count as usize;
                for &ti in &self.order[start..end] {
                    let tri = mesh.triangle(ti as usize).unwrap_or([0, 0, 0]);
                    let [a, b, c] = [
                        mesh.position(tri[0] as usize).unwrap_or(Vec3::ZERO),
                        mesh.position(tri[1] as usize).unwrap_or(Vec3::ZERO),
                        mesh.position(tri[2] as usize).unwrap_or(Vec3::ZERO),
                    ];
                    if let Some((t, bary)) = ray_triangle(ray, a, b, c) {
                        let normal = (b - a).cross(c - a).normalize_or_zero();
                        let hit = RayHit {
                            t,
                            triangle: ti,
                            point: a * bary[0] + b * bary[1] + c * bary[2],
                            barycentric: bary,
                            normal,
                            front_face: normal.dot(ray.dir) < 0.0,
                        };
                        if visit(&hit) {
                            if best.map(|b| t < b.t).unwrap_or(true) {
                                best = Some(hit);
                            }
                        }
                    }
                }
            } else {
                stack.push(node.left);
                stack.push(node.right);
            }
        }
        best
    }

    /// The nearest hit along the ray.
    pub fn raycast(&self, mesh: &Mesh, ray: Ray) -> Option<RayHit> {
        self.traverse_ray(mesh, ray, |_| true)
    }

    /// The nearest hit closer than `max_t`.
    pub fn raycast_max(&self, mesh: &Mesh, ray: Ray, max_t: f64) -> Option<RayHit> {
        self.raycast(mesh, mesh_ray_range(ray, max_t))
    }

    /// Every hit along the ray, sorted by increasing `t`.
    pub fn raycast_all(&self, mesh: &Mesh, ray: Ray) -> Vec<RayHit> {
        let mut hits = Vec::new();
        self.traverse_ray(mesh, ray, |h| {
            hits.push(*h);
            false
        });
        hits.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
        hits
    }

    /// True when the ray hits before `max_t`.
    pub fn any_hit(&self, mesh: &Mesh, ray: Ray, max_t: f64) -> bool {
        self.raycast(mesh, mesh_ray_range(ray, max_t)).is_some()
    }

    /// Closest point on the mesh to `p`, optionally bounded by `max_distance`.
    pub fn closest_point(
        &self,
        mesh: &Mesh,
        p: Vec3,
        max_distance: f64,
    ) -> Option<ClosestHit> {
        if self.nodes.is_empty() || !p.is_finite() {
            return None;
        }
        let mut best: Option<ClosestHit> = None;
        let mut best_d2 = max_distance * max_distance;
        let mut stack = Vec::with_capacity(64);
        stack.push(0u32);
        while let Some(index) = stack.pop() {
            let node = self.nodes[index as usize];
            if aabb_distance_sq(&node.bounds, p) > best_d2 {
                continue;
            }
            if node.count > 0 {
                let start = node.start as usize;
                let end = start + node.count as usize;
                for &ti in &self.order[start..end] {
                    let Some([a, b, c]) = mesh.triangle_points(ti as usize) else {
                        continue;
                    };
                    let (point, bary) = closest_point_triangle(p, a, b, c);
                    let d2 = (point - p).length_sq();
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best = Some(ClosestHit {
                            distance: d2.sqrt(),
                            triangle: ti,
                            point,
                            barycentric: bary,
                        });
                    }
                }
            } else {
                let l = node.left;
                let r = node.right;
                let dl = aabb_distance_sq(&self.nodes[l as usize].bounds, p);
                let dr = aabb_distance_sq(&self.nodes[r as usize].bounds, p);
                // Push the farther child first so the nearer is processed first.
                if dl < dr {
                    stack.push(r);
                    stack.push(l);
                } else {
                    stack.push(l);
                    stack.push(r);
                }
            }
        }
        best
    }

    /// Append all triangle indices whose bounds overlap `bounds`.
    pub fn overlapping(&self, mesh: &Mesh, bounds: &Bounds3, out: &mut Vec<u32>) {
        out.clear();
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = vec![0u32];
        while let Some(index) = stack.pop() {
            let node = self.nodes[index as usize];
            if !node.bounds.intersects(bounds) {
                continue;
            }
            if node.count > 0 {
                let start = node.start as usize;
                let end = start + node.count as usize;
                for &ti in &self.order[start..end] {
                    if let Some([a, b, c]) = mesh.triangle_points(ti as usize) {
                        let tb = Bounds3::from_points([a, b, c]);
                        if tb.intersects(bounds) {
                            out.push(ti);
                        }
                    }
                }
            } else {
                stack.push(node.left);
                stack.push(node.right);
            }
        }
    }
}

fn mesh_ray_range(mut ray: Ray, max_t: f64) -> Ray {
    ray.tmax = ray.tmax.min(max_t);
    ray
}

/// Build a BVH with an explicit range, returning the root index.
fn build_node_range(
    order: &mut [u32],
    start: usize,
    count: usize,
    centroids: &[Vec3],
    bounds: &[Bounds3],
    nodes: &mut Vec<Node>,
    leaf_size: usize,
    depth: usize,
) -> u32 {
    let mut node_bounds = Bounds3::empty();
    let mut centroid_bounds = Bounds3::empty();
    for &ti in &order[start..start + count] {
        let ti = ti as usize;
        node_bounds.expand(bounds[ti]);
        centroid_bounds.expand_point(centroids[ti]);
    }
    let index = nodes.len() as u32;
    if count <= leaf_size || depth >= 48 {
        nodes.push(Node {
            bounds: node_bounds,
            left: 0,
            right: 0,
            count: count as u32,
            start: start as u32,
        });
        return index;
    }
    let size = centroid_bounds.size();
    let axis = if size.x >= size.y && size.x >= size.z {
        0
    } else if size.y >= size.z {
        1
    } else {
        2
    };
    let mid = start + count / 2;
    order[start..start + count].select_nth_unstable_by(count / 2, |&a, &b| {
        let ca = centroids[a as usize].component(axis);
        let cb = centroids[b as usize].component(axis);
        ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
    });
    nodes.push(Node {
        bounds: node_bounds,
        left: 0,
        right: 0,
        count: 0,
        start: start as u32,
    });
    let left = build_node_range(
        order,
        start,
        count / 2,
        centroids,
        bounds,
        nodes,
        leaf_size,
        depth + 1,
    );
    let right = nodes.len() as u32;
    let _ = build_node_range(
        order,
        mid,
        count - count / 2,
        centroids,
        bounds,
        nodes,
        leaf_size,
        depth + 1,
    );
    nodes[index as usize].left = left;
    nodes[index as usize].right = right;
    index
}

fn aabb_hit(bounds: &Bounds3, ray: Ray, inv: Vec3) -> bool {
    let mut tmin = ray.tmin;
    let mut tmax = ray.tmax;
    for axis in 0..3 {
        let o = ray.origin.component(axis);
        let d = ray.dir.component(axis);
        let lo = bounds.min.component(axis);
        let hi = bounds.max.component(axis);
        if d.abs() < 1.0e-300 {
            if o < lo || o > hi {
                return false;
            }
            continue;
        }
        let inv_d = inv.component(axis);
        let mut t0 = (lo - o) * inv_d;
        let mut t1 = (hi - o) * inv_d;
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        tmin = tmin.max(t0);
        tmax = tmax.min(t1);
        if tmin > tmax {
            return false;
        }
    }
    true
}

fn aabb_distance_sq(bounds: &Bounds3, p: Vec3) -> f64 {
    let mut d2 = 0.0;
    for axis in 0..3 {
        let v = p.component(axis);
        let lo = bounds.min.component(axis);
        let hi = bounds.max.component(axis);
        if v < lo {
            d2 += (lo - v) * (lo - v);
        } else if v > hi {
            d2 += (v - hi) * (v - hi);
        }
    }
    d2
}

/// Watertight ray/triangle intersection with barycentric coordinates.
pub fn ray_triangle(
    ray: Ray,
    a: Vec3,
    b: Vec3,
    c: Vec3,
) -> Option<(f64, [f64; 3])> {
    if !ray.origin.is_finite() || !ray.dir.is_finite() {
        return None;
    }
    let ax = ray.dir.x.abs();
    let ay = ray.dir.y.abs();
    let az = ray.dir.z.abs();
    let kz = if ax > ay && ax > az {
        0
    } else if ay > az {
        1
    } else {
        2
    };
    let mut kx = (kz + 1) % 3;
    let mut ky = (kx + 1) % 3;
    if ray.dir.component(kz) < 0.0 {
        std::mem::swap(&mut kx, &mut ky);
    }
    let dkz = ray.dir.component(kz);
    if dkz == 0.0 {
        return None;
    }
    let sx = ray.dir.component(kx) / dkz;
    let sy = ray.dir.component(ky) / dkz;
    let sz = 1.0 / dkz;

    let mut p = [[0.0f64; 3]; 3];
    for (i, v) in [a, b, c].into_iter().enumerate() {
        let dx = v.component(kx) - ray.origin.component(kx);
        let dy = v.component(ky) - ray.origin.component(ky);
        let dz = v.component(kz) - ray.origin.component(kz);
        p[i][0] = dx - sx * dz;
        p[i][1] = dy - sy * dz;
        p[i][2] = dz * sz;
    }
    let (ax, ay, az) = (p[0][0], p[0][1], p[0][2]);
    let (bx, by, bz) = (p[1][0], p[1][1], p[1][2]);
    let (cx, cy, cz) = (p[2][0], p[2][1], p[2][2]);
    let u = cx * by - cy * bx;
    let v = ax * cy - ay * cx;
    let w = bx * ay - by * ax;
    if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
        return None;
    }
    let det = u + v + w;
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let t = (az * u + bz * v + cz * w) / det;
    if !t.is_finite() || t < ray.tmin || t > ray.tmax {
        return None;
    }
    Some((t, [u / det, v / det, w / det]))
}

/// Closest point on a triangle, with barycentric weights (Ericson).
pub fn closest_point_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> (Vec3, [f64; 3]) {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (a + ab * v, [1.0 - v, v, 0.0]);
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (c, [0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (a + ac * w, [1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * w, [0.0, 1.0 - w, w]);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    (a + ab * v + ac * w, [1.0 - v - w, v, w])
}

/// A brute-force reference ray caster, used by tests and small meshes.
pub fn raycast_bruteforce(mesh: &Mesh, ray: Ray) -> Option<RayHit> {
    let mut best: Option<RayHit> = None;
    for i in 0..mesh.triangle_count() {
        let [a, b, c] = mesh.triangle_points(i)?;
        if let Some((t, bary)) = ray_triangle(ray, a, b, c) {
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let hit = RayHit {
                t,
                triangle: i as u32,
                point: a * bary[0] + b * bary[1] + c * bary[2],
                barycentric: bary,
                normal,
                front_face: normal.dot(ray.dir) < 0.0,
            };
            if best.map(|b| t < b.t).unwrap_or(true) {
                best = Some(hit);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives;

    #[test]
    fn bvh_builds_for_box() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let bvh = Bvh::build(&m).unwrap();
        let s = bvh.stats();
        assert_eq!(s.triangles, 12);
        assert!(s.nodes >= 1);
        assert!(s.leaves >= 1);
        assert!(s.max_depth < 48);
    }

    #[test]
    fn ray_hits_box_top() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let bvh = Bvh::build(&m).unwrap();
        let ray = Ray::new(Vec3::new(0.2, 0.1, 5.0), -Vec3::Z).unwrap();
        let hit = bvh.raycast(&m, ray).unwrap();
        assert!((hit.t - 4.0).abs() < 1e-12);
        assert!((hit.point.z - 1.0).abs() < 1e-12);
        assert!(hit.front_face);
    }

    #[test]
    fn near_miss_does_not_hit() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let bvh = Bvh::build(&m).unwrap();
        let ray = Ray::new(Vec3::new(5.0, 0.0, 0.0), -Vec3::Z).unwrap();
        assert!(bvh.raycast(&m, ray).is_none());
    }

    #[test]
    fn all_hits_through_hollow_box() {
        let m = primitives::hollow_box(Vec3::new(10.0, 10.0, 10.0), 1.0).unwrap();
        let bvh = Bvh::build(&m).unwrap();
        let ray = Ray::new(Vec3::new(0.3, 0.2, 20.0), -Vec3::Z).unwrap();
        let hits = bvh.raycast_all(&m, ray);
        assert_eq!(hits.len(), 4, "hits={}", hits.len());
        let slopes: Vec<f64> = hits.iter().map(|h| h.t).collect();
        for w in slopes.windows(2) {
            assert!(w[0] <= w[1]);
        }
    }

    #[test]
    fn bvh_matches_bruteforce() {
        let m = primitives::sphere(2.0, 12, 16).unwrap();
        let bvh = Bvh::build(&m).unwrap();
        let origins = [
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::new(3.0, 0.0, 2.0),
            Vec3::new(0.3, -0.4, 4.0),
        ];
        let dirs = [
            -Vec3::Z,
            Vec3::new(-1.0, 0.1, -0.5),
            Vec3::new(-0.1, 0.2, -1.0),
        ];
        for o in origins {
            for d in dirs {
                let ray = Ray::new(o, d).unwrap();
                let a = bvh.raycast(&m, ray);
                let b = raycast_bruteforce(&m, ray);
                match (a, b) {
                    (Some(a), Some(b)) => assert!((a.t - b.t).abs() < 1e-9),
                    (None, None) => {}
                    _ => panic!("BVH and brute force disagree: {:?} {:?} ray={:?}", a.map(|h| h.t), b.map(|h| h.t), ray),
                }
            }
        }
    }

    #[test]
    fn closest_point_on_box() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let bvh = Bvh::build(&m).unwrap();
        let hit = bvh.closest_point(&m, Vec3::new(3.0, 0.0, 0.0), 10.0).unwrap();
        assert!((hit.distance - 2.0).abs() < 1e-12);
        assert!((hit.point.x - 1.0).abs() < 1e-12);
    }

    #[test]
    fn closest_point_triangle_corners_and_edges() {
        let a = Vec3::ZERO;
        let b = Vec3::X;
        let c = Vec3::Y;
        let (p, bary) = closest_point_triangle(Vec3::new(2.0, 0.0, 0.0), a, b, c);
        assert!((p - Vec3::X).length() < 1e-12);
        assert!((bary[1] - 1.0).abs() < 1e-12);
        let (p, _) = closest_point_triangle(Vec3::new(0.25, 0.25, 5.0), a, b, c);
        assert!(p.z.abs() < 1e-12);
        assert!((p.x - 0.25).abs() < 1e-12);
        assert!((p.y - 0.25).abs() < 1e-12);
    }
}

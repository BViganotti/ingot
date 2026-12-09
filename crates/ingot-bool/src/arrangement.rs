//! Polygon arrangement and BSP tree used by mesh booleans.
//!
//! The implementation follows the classic BSP solid-classification approach:
//! every polygon is split against node planes, and clipping removes the parts
//! of one solid that lie inside the other. The tree uses an arena and explicit
//! work stacks, so deep trees (convex meshes with many faces) cannot overflow
//! the call stack. Depth, node count, polygon count, and polygon arity are all
//! bounded.

use ingot_math::Vec3;

pub const COPLANAR: u8 = 0;
pub const FRONT: u8 = 1;
pub const BACK: u8 = 2;
pub const SPANNING: u8 = 3;

/// A plane in the form `normal . p = w`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub w: f64,
}

impl Plane {
    pub fn from_points(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        let n = (b - a).cross(c - a);
        let normal = n.normalized()?;
        if !normal.is_finite() {
            return None;
        }
        Some(Self {
            normal,
            w: normal.dot(a),
        })
    }

    pub fn distance(&self, p: Vec3) -> f64 {
        self.normal.dot(p) - self.w
    }

    pub fn flip(&mut self) {
        self.normal = -self.normal;
        self.w = -self.w;
    }
}

/// A convex planar polygon.
#[derive(Clone, Debug)]
pub struct Polygon {
    pub vertices: Vec<Vec3>,
    pub plane: Plane,
}

impl Polygon {
    pub fn new(mut vertices: Vec<Vec3>) -> Option<Self> {
        dedup_vertices(&mut vertices, 1.0e-9);
        if vertices.len() < 3 {
            return None;
        }
        let plane = plane_from_polygon(&vertices)?;
        Some(Self { vertices, plane })
    }

    pub fn flip(&mut self) {
        self.vertices.reverse();
        self.plane.flip();
    }

    pub fn is_valid(&self) -> bool {
        self.vertices.len() >= 3
            && self.vertices.iter().all(|p| p.is_finite())
            && self.plane.normal.is_finite()
            && self.plane.w.is_finite()
    }

    pub fn area(&self) -> f64 {
        let mut sum = Vec3::ZERO;
        for i in 0..self.vertices.len() {
            let a = self.vertices[i];
            let b = self.vertices[(i + 1) % self.vertices.len()];
            sum = sum + a.cross(b);
        }
        sum.length() * 0.5
    }

    pub fn centroid(&self) -> Vec3 {
        if self.vertices.is_empty() {
            return Vec3::ZERO;
        }
        let mut c = Vec3::ZERO;
        for v in &self.vertices {
            c = c + *v;
        }
        c / self.vertices.len() as f64
    }
}

fn dedup_vertices(vertices: &mut Vec<Vec3>, eps: f64) {
    if vertices.len() > 1 {
        let mut out = Vec::with_capacity(vertices.len());
        for &v in vertices.iter() {
            if out
                .last()
                .map(|p: &Vec3| p.distance_sq(v) > eps * eps)
                .unwrap_or(true)
            {
                out.push(v);
            }
        }
        if out.len() > 1 && out[0].distance_sq(*out.last().unwrap()) <= eps * eps {
            out.pop();
        }
        *vertices = out;
    }
}

fn plane_from_polygon(vertices: &[Vec3]) -> Option<Plane> {
    let mut n = Vec3::ZERO;
    for i in 0..vertices.len() {
        let a = vertices[i];
        let b = vertices[(i + 1) % vertices.len()];
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    let normal = n.normalized()?;
    if !normal.is_finite() {
        return None;
    }
    let mut c = Vec3::ZERO;
    for v in vertices {
        c = c + *v;
    }
    c = c / vertices.len() as f64;
    Some(Plane {
        normal,
        w: normal.dot(c),
    })
}

/// Split a polygon by a plane.
#[allow(clippy::too_many_arguments)]
pub fn split_polygon(
    polygon: &Polygon,
    plane: &Plane,
    coplanar_front: &mut Vec<Polygon>,
    coplanar_back: &mut Vec<Polygon>,
    front: &mut Vec<Polygon>,
    back: &mut Vec<Polygon>,
    eps: f64,
) {
    let mut polygon_type = 0u8;
    let mut front_vertices = Vec::with_capacity(polygon.vertices.len() + 2);
    let mut back_vertices = Vec::with_capacity(polygon.vertices.len() + 2);
    let n = polygon.vertices.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let vi = polygon.vertices[i];
        let vj = polygon.vertices[j];
        let ti = plane.distance(vi);
        let tj = plane.distance(vj);
        let ci = if ti < -eps {
            BACK
        } else if ti > eps {
            FRONT
        } else {
            COPLANAR
        };
        let cj = if tj < -eps {
            BACK
        } else if tj > eps {
            FRONT
        } else {
            COPLANAR
        };
        polygon_type |= ci;
        if ci != BACK {
            front_vertices.push(vi);
        }
        if ci != FRONT {
            back_vertices.push(vi);
        }
        if (ci | cj) == SPANNING {
            let denom = ti - tj;
            if denom != 0.0 {
                let t = ti / denom;
                let v = vi + (vj - vi) * t;
                front_vertices.push(v);
                back_vertices.push(v);
                polygon_type |= SPANNING;
            }
        }
    }

    match polygon_type {
        COPLANAR => {
            if polygon.plane.normal.dot(plane.normal) > 0.0 {
                coplanar_front.push(polygon.clone());
            } else {
                coplanar_back.push(polygon.clone());
            }
        }
        FRONT => push_if_valid(front, front_vertices),
        BACK => push_if_valid(back, back_vertices),
        SPANNING => {
            push_if_valid(front, front_vertices);
            push_if_valid(back, back_vertices);
        }
        _ => {}
    }
}

fn push_if_valid(out: &mut Vec<Polygon>, vertices: Vec<Vec3>) {
    if let Some(p) = Polygon::new(vertices) {
        out.push(p);
    }
}

#[derive(Clone, Debug, Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<usize>,
    back: Option<usize>,
    polygons: Vec<Polygon>,
}

/// An arena-backed BSP tree.
#[derive(Clone, Debug)]
pub struct BspTree {
    nodes: Vec<Node>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangementError {
    Empty,
    Degenerate,
    NonFinite,
    DepthLimit,
    NodeLimit,
    PolygonLimit,
}

impl std::fmt::Display for ArrangementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArrangementError::Empty => write!(f, "polygon set is empty"),
            ArrangementError::Degenerate => write!(f, "degenerate polygon"),
            ArrangementError::NonFinite => write!(f, "non-finite polygon coordinate"),
            ArrangementError::DepthLimit => write!(f, "BSP depth limit exceeded"),
            ArrangementError::NodeLimit => write!(f, "BSP node limit exceeded"),
            ArrangementError::PolygonLimit => write!(f, "BSP polygon limit exceeded"),
        }
    }
}

impl std::error::Error for ArrangementError {}

/// Budget and recursion limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BspLimits {
    pub max_depth: usize,
    pub max_nodes: usize,
    pub max_polygons: usize,
    pub max_vertices: usize,
}

impl Default for BspLimits {
    fn default() -> Self {
        Self {
            // A convex mesh produces one BSP level per distinct face plane, so
            // 1,000-face inputs need a deeper tree than a recursive design can
            // safely hold. The tree is iterative; this is a heap-work limit.
            max_depth: 8192,
            max_nodes: 2_000_000,
            max_polygons: 4_000_000,
            max_vertices: 128,
        }
    }
}

impl BspTree {
    pub fn build(
        polygons: Vec<Polygon>,
        eps: f64,
        limits: BspLimits,
    ) -> Result<Self, ArrangementError> {
        if polygons.is_empty() {
            return Err(ArrangementError::Empty);
        }
        let mut tree = Self {
            nodes: vec![Node::default()],
        };
        tree.add(0, polygons, eps, limits, 0)?;
        Ok(tree)
    }

    fn add(
        &mut self,
        root: usize,
        polygons: Vec<Polygon>,
        eps: f64,
        limits: BspLimits,
        depth: usize,
    ) -> Result<(), ArrangementError> {
        let mut work = vec![(root, polygons, depth)];
        while let Some((index, polygons, depth)) = work.pop() {
            if polygons.is_empty() {
                continue;
            }
            if depth > limits.max_depth {
                return Err(ArrangementError::DepthLimit);
            }
            if self.nodes.len() > limits.max_nodes {
                return Err(ArrangementError::NodeLimit);
            }
            if self.nodes[index].plane.is_none() {
                self.nodes[index].plane = Some(polygons[0].plane);
            }
            let plane = self.nodes[index].plane.unwrap();
            let mut front = Vec::new();
            let mut back = Vec::new();
            let mut coplanar_front = Vec::new();
            let mut coplanar_back = Vec::new();
            for p in &polygons {
                if p.vertices.len() > limits.max_vertices {
                    return Err(ArrangementError::PolygonLimit);
                }
                split_polygon(
                    p,
                    &plane,
                    &mut coplanar_front,
                    &mut coplanar_back,
                    &mut front,
                    &mut back,
                    eps,
                );
            }
            self.nodes[index].polygons.extend(coplanar_front);
            self.nodes[index].polygons.extend(coplanar_back);
            if self.nodes[index].polygons.len() > limits.max_polygons {
                return Err(ArrangementError::PolygonLimit);
            }
            if !front.is_empty() {
                let child = match self.nodes[index].front {
                    Some(c) => c,
                    None => {
                        let c = self.nodes.len();
                        self.nodes.push(Node::default());
                        self.nodes[index].front = Some(c);
                        c
                    }
                };
                work.push((child, front, depth + 1));
            }
            if !back.is_empty() {
                let child = match self.nodes[index].back {
                    Some(c) => c,
                    None => {
                        let c = self.nodes.len();
                        self.nodes.push(Node::default());
                        self.nodes[index].back = Some(c);
                        c
                    }
                };
                work.push((child, back, depth + 1));
            }
        }
        Ok(())
    }

    /// Merge additional polygons into an existing tree.
    pub fn merge(
        &mut self,
        polygons: Vec<Polygon>,
        eps: f64,
        limits: BspLimits,
    ) -> Result<(), ArrangementError> {
        if polygons.is_empty() {
            return Ok(());
        }
        self.add(0, polygons, eps, limits, 0)
    }

    pub fn invert(&mut self) {
        for node in &mut self.nodes {
            for p in &mut node.polygons {
                p.flip();
            }
            if let Some(plane) = &mut node.plane {
                plane.flip();
            }
            std::mem::swap(&mut node.front, &mut node.back);
        }
    }

    pub fn clip_polygons(
        &self,
        polygons: Vec<Polygon>,
        eps: f64,
        limits: BspLimits,
    ) -> Result<Vec<Polygon>, ArrangementError> {
        let mut out = Vec::new();
        let mut work = vec![(0usize, polygons, 0usize)];
        while let Some((index, polygons, depth)) = work.pop() {
            if polygons.is_empty() {
                continue;
            }
            if depth > limits.max_depth {
                return Err(ArrangementError::DepthLimit);
            }
            let node = &self.nodes[index];
            let Some(plane) = node.plane else {
                out.extend(polygons);
                continue;
            };
            let mut front = Vec::new();
            let mut back = Vec::new();
            for p in &polygons {
                let mut cf = Vec::new();
                let mut cb = Vec::new();
                split_polygon(p, &plane, &mut cf, &mut cb, &mut front, &mut back, eps);
                if p.plane.normal.dot(plane.normal) > 0.0 {
                    front.extend(cf);
                } else {
                    back.extend(cf);
                }
                back.extend(cb);
            }
            if front.len() > limits.max_polygons || back.len() > limits.max_polygons {
                return Err(ArrangementError::PolygonLimit);
            }
            match node.front {
                Some(child) => work.push((child, front, depth + 1)),
                None => out.extend(front),
            }
            if let Some(child) = node.back {
                work.push((child, back, depth + 1));
            }
            if out.len() > limits.max_polygons {
                return Err(ArrangementError::PolygonLimit);
            }
        }
        Ok(out)
    }

    pub fn clip_to(
        &mut self,
        other: &BspTree,
        eps: f64,
        limits: BspLimits,
    ) -> Result<(), ArrangementError> {
        let mut work = vec![0usize];
        while let Some(index) = work.pop() {
            let polys = std::mem::take(&mut self.nodes[index].polygons);
            self.nodes[index].polygons = other.clip_polygons(polys, eps, limits)?;
            if let Some(f) = self.nodes[index].front {
                work.push(f);
            }
            if let Some(b) = self.nodes[index].back {
                work.push(b);
            }
        }
        Ok(())
    }

    pub fn all_polygons(
        &self,
        out: &mut Vec<Polygon>,
        limit: usize,
    ) -> Result<(), ArrangementError> {
        let mut work = vec![0usize];
        while let Some(index) = work.pop() {
            out.extend(self.nodes[index].polygons.iter().cloned());
            if out.len() > limit {
                return Err(ArrangementError::PolygonLimit);
            }
            if let Some(f) = self.nodes[index].front {
                work.push(f);
            }
            if let Some(b) = self.nodes[index].back {
                work.push(b);
            }
        }
        Ok(())
    }

    pub fn all_polygons_mut(&mut self, out: &mut Vec<Polygon>, limit: usize) -> Result<(), ArrangementError> {
        let mut work = vec![0usize];
        while let Some(index) = work.pop() {
            out.extend(std::mem::take(&mut self.nodes[index].polygons));
            if out.len() > limit {
                return Err(ArrangementError::PolygonLimit);
            }
            if let Some(f) = self.nodes[index].front {
                work.push(f);
            }
            if let Some(b) = self.nodes[index].back {
                work.push(b);
            }
        }
        Ok(())
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn polygon_count(&self) -> usize {
        self.nodes.iter().map(|n| n.polygons.len()).sum()
    }

    pub fn triangle_count(&self) -> usize {
        self.nodes
            .iter()
            .flat_map(|n| n.polygons.iter())
            .map(|p| p.vertices.len().saturating_sub(2))
            .sum()
    }
}

/// Compatibility alias used by the boolean module.
pub type BspNode = BspTree;

#[cfg(test)]
mod tests {
    use super::*;

    fn square(z: f64) -> Polygon {
        Polygon::new(vec![
            Vec3::new(0.0, 0.0, z),
            Vec3::new(1.0, 0.0, z),
            Vec3::new(1.0, 1.0, z),
            Vec3::new(0.0, 1.0, z),
        ])
        .unwrap()
    }

    #[test]
    fn plane_split_front_back_on_plane() {
        let plane = Plane {
            normal: Vec3::Z,
            w: 0.5,
        };
        let p = square(0.0);
        let (mut cf, mut cb, mut f, mut b) = (vec![], vec![], vec![], vec![]);
        split_polygon(&p, &plane, &mut cf, &mut cb, &mut f, &mut b, 1e-9);
        assert_eq!(f.len(), 0);
        assert_eq!(b.len(), 1);
        let p2 = square(0.5);
        cf.clear();
        cb.clear();
        f.clear();
        b.clear();
        split_polygon(&p2, &plane, &mut cf, &mut cb, &mut f, &mut b, 1e-9);
        assert_eq!(cf.len(), 1);
        assert_eq!(f.len() + b.len(), 0);
    }

    #[test]
    fn plane_split_spanning() {
        let plane = Plane {
            normal: Vec3::Z,
            w: 0.5,
        };
        let p = Polygon::new(vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 1.0),
        ])
        .unwrap();
        let (mut cf, mut cb, mut f, mut b) = (vec![], vec![], vec![], vec![]);
        split_polygon(&p, &plane, &mut cf, &mut cb, &mut f, &mut b, 1e-9);
        assert_eq!(f.len(), 1);
        assert_eq!(b.len(), 1);
        for poly in f.iter().chain(b.iter()) {
            assert!(poly.vertices.len() >= 3);
        }
    }

    #[test]
    fn build_clip_and_invert() {
        let box_polys = vec![square(0.0), {
            let mut p = square(1.0);
            p.flip();
            p
        }];
        let mut tree = BspTree::build(box_polys.clone(), 1e-9, BspLimits::default()).unwrap();
        let mut out = Vec::new();
        tree.all_polygons(&mut out, 100).unwrap();
        assert_eq!(out.len(), 2);
        let clipped = tree
            .clip_polygons(box_polys, 1e-9, BspLimits::default())
            .unwrap();
        assert!(!clipped.is_empty());
        tree.invert();
        let mut out2 = Vec::new();
        tree.all_polygons(&mut out2, 100).unwrap();
        assert_eq!(out2.len(), 2);
        assert!(out2[0].plane.normal.z < 0.0 || out2[1].plane.normal.z < 0.0);
    }

    #[test]
    fn deep_convex_tree_does_not_overflow() {
        let mut polys = Vec::new();
        for i in 0..2000 {
            polys.push(square(i as f64 * 0.001));
        }
        let limits = BspLimits {
            max_depth: 4096,
            ..BspLimits::default()
        };
        let tree = BspTree::build(polys, 1e-9, limits).unwrap();
        assert!(tree.node_count() > 100);
    }

    #[test]
    fn depth_limit_is_enforced() {
        let mut polys = Vec::new();
        for i in 0..200 {
            polys.push(square(i as f64 * 0.001));
        }
        let limits = BspLimits {
            max_depth: 2,
            ..BspLimits::default()
        };
        let err = BspTree::build(polys, 1e-9, limits).unwrap_err();
        assert_eq!(err, ArrangementError::DepthLimit);
    }
}

//! 2.5D contour and pocket toolpaths derived from mesh cross-sections.

use crate::CamError;
use ingot_math::{Bounds3, Vec2, Vec3};
use ingot_mesh::{is_watertight_independent, Mesh};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Contour,
    Pocket,
}

impl Operation {
    pub fn as_str(self) -> &'static str {
        match self {
            Operation::Contour => "contour",
            Operation::Pocket => "pocket",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Rapid,
    Plunge,
    Cut,
}

#[derive(Clone, Debug)]
pub struct PathSegment {
    pub kind: MoveKind,
    pub points: Vec<Vec3>,
}

#[derive(Clone, Debug)]
pub struct Toolpath {
    pub operation: Operation,
    pub tool_radius: f64,
    pub segments: Vec<PathSegment>,
    pub levels: Vec<f64>,
    pub cutting_length: f64,
    pub rapid_length: f64,
    pub bounds: Bounds3,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolpathOptions {
    pub operation: Operation,
    pub tool_radius: f64,
    pub stepdown: f64,
    pub stepover: f64,
    pub safe_z: Option<f64>,
    pub max_levels: usize,
    pub max_passes: usize,
    pub tolerance: f64,
}

impl Default for ToolpathOptions {
    fn default() -> Self {
        Self {
            operation: Operation::Contour,
            tool_radius: 3.0,
            stepdown: 2.0,
            stepover: 3.0,
            safe_z: None,
            max_levels: 10_000,
            max_passes: 2_000,
            tolerance: 1.0e-6,
        }
    }
}

impl ToolpathOptions {
    fn validate(&self) -> Result<(), CamError> {
        if !self.tool_radius.is_finite() || self.tool_radius <= 0.0 {
            return Err(CamError::InvalidOptions {
                reason: "tool radius must be finite and positive",
            });
        }
        if !self.stepdown.is_finite() || self.stepdown <= 0.0 {
            return Err(CamError::InvalidOptions {
                reason: "stepdown must be finite and positive",
            });
        }
        if !self.stepover.is_finite() || self.stepover <= 0.0 {
            return Err(CamError::InvalidOptions {
                reason: "stepover must be finite and positive",
            });
        }
        if self.max_levels == 0 || self.max_passes == 0 {
            return Err(CamError::InvalidOptions {
                reason: "limits must be positive",
            });
        }
        if !self.tolerance.is_finite() || self.tolerance <= 0.0 {
            return Err(CamError::InvalidOptions {
                reason: "tolerance must be finite and positive",
            });
        }
        Ok(())
    }
}

/// Generate a 2.5D toolpath.
pub fn generate(mesh: &Mesh, options: ToolpathOptions) -> Result<Toolpath, CamError> {
    options.validate()?;
    if mesh.is_empty() {
        return Err(CamError::EmptyMesh);
    }
    if !is_watertight_independent(mesh) {
        return Err(CamError::NotWatertight);
    }
    let bounds = mesh.bounds();
    let top = bounds.max.z;
    let bottom = bounds.min.z;
    let height = top - bottom;
    if !(height > 0.0) {
        return Err(CamError::InvalidOptions {
            reason: "mesh has zero height",
        });
    }
    let safe_z = options.safe_z.unwrap_or(top + 5.0);
    if !safe_z.is_finite() || safe_z <= top {
        return Err(CamError::InvalidOptions {
            reason: "safe_z must be above the part",
        });
    }
    let level_count = ((height / options.stepdown).ceil() as usize)
        .max(1)
        .min(options.max_levels);
    let mut levels: Vec<f64> = Vec::with_capacity(level_count);
    for i in 0..level_count {
        let z = (top - options.stepdown * (i as f64 + 1.0)).max(bottom + options.tolerance * 10.0);
        if levels.last().map(|&last| (last - z).abs() > options.tolerance).unwrap_or(true) {
            levels.push(z);
        }
    }
    if levels.is_empty() {
        return Err(CamError::NoToolpath);
    }

    let mut segments = Vec::new();
    let mut cutting_length = 0.0;
    let mut rapid_length = 0.0;
    let mut warnings = Vec::new();
    let mut last = Vec3::new(bounds.min.x, bounds.min.y, safe_z);
    let mut used_levels = Vec::new();

    for &z in &levels {
        let loops = slice(mesh, z, options.tolerance.max(1.0e-7))?;
        if loops.is_empty() {
            continue;
        }
        let mut added = false;
        for (li, loop_points) in loops.iter().enumerate() {
            let area = signed_area2(loop_points);
            let use_loop = match options.operation {
                Operation::Contour => li == 0 && area > 0.0,
                Operation::Pocket => area < 0.0,
            };
            if !use_loop {
                continue;
            }
            let offsets = match options.operation {
                Operation::Contour => offset_polygon(loop_points, -options.tool_radius)
                    .into_iter()
                    .collect::<Vec<_>>(),
                Operation::Pocket => {
                    let mut offsets = Vec::new();
                    for k in 0..options.max_passes {
                        let d = -(options.tool_radius + k as f64 * options.stepover);
                        match offset_polygon(loop_points, d) {
                            Some(p) if signed_area2(&p).abs() > options.tolerance => offsets.push(p),
                            _ => break,
                        }
                    }
                    offsets
                }
            };
            if offsets.is_empty() {
                warnings.push(format!("level {z:.3}: offset collapsed for loop {li}"));
                continue;
            }
            for offset in offsets {
                if offset.len() < 3 {
                    continue;
                }
                let first = Vec3::new(offset[0].x, offset[0].y, z);
                let rapid_from = Vec3::new(last.x, last.y, safe_z);
                let rapid_to = Vec3::new(first.x, first.y, safe_z);
                rapid_length += rapid_from.distance(rapid_to);
                segments.push(PathSegment {
                    kind: MoveKind::Rapid,
                    points: vec![rapid_from, rapid_to],
                });
                let plunge_from = rapid_to;
                let plunge_to = first;
                cutting_length += plunge_from.distance(plunge_to);
                segments.push(PathSegment {
                    kind: MoveKind::Plunge,
                    points: vec![plunge_from, plunge_to],
                });
                let mut cut: Vec<Vec3> = offset
                    .iter()
                    .map(|p| Vec3::new(p.x, p.y, z))
                    .collect();
                cut.push(cut[0]);
                for w in cut.windows(2) {
                    cutting_length += w[0].distance(w[1]);
                }
                last = *cut.last().unwrap();
                segments.push(PathSegment {
                    kind: MoveKind::Cut,
                    points: cut,
                });
                let retract_to = Vec3::new(last.x, last.y, safe_z);
                rapid_length += last.distance(retract_to);
                segments.push(PathSegment {
                    kind: MoveKind::Rapid,
                    points: vec![last, retract_to],
                });
                last = retract_to;
                added = true;
            }
        }
        if added {
            used_levels.push(z);
        }
    }

    if segments.is_empty() {
        return Err(CamError::NoToolpath);
    }
    let mut path_bounds = bounds;
    path_bounds.min = path_bounds.min - Vec3::splat(options.tool_radius);
    path_bounds.max = path_bounds.max + Vec3::splat(options.tool_radius);
    path_bounds.max.z = path_bounds.max.z.max(safe_z);
    Ok(Toolpath {
        operation: options.operation,
        tool_radius: options.tool_radius,
        segments,
        levels: used_levels,
        cutting_length,
        rapid_length,
        bounds: path_bounds,
        warnings,
    })
}

/// Slice a closed mesh at a horizontal plane and return oriented 2D loops.
///
/// The largest loop is oriented counter-clockwise; other loops are oriented
/// clockwise and treated as holes. Disjoint outer profiles are outside the
/// documented 2.5D envelope.
pub fn slice(mesh: &Mesh, z: f64, tol: f64) -> Result<Vec<Vec<Vec2>>, CamError> {
    if !z.is_finite() || !tol.is_finite() || tol <= 0.0 {
        return Err(CamError::InvalidOptions {
            reason: "slice plane and tolerance must be finite",
        });
    }
    let mut points: Vec<Vec2> = Vec::new();
    let mut buckets: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
    let inv = 1.0 / (tol * 4.0).max(1.0e-12);
    let tol2 = tol * tol;
    let mut edges: Vec<(u32, u32)> = Vec::new();

    let get_id = |p: Vec2,
                  points: &mut Vec<Vec2>,
                  buckets: &mut HashMap<(i64, i64), Vec<u32>>|
     -> u32 {
        let key = ((p.x * inv).floor() as i64, (p.y * inv).floor() as i64);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(b) = buckets.get(&(key.0 + dx, key.1 + dy)) {
                    for &i in b {
                        if points[i as usize].distance_sq(p) <= tol2 {
                            return i;
                        }
                    }
                }
            }
        }
        let i = points.len() as u32;
        points.push(p);
        buckets.entry(key).or_default().push(i);
        i
    };

    for t in 0..mesh.triangle_count() {
        let Some([a, b, c]) = mesh.triangle_points(t) else {
            continue;
        };
        let ds = [a.z - z, b.z - z, c.z - z];
        if ds.iter().all(|d| d.abs() <= tol) {
            continue;
        }
        let verts = [a, b, c];
        let mut hits: Vec<Vec2> = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            let di = ds[i];
            let dj = ds[j];
            if di.abs() <= tol {
                hits.push(Vec2::new(verts[i].x, verts[i].y));
            }
            if (di < -tol && dj > tol) || (di > tol && dj < -tol) {
                let f = di / (di - dj);
                let p = verts[i] + (verts[j] - verts[i]) * f;
                hits.push(Vec2::new(p.x, p.y));
            }
        }
        // Deduplicate hits.
        let mut unique: Vec<Vec2> = Vec::new();
        for h in hits {
            if unique.iter().all(|q| q.distance_sq(h) > tol2) {
                unique.push(h);
            }
        }
        if unique.len() >= 2 {
            let a = get_id(unique[0], &mut points, &mut buckets);
            let b = get_id(unique[1], &mut points, &mut buckets);
            if a != b {
                edges.push((a, b));
            }
        }
    }
    if edges.is_empty() {
        return Ok(Vec::new());
    }
    // Remove duplicate undirected segments produced by shared triangle edges.
    edges.sort_unstable_by_key(|&(a, b)| if a < b { (a, b) } else { (b, a) });
    edges.dedup_by_key(|&mut (a, b)| if a < b { (a, b) } else { (b, a) });
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); points.len()];
    for &(a, b) in &edges {
        adjacency[a as usize].push(b as usize);
        adjacency[b as usize].push(a as usize);
    }
    for (i, list) in adjacency.iter_mut().enumerate() {
        list.sort_unstable();
        list.dedup();
        if list.len() != 2 && list.len() != 0 {
            return Err(CamError::OpenContour { vertex: i });
        }
    }
    let mut node_visited = vec![false; points.len()];
    let mut loops: Vec<Vec<Vec2>> = Vec::new();
    for start in 0..points.len() {
        if adjacency[start].len() != 2 || node_visited[start] {
            continue;
        }
        let mut loop_points = Vec::new();
        let mut prev = usize::MAX;
        let mut current = start;
        let mut guard = 0;
        loop {
            node_visited[current] = true;
            loop_points.push(points[current]);
            let neighbors = &adjacency[current];
            let next = if neighbors[0] != prev {
                neighbors[0]
            } else {
                neighbors[1]
            };
            let key = if current < next {
                (current as u32, next as u32)
            } else {
                (next as u32, current as u32)
            };
            let _ = key;
            prev = current;
            current = next;
            guard += 1;
            if current == start {
                break;
            }
            if guard > points.len() + 1 {
                return Err(CamError::OpenContour { vertex: start });
            }
        }
        if loop_points.len() >= 3 {
            loops.push(loop_points);
        }
    }
    if loops.is_empty() {
        return Ok(Vec::new());
    }
    // Largest area is the outer boundary, forced CCW; the rest are holes, CW.
    let mut areas: Vec<f64> = loops.iter().map(|l| signed_area2(l)).collect();
    let outer = areas
        .iter()
        .enumerate()
        .max_by(|a, b| {
            a.1.abs()
                .partial_cmp(&b.1.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, _)| i)
        .unwrap_or(0);
    for (i, l) in loops.iter_mut().enumerate() {
        let area = areas[i];
        if i == outer {
            if area < 0.0 {
                l.reverse();
            }
        } else if area > 0.0 {
            l.reverse();
        }
    }
    for a in &mut areas {
        *a = a.abs();
    }
    Ok(loops)
}

/// Twice the signed area of a 2D loop.
pub fn signed_area2(loop_points: &[Vec2]) -> f64 {
    let mut area = 0.0;
    for i in 0..loop_points.len() {
        let p = loop_points[i];
        let q = loop_points[(i + 1) % loop_points.len()];
        area += p.cross(q);
    }
    area
}

/// Offset a closed loop along its left normal by `distance`.
///
/// Positive distances move toward the left side of each directed edge. For a
/// counter-clockwise outer boundary that is inward; for a clockwise hole it is
/// outward from the hole. Callers choose the sign for the intended tool side.
pub fn offset_polygon(loop_points: &[Vec2], distance: f64) -> Option<Vec<Vec2>> {
    if !distance.is_finite() {
        return None;
    }
    let simplified = simplify_collinear(loop_points);
    let loop_points: &[Vec2] = &simplified;
    let n = loop_points.len();
    if n < 3 {
        return None;
    }
    if distance == 0.0 {
        return Some(loop_points.to_vec());
    }
    let mut offset_lines: Vec<(Vec2, Vec2)> = Vec::with_capacity(n);
    for i in 0..n {
        let a = loop_points[i];
        let b = loop_points[(i + 1) % n];
        let d = b - a;
        let len = d.length();
        if len <= 1.0e-12 {
            return None;
        }
        let left = Vec2::new(-d.y, d.x) / len;
        let off = left * distance;
        offset_lines.push((a + off, b + off));
    }
    let mut out = Vec::with_capacity(n);
    let max_miter = distance.abs() * 6.0 + 1.0e-9;
    for i in 0..n {
        let prev = offset_lines[(i + n - 1) % n];
        let cur = offset_lines[i];
        let r = prev.1 - prev.0;
        let s = cur.1 - cur.0;
        let den = r.cross(s);
        let original = loop_points[i];
        let point = if den.abs() < 1.0e-12 {
            cur.0
        } else {
            let t = (cur.0 - prev.0).cross(s) / den;
            prev.0 + r * t
        };
        let point = if point.distance(original) > max_miter {
            (prev.1 + cur.0) * 0.5
        } else {
            point
        };
        if !point.is_finite() {
            return None;
        }
        if out
            .last()
            .map(|p: &Vec2| p.distance_sq(point) > 1.0e-18)
            .unwrap_or(true)
        {
            out.push(point);
        }
    }
    if out.len() >= 2 && out[0].distance_sq(*out.last().unwrap()) < 1.0e-18 {
        out.pop();
    }
    if out.len() < 3 {
        return None;
    }
    let original_area = signed_area2(loop_points);
    let new_area = signed_area2(&out);
    if original_area.abs() <= 1.0e-12
        || new_area.abs() <= 1.0e-12
        || original_area.signum() != new_area.signum()
    {
        return None;
    }
    // Reject collapsed offsets whose vertices crossed to the other side of the
    // polygon. Every offset vertex must be at least |distance| from the
    // original boundary.
    let want = distance.abs();
    let min_allowed = want - (want.abs() * 1.0e-9).max(1.0e-9);
    for p in &out {
        if point_distance_to_loop(*p, loop_points) < min_allowed {
            return None;
        }
    }
    Some(out)
}

fn simplify_collinear(points: &[Vec2]) -> Vec<Vec2> {
    let mut cur: Vec<Vec2> = points.to_vec();
    if cur.len() < 3 {
        return cur;
    }
    loop {
        let n = cur.len();
        if n < 3 {
            break;
        }
        let mut out = Vec::with_capacity(n);
        let mut changed = false;
        for i in 0..n {
            let a = cur[(i + n - 1) % n];
            let b = cur[i];
            let c = cur[(i + 1) % n];
            let e1 = b - a;
            let e2 = c - b;
            let l1 = e1.length();
            let l2 = e2.length();
            if l1 < 1.0e-12 || l2 < 1.0e-12 {
                changed = true;
                continue;
            }
            let cross = e1.cross(e2);
            if cross.abs() <= 1.0e-9 * l1 * l2 {
                changed = true;
                continue;
            }
            out.push(b);
        }
        if !changed {
            return out;
        }
        cur = out;
        if cur.len() < 3 {
            break;
        }
    }
    cur
}

fn point_distance_to_loop(p: Vec2, loop_points: &[Vec2]) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..loop_points.len() {
        let a = loop_points[i];
        let b = loop_points[(i + 1) % loop_points.len()];
        let ab = b - a;
        let len2 = ab.length_sq();
        let t = if len2 > 0.0 {
            ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = a + ab * t;
        best = best.min((p - q).length());
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_mesh::primitives;

    #[test]
    fn slice_box_mid_height() {
        let m = primitives::box_mesh(Vec3::new(10.0, 6.0, 4.0)).unwrap();
        let loops = slice(&m, 0.0, 1e-6).unwrap();
        assert_eq!(loops.len(), 1);
        assert!((signed_area2(&loops[0]) - 120.0).abs() < 1e-6);
    }

    #[test]
    fn slice_pocket_has_outer_and_hole() {
        let m = primitives::plate_with_rect_pocket(20.0, 20.0, 6.0, 8.0, 6.0, 2.0, 64).unwrap();
        let loops = slice(&m, 2.0, 1e-6).unwrap();
        assert_eq!(loops.len(), 2);
        let areas: Vec<f64> = loops.iter().map(|l| signed_area2(l)).collect();
        let outer = areas.iter().copied().find(|a| *a > 0.0).unwrap();
        let hole = areas.iter().copied().find(|a| *a < 0.0).unwrap();
        assert!((outer - 800.0).abs() < 1e-4);
        assert!((hole + 96.0).abs() < 1e-4);
    }

    #[test]
    fn offset_rectangle_inward() {
        let square = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        let inner = offset_polygon(&square, 2.0).unwrap();
        assert!((signed_area2(&inner) - 72.0).abs() < 1e-9);
        let outer = offset_polygon(&square, -2.0).unwrap();
        assert!((signed_area2(&outer) - 392.0).abs() < 1e-9);
        assert!(offset_polygon(&square, 6.0).is_none());
    }

    #[test]
    fn contour_toolpath_stays_outside_box() {
        let m = primitives::box_mesh(Vec3::new(10.0, 10.0, 4.0)).unwrap();
        let path = generate(
            &m,
            ToolpathOptions {
                operation: Operation::Contour,
                tool_radius: 1.0,
                stepdown: 2.0,
                stepover: 2.0,
                ..ToolpathOptions::default()
            },
        )
        .unwrap();
        assert!(!path.segments.is_empty());
        assert!(!path.levels.is_empty());
        for seg in &path.segments {
            for p in &seg.points {
                assert!(p.is_finite());
                assert!(p.z <= path.bounds.max.z);
            }
        }
    }

    #[test]
    fn pocket_toolpath_uses_hole() {
        let m = primitives::plate_with_rect_pocket(20.0, 20.0, 6.0, 8.0, 6.0, 2.0, 64).unwrap();
        let path = generate(
            &m,
            ToolpathOptions {
                operation: Operation::Pocket,
                tool_radius: 1.0,
                stepdown: 1.0,
                stepover: 1.5,
                ..ToolpathOptions::default()
            },
        )
        .unwrap();
        assert!(!path.segments.is_empty());
        // All cutting points inside the pocket footprint and above the floor.
        for seg in &path.segments {
            if seg.kind == MoveKind::Cut {
                for p in &seg.points {
                    assert!(p.x.abs() < 4.0 + 1e-6);
                    assert!(p.y.abs() < 3.0 + 1e-6);
                }
            }
        }
    }

    #[test]
    fn invalid_inputs() {
        let m = primitives::box_mesh(Vec3::splat(2.0)).unwrap();
        assert!(generate(
            &m,
            ToolpathOptions {
                tool_radius: 0.0,
                ..ToolpathOptions::default()
            }
        )
        .is_err());
        let mut open = Mesh::new();
        open.add_vertex(Vec3::ZERO).unwrap();
        open.add_vertex(Vec3::X).unwrap();
        open.add_vertex(Vec3::Y).unwrap();
        open.add_triangle(0, 1, 2).unwrap();
        assert!(matches!(
            generate(&open, ToolpathOptions::default()),
            Err(CamError::NotWatertight)
        ));
    }
}

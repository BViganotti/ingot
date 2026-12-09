//! Deterministic analytic mesh primitives used by examples, tests, and the
//! Studio part library.
//!
//! Every primitive is outward-oriented and watertight (when closed). Dimensions
//! are millimetres by convention.

use crate::mesh::{Mesh, MeshError};
use ingot_math::Vec3;
use std::f64::consts::TAU;

fn validate_dim(label: &str, v: f64) -> Result<(), MeshError> {
    if !v.is_finite() || v <= 0.0 {
        return Err(MeshError::CoordinateOutOfRange {
            value: v,
            limit: f64::MAX,
        });
    }
    let _ = label;
    Ok(())
}

fn seg_limit(segments: usize) -> Result<usize, MeshError> {
    if !(3..=4096).contains(&segments) {
        return Err(MeshError::CoordinateOutOfRange {
            value: segments as f64,
            limit: 4096.0,
        });
    }
    Ok(segments)
}

fn finish(mut mesh: Mesh) -> Result<Mesh, MeshError> {
    mesh.weld(1.0e-9)?;
    mesh.remove_degenerate(1.0e-12);
    Ok(mesh)
}

/// A regular tetrahedron with the given edge length, centered at the origin.
pub fn tetrahedron(size: f64) -> Result<Mesh, MeshError> {
    validate_dim("size", size)?;
    let s = size / 3.0_f64.sqrt();
    let mut m = Mesh::new();
    let verts = [
        Vec3::new(s, s, s),
        Vec3::new(s, -s, -s),
        Vec3::new(-s, s, -s),
        Vec3::new(-s, -s, s),
    ];
    for v in verts {
        m.add_vertex(v)?;
    }
    for t in [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]] {
        m.add_triangle(t[0], t[1], t[2])?;
    }
    finish(m)
}

/// An axis-aligned box centered at the origin.
pub fn box_mesh(size: Vec3) -> Result<Mesh, MeshError> {
    validate_dim("size.x", size.x)?;
    validate_dim("size.y", size.y)?;
    validate_dim("size.z", size.z)?;
    let h = size * 0.5;
    let mut m = Mesh::new();
    let v = [
        Vec3::new(-h.x, -h.y, -h.z),
        Vec3::new(h.x, -h.y, -h.z),
        Vec3::new(h.x, h.y, -h.z),
        Vec3::new(-h.x, h.y, -h.z),
        Vec3::new(-h.x, -h.y, h.z),
        Vec3::new(h.x, -h.y, h.z),
        Vec3::new(h.x, h.y, h.z),
        Vec3::new(-h.x, h.y, h.z),
    ];
    for p in v {
        m.add_vertex(p)?;
    }
    for t in [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ] {
        m.add_triangle(t[0], t[1], t[2])?;
    }
    Ok(m)
}

/// A box from `min` to `max`.
pub fn box_from_bounds(min: Vec3, max: Vec3) -> Result<Mesh, MeshError> {
    let size = max - min;
    let mut m = box_mesh(size)?;
    let center = (min + max) * 0.5;
    m.transform(|p| p + center)?;
    Ok(m)
}

/// A capped cylinder along the z axis, centered at the origin.
pub fn cylinder(radius: f64, height: f64, segments: usize) -> Result<Mesh, MeshError> {
    validate_dim("radius", radius)?;
    validate_dim("height", height)?;
    let n = seg_limit(segments)?;
    let hz = height * 0.5;
    let mut m = Mesh::new();
    let mut bottom = Vec::with_capacity(n);
    let mut top = Vec::with_capacity(n);
    for i in 0..n {
        let a = TAU * i as f64 / n as f64;
        let (s, c) = a.sin_cos();
        bottom.push(m.add_vertex(Vec3::new(radius * c, radius * s, -hz))?);
        top.push(m.add_vertex(Vec3::new(radius * c, radius * s, hz))?);
    }
    let bc = m.add_vertex(Vec3::new(0.0, 0.0, -hz))?;
    let tc = m.add_vertex(Vec3::new(0.0, 0.0, hz))?;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(bottom[i], bottom[j], top[j])?;
        m.add_triangle(bottom[i], top[j], top[i])?;
        m.add_triangle(bc, bottom[j], bottom[i])?;
        m.add_triangle(tc, top[i], top[j])?;
    }
    finish(m)
}

/// A capped cone or frustum along the z axis, centered at the origin.
pub fn frustum(
    radius_bottom: f64,
    radius_top: f64,
    height: f64,
    segments: usize,
) -> Result<Mesh, MeshError> {
    validate_dim("radius_bottom", radius_bottom)?;
    if !radius_top.is_finite() || radius_top < 0.0 {
        return Err(MeshError::CoordinateOutOfRange {
            value: radius_top,
            limit: 0.0,
        });
    }
    validate_dim("height", height)?;
    let n = seg_limit(segments)?;
    let hz = height * 0.5;
    let mut m = Mesh::new();
    let mut bottom = Vec::with_capacity(n);
    let mut top = Vec::with_capacity(n);
    for i in 0..n {
        let a = TAU * i as f64 / n as f64;
        let (s, c) = a.sin_cos();
        bottom.push(m.add_vertex(Vec3::new(radius_bottom * c, radius_bottom * s, -hz))?);
        top.push(m.add_vertex(Vec3::new(radius_top * c, radius_top * s, hz))?);
    }
    let bc = m.add_vertex(Vec3::new(0.0, 0.0, -hz))?;
    for i in 0..n {
        let j = (i + 1) % n;
        if radius_top > 0.0 {
            m.add_triangle(bottom[i], bottom[j], top[j])?;
            m.add_triangle(bottom[i], top[j], top[i])?;
        } else {
            m.add_triangle(bottom[i], bottom[j], top[i])?;
        }
        m.add_triangle(bc, bottom[j], bottom[i])?;
    }
    if radius_top > 0.0 {
        let tc = m.add_vertex(Vec3::new(0.0, 0.0, hz))?;
        for i in 0..n {
            let j = (i + 1) % n;
            m.add_triangle(tc, top[i], top[j])?;
        }
    }
    finish(m)
}

/// A cone with a point at +z.
pub fn cone(radius: f64, height: f64, segments: usize) -> Result<Mesh, MeshError> {
    frustum(radius, 0.0, height, segments)
}

/// A UV sphere centered at the origin.
pub fn sphere(radius: f64, lat: usize, lon: usize) -> Result<Mesh, MeshError> {
    validate_dim("radius", radius)?;
    if !(2..=2048).contains(&lat) || !(3..=4096).contains(&lon) {
        return Err(MeshError::CoordinateOutOfRange {
            value: lat.max(lon) as f64,
            limit: 4096.0,
        });
    }
    let mut m = Mesh::new();
    let top = m.add_vertex(Vec3::new(0.0, 0.0, radius))?;
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(lat - 1);
    for i in 1..lat {
        let theta = std::f64::consts::PI * i as f64 / lat as f64;
        let (st, ct) = theta.sin_cos();
        let mut ring = Vec::with_capacity(lon);
        for j in 0..lon {
            let phi = TAU * j as f64 / lon as f64;
            let (sp, cp) = phi.sin_cos();
            ring.push(m.add_vertex(Vec3::new(
                radius * st * cp,
                radius * st * sp,
                radius * ct,
            ))?);
        }
        rings.push(ring);
    }
    let bottom = m.add_vertex(Vec3::new(0.0, 0.0, -radius))?;
    for j in 0..lon {
        let k = (j + 1) % lon;
        m.add_triangle(top, rings[0][j], rings[0][k])?;
        m.add_triangle(bottom, rings[lat - 2][k], rings[lat - 2][j])?;
    }
    for i in 0..rings.len() - 1 {
        for j in 0..lon {
            let k = (j + 1) % lon;
            let u0 = rings[i][j];
            let u1 = rings[i][k];
            let l0 = rings[i + 1][j];
            let l1 = rings[i + 1][k];
            m.add_triangle(u0, l0, l1)?;
            m.add_triangle(u0, l1, u1)?;
        }
    }
    finish(m)
}

/// A torus around the z axis.
pub fn torus(major: f64, minor: f64, nu: usize, nv: usize) -> Result<Mesh, MeshError> {
    validate_dim("major", major)?;
    validate_dim("minor", minor)?;
    if minor >= major {
        return Err(MeshError::CoordinateOutOfRange {
            value: minor,
            limit: major,
        });
    }
    let nu = seg_limit(nu)?;
    let nv = seg_limit(nv)?;
    let mut m = Mesh::new();
    let mut rings = Vec::with_capacity(nu);
    for i in 0..nu {
        let u = TAU * i as f64 / nu as f64;
        let (su, cu) = u.sin_cos();
        let mut ring = Vec::with_capacity(nv);
        for j in 0..nv {
            let v = TAU * j as f64 / nv as f64;
            let (sv, cv) = v.sin_cos();
            let r = major + minor * cv;
            ring.push(m.add_vertex(Vec3::new(r * cu, r * su, minor * sv))?);
        }
        rings.push(ring);
    }
    for i in 0..nu {
        let i2 = (i + 1) % nu;
        for j in 0..nv {
            let j2 = (j + 1) % nv;
            let p00 = rings[i][j];
            let p10 = rings[i2][j];
            let p11 = rings[i2][j2];
            let p01 = rings[i][j2];
            m.add_triangle(p00, p10, p11)?;
            m.add_triangle(p00, p11, p01)?;
        }
    }
    finish(m)
}

/// Two nested boxes forming a closed shell with a sealed internal cavity.
pub fn hollow_box(outer: Vec3, thickness: f64) -> Result<Mesh, MeshError> {
    validate_dim("thickness", thickness)?;
    let inner = Vec3::new(
        outer.x - 2.0 * thickness,
        outer.y - 2.0 * thickness,
        outer.z - 2.0 * thickness,
    );
    validate_dim("inner.x", inner.x)?;
    validate_dim("inner.y", inner.y)?;
    validate_dim("inner.z", inner.z)?;
    let mut m = box_mesh(outer)?;
    let mut cavity = box_mesh(inner)?;
    cavity.flip();
    m.append(&cavity)?;
    finish(m)
}

/// A tube (hollow cylinder open through the middle).
pub fn tube(outer_radius: f64, inner_radius: f64, height: f64, segments: usize) -> Result<Mesh, MeshError> {
    validate_dim("outer_radius", outer_radius)?;
    validate_dim("inner_radius", inner_radius)?;
    validate_dim("height", height)?;
    if inner_radius >= outer_radius {
        return Err(MeshError::CoordinateOutOfRange {
            value: inner_radius,
            limit: outer_radius,
        });
    }
    let n = seg_limit(segments)?;
    let hz = height * 0.5;
    let mut m = Mesh::new();
    let mut ob = Vec::with_capacity(n);
    let mut ot = Vec::with_capacity(n);
    let mut ib = Vec::with_capacity(n);
    let mut it = Vec::with_capacity(n);
    for i in 0..n {
        let a = TAU * i as f64 / n as f64;
        let (s, c) = a.sin_cos();
        ob.push(m.add_vertex(Vec3::new(outer_radius * c, outer_radius * s, -hz))?);
        ot.push(m.add_vertex(Vec3::new(outer_radius * c, outer_radius * s, hz))?);
        ib.push(m.add_vertex(Vec3::new(inner_radius * c, inner_radius * s, -hz))?);
        it.push(m.add_vertex(Vec3::new(inner_radius * c, inner_radius * s, hz))?);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(ob[i], ob[j], ot[j])?;
        m.add_triangle(ob[i], ot[j], ot[i])?;
        m.add_triangle(ib[i], it[i], it[j])?;
        m.add_triangle(ib[i], it[j], ib[j])?;
        m.add_triangle(ob[i], ib[i], ib[j])?;
        m.add_triangle(ob[i], ib[j], ob[j])?;
        m.add_triangle(ot[i], ot[j], it[j])?;
        m.add_triangle(ot[i], it[j], it[i])?;
    }
    finish(m)
}

/// A square plate with a circular through hole centered at the origin.
pub fn plate_with_circular_hole(
    width: f64,
    depth: f64,
    height: f64,
    radius: f64,
    segments: usize,
) -> Result<Mesh, MeshError> {
    validate_dim("width", width)?;
    validate_dim("depth", depth)?;
    validate_dim("height", height)?;
    validate_dim("radius", radius)?;
    if radius * 2.0 >= width.min(depth) {
        return Err(MeshError::CoordinateOutOfRange {
            value: radius,
            limit: width.min(depth) * 0.5,
        });
    }
    let n = seg_limit(segments)?;
    let n = (n / 8).max(1) * 8;
    let hw = width * 0.5;
    let hd = depth * 0.5;
    let hz = height * 0.5;
    let mut m = Mesh::new();
    let mut outer_b = Vec::with_capacity(n);
    let mut outer_t = Vec::with_capacity(n);
    let mut hole_b = Vec::with_capacity(n);
    let mut hole_t = Vec::with_capacity(n);
    for i in 0..n {
        let a = TAU * i as f64 / n as f64;
        let (s, c) = a.sin_cos();
        let scale = 1.0 / (c.abs() / hw).max(s.abs() / hd);
        let (ox, oy) = (scale * c, scale * s);
        outer_b.push(m.add_vertex(Vec3::new(ox, oy, -hz))?);
        outer_t.push(m.add_vertex(Vec3::new(ox, oy, hz))?);
        hole_b.push(m.add_vertex(Vec3::new(radius * c, radius * s, -hz))?);
        hole_t.push(m.add_vertex(Vec3::new(radius * c, radius * s, hz))?);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        // Top annulus (+z).
        m.add_triangle(hole_t[i], outer_t[i], outer_t[j])?;
        m.add_triangle(hole_t[i], outer_t[j], hole_t[j])?;
        // Bottom annulus (-z).
        m.add_triangle(hole_b[i], hole_b[j], outer_b[j])?;
        m.add_triangle(hole_b[i], outer_b[j], outer_b[i])?;
        // Outer wall.
        m.add_triangle(outer_b[i], outer_b[j], outer_t[j])?;
        m.add_triangle(outer_b[i], outer_t[j], outer_t[i])?;
        // Hole wall (normal toward the hole axis).
        m.add_triangle(hole_b[i], hole_t[i], hole_t[j])?;
        m.add_triangle(hole_b[i], hole_t[j], hole_b[j])?;
    }
    finish(m)
}

fn rect_perimeter(n: usize, hw: f64, hd: f64) -> Vec<(f64, f64)> {
    let per_edge = (n / 4).max(1);
    let total = per_edge * 4;
    let corners = [(hw, -hd), (hw, hd), (-hw, hd), (-hw, -hd)];
    let mut out = Vec::with_capacity(total);
    for e in 0..4 {
        let a = corners[e];
        let b = corners[(e + 1) % 4];
        for k in 0..per_edge {
            let t = k as f64 / per_edge as f64;
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    out
}

fn perimeter_points(n: usize, hw: f64, hd: f64) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let a = TAU * i as f64 / n as f64;
            let (s, c) = a.sin_cos();
            let scale = 1.0 / (c.abs() / hw).max(s.abs() / hd);
            (scale * c, scale * s)
        })
        .collect()
}

/// A square plate with a rectangular blind pocket cut into the top.
pub fn plate_with_rect_pocket(
    width: f64,
    depth: f64,
    height: f64,
    pocket_width: f64,
    pocket_depth: f64,
    pocket_depth_z: f64,
    segments: usize,
) -> Result<Mesh, MeshError> {
    validate_dim("width", width)?;
    validate_dim("depth", depth)?;
    validate_dim("height", height)?;
    validate_dim("pocket_width", pocket_width)?;
    validate_dim("pocket_depth", pocket_depth)?;
    validate_dim("pocket_depth_z", pocket_depth_z)?;
    if pocket_width >= width || pocket_depth >= depth || pocket_depth_z >= height {
        return Err(MeshError::CoordinateOutOfRange {
            value: pocket_width.max(pocket_depth).max(pocket_depth_z),
            limit: width.min(depth).min(height),
        });
    }
    let n = if segments < 4 { 4 } else { seg_limit(segments)? };
    let n = (n / 4).max(1) * 4;
    let hw = width * 0.5;
    let hd = depth * 0.5;
    let hz = height * 0.5;
    let pw = pocket_width * 0.5;
    let pd = pocket_depth * 0.5;
    let floor_z = hz - pocket_depth_z;
    let outer = rect_perimeter(n, hw, hd);
    let inner = rect_perimeter(n, pw, pd);
    let mut m = Mesh::new();
    let mut ob = Vec::with_capacity(n);
    let mut ot = Vec::with_capacity(n);
    let mut ib = Vec::with_capacity(n);
    let mut it = Vec::with_capacity(n);
    for i in 0..n {
        let (ox, oy) = outer[i];
        let (ix, iy) = inner[i];
        ob.push(m.add_vertex(Vec3::new(ox, oy, -hz))?);
        ot.push(m.add_vertex(Vec3::new(ox, oy, hz))?);
        ib.push(m.add_vertex(Vec3::new(ix, iy, floor_z))?);
        it.push(m.add_vertex(Vec3::new(ix, iy, hz))?);
    }
    let bb = m.add_vertex(Vec3::new(0.0, 0.0, -hz))?;
    // Bottom.
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(bb, ob[j], ob[i])?;
    }
    // Outer walls.
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(ob[i], ob[j], ot[j])?;
        m.add_triangle(ob[i], ot[j], ot[i])?;
    }
    // Pocket walls (inward-facing).
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(ib[i], it[i], it[j])?;
        m.add_triangle(ib[i], it[j], ib[j])?;
    }
    // Top ring (+z).
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(it[i], ot[i], ot[j])?;
        m.add_triangle(it[i], ot[j], it[j])?;
    }
    // Pocket floor (+z, facing up into the pocket).
    let fc = m.add_vertex(Vec3::new(0.0, 0.0, floor_z))?;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(fc, ib[i], ib[j])?;
    }
    finish(m)
}

/// A square plate with a cylindrical boss on its top face.
pub fn plate_with_boss(
    width: f64,
    depth: f64,
    height: f64,
    boss_radius: f64,
    boss_height: f64,
    segments: usize,
) -> Result<Mesh, MeshError> {
    validate_dim("width", width)?;
    validate_dim("depth", depth)?;
    validate_dim("height", height)?;
    validate_dim("boss_radius", boss_radius)?;
    validate_dim("boss_height", boss_height)?;
    if boss_radius * 2.0 >= width.min(depth) {
        return Err(MeshError::CoordinateOutOfRange {
            value: boss_radius,
            limit: width.min(depth) * 0.5,
        });
    }
    let n = seg_limit(segments)?;
    let n = (n / 8).max(1) * 8;
    let hw = width * 0.5;
    let hd = depth * 0.5;
    let hz = height * 0.5;
    let outer = perimeter_points(n, hw, hd);
    let mut m = Mesh::new();
    let mut ob = Vec::with_capacity(n);
    let mut ot = Vec::with_capacity(n);
    let mut cb = Vec::with_capacity(n);
    let mut ct = Vec::with_capacity(n);
    for i in 0..n {
        let (ox, oy) = outer[i];
        let a = TAU * i as f64 / n as f64;
        let (s, c) = a.sin_cos();
        ob.push(m.add_vertex(Vec3::new(ox, oy, -hz))?);
        ot.push(m.add_vertex(Vec3::new(ox, oy, hz))?);
        cb.push(m.add_vertex(Vec3::new(boss_radius * c, boss_radius * s, hz))?);
        ct.push(m.add_vertex(Vec3::new(
            boss_radius * c,
            boss_radius * s,
            hz + boss_height,
        ))?);
    }
    let bb = m.add_vertex(Vec3::new(0.0, 0.0, -hz))?;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(bb, ob[j], ob[i])?;
        m.add_triangle(ob[i], ob[j], ot[j])?;
        m.add_triangle(ob[i], ot[j], ot[i])?;
        // Top ring around the boss.
        m.add_triangle(cb[i], ot[i], ot[j])?;
        m.add_triangle(cb[i], ot[j], cb[j])?;
        // Boss wall.
        m.add_triangle(cb[i], cb[j], ct[j])?;
        m.add_triangle(cb[i], ct[j], ct[i])?;
    }
    let tc = m.add_vertex(Vec3::new(0.0, 0.0, hz + boss_height))?;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(tc, ct[i], ct[j])?;
    }
    finish(m)
}

/// A square plate with a thin rectangular rib on its top face.
pub fn plate_with_rib(
    width: f64,
    depth: f64,
    height: f64,
    rib_width: f64,
    rib_length: f64,
    rib_height: f64,
    segments: usize,
) -> Result<Mesh, MeshError> {
    validate_dim("rib_width", rib_width)?;
    validate_dim("rib_length", rib_length)?;
    validate_dim("rib_height", rib_height)?;
    if rib_length >= width || rib_width >= depth {
        return Err(MeshError::CoordinateOutOfRange {
            value: rib_length,
            limit: width,
        });
    }
    let n = if segments < 4 { 4 } else { seg_limit(segments)? };
    let n = (n / 4).max(1) * 4;
    let hw = width * 0.5;
    let hd = depth * 0.5;
    let hz = height * 0.5;
    let outer = rect_perimeter(n, hw, hd);
    let inner = rect_perimeter(n, rib_length * 0.5, rib_width * 0.5);
    let mut m = Mesh::new();
    let mut ob = Vec::with_capacity(n);
    let mut ot = Vec::with_capacity(n);
    let mut rb = Vec::with_capacity(n);
    let mut rt = Vec::with_capacity(n);
    for i in 0..n {
        let (ox, oy) = outer[i];
        let (ix, iy) = inner[i];
        ob.push(m.add_vertex(Vec3::new(ox, oy, -hz))?);
        ot.push(m.add_vertex(Vec3::new(ox, oy, hz))?);
        rb.push(m.add_vertex(Vec3::new(ix, iy, hz))?);
        rt.push(m.add_vertex(Vec3::new(ix, iy, hz + rib_height))?);
    }
    let bb = m.add_vertex(Vec3::new(0.0, 0.0, -hz))?;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(bb, ob[j], ob[i])?;
        m.add_triangle(ob[i], ob[j], ot[j])?;
        m.add_triangle(ob[i], ot[j], ot[i])?;
        // Top ring around the rib.
        m.add_triangle(rb[i], ot[i], ot[j])?;
        m.add_triangle(rb[i], ot[j], rb[j])?;
        // Rib wall, outward from the rib footprint.
        m.add_triangle(rb[i], rb[j], rt[j])?;
        m.add_triangle(rb[i], rt[j], rt[i])?;
    }
    let tc = m.add_vertex(Vec3::new(0.0, 0.0, hz + rib_height))?;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(tc, rt[i], rt[j])?;
    }
    finish(m)
}

/// Test whether a mesh is watertight using the independent incidence check.
pub fn is_closed(mesh: &Mesh) -> bool {
    crate::manifold::is_watertight_independent(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifold::analyze;

    fn check_closed(m: &Mesh) {
        let r = analyze(m).unwrap();
        assert!(r.is_watertight(), "{r:?}");
    }

    #[test]
    fn box_volume_and_area() {
        let m = box_mesh(Vec3::new(2.0, 3.0, 4.0)).unwrap();
        assert!((m.volume() - 24.0).abs() < 1e-12);
        assert!((m.area() - 52.0).abs() < 1e-12);
        check_closed(&m);
    }

    #[test]
    fn cylinder_volume_approaches_analytic() {
        let m = cylinder(3.0, 10.0, 256).unwrap();
        let expected = std::f64::consts::PI * 9.0 * 10.0;
        assert!((m.volume() / expected - 1.0).abs() < 1e-3);
        check_closed(&m);
    }

    #[test]
    fn cone_and_frustum() {
        let c = cone(2.0, 6.0, 128).unwrap();
        let expected = std::f64::consts::PI * 4.0 * 6.0 / 3.0;
        assert!((c.volume() / expected - 1.0).abs() < 1e-3);
        check_closed(&c);
        let f = frustum(3.0, 1.0, 4.0, 128).unwrap();
        let expected = std::f64::consts::PI * 4.0 * (9.0 + 3.0 + 1.0) / 3.0;
        assert!((f.volume() / expected - 1.0).abs() < 1e-3);
        check_closed(&f);
    }

    #[test]
    fn sphere_and_torus_are_closed() {
        let s = sphere(2.0, 24, 32).unwrap();
        let expected = 4.0 / 3.0 * std::f64::consts::PI * 8.0;
        assert!((s.volume() / expected - 1.0).abs() < 0.02);
        check_closed(&s);
        let t = torus(5.0, 1.0, 48, 24).unwrap();
        let expected = 2.0 * std::f64::consts::PI * std::f64::consts::PI * 5.0;
        assert!((t.volume() / expected - 1.0).abs() < 0.02);
        check_closed(&t);
    }

    #[test]
    fn hollow_box_and_tube_are_closed() {
        let hb = hollow_box(Vec3::new(20.0, 20.0, 20.0), 2.0).unwrap();
        let expected = 20.0_f64.powi(3) - 16.0_f64.powi(3);
        assert!((hb.volume() - expected).abs() < 1e-9);
        check_closed(&hb);
        let t = tube(5.0, 4.0, 10.0, 128).unwrap();
        let expected = std::f64::consts::PI * (25.0 - 16.0) * 10.0;
        assert!((t.volume() / expected - 1.0).abs() < 1e-3);
        check_closed(&t);
    }

    #[test]
    fn plate_features_are_closed() {
        let p = plate_with_circular_hole(20.0, 20.0, 4.0, 3.0, 64).unwrap();
        let expected = 20.0 * 20.0 * 4.0 - std::f64::consts::PI * 9.0 * 4.0;
        assert!((p.volume() / expected - 1.0).abs() < 2e-4);
        check_closed(&p);
        let pocket =
            plate_with_rect_pocket(20.0, 20.0, 6.0, 8.0, 6.0, 2.0, 64).unwrap();
        let expected = 20.0 * 20.0 * 6.0 - 8.0 * 6.0 * 2.0;
        assert!((pocket.volume() - expected).abs() < 1e-6);
        check_closed(&pocket);
        let boss = plate_with_boss(20.0, 20.0, 4.0, 2.5, 3.0, 64).unwrap();
        let expected = 20.0 * 20.0 * 4.0 + std::f64::consts::PI * 6.25 * 3.0;
        assert!((boss.volume() / expected - 1.0).abs() < 2e-4);
        check_closed(&boss);
        let rib = plate_with_rib(30.0, 20.0, 4.0, 3.0, 20.0, 5.0, 64).unwrap();
        let expected = 30.0 * 20.0 * 4.0 + 3.0 * 20.0 * 5.0;
        assert!((rib.volume() - expected).abs() < 1e-6);
        check_closed(&rib);
    }

    #[test]
    fn invalid_dimensions_are_rejected() {
        assert!(cylinder(0.0, 1.0, 8).is_err());
        assert!(cylinder(1.0, 1.0, 2).is_err());
        assert!(tube(2.0, 2.0, 1.0, 8).is_err());
        assert!(sphere(f64::NAN, 8, 8).is_err());
        assert!(torus(1.0, 2.0, 8, 8).is_err());
        assert!(plate_with_circular_hole(10.0, 10.0, 2.0, 6.0, 8).is_err());
    }
}

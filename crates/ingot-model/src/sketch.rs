//! Two-dimensional sketches with a small deterministic constraint solver.
//!
//! The solver is projection based. It is not a full variational solver, but it
//! handles dimensions, horizontal/vertical, coincident, equal-length, radius,
//! and fixed-point constraints with an explicit residual and iteration limit.

use ingot_math::{Frame, Vec2};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub a: usize,
    pub b: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub center: usize,
    pub radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Constraint {
    Distance { a: usize, b: usize, value: f64 },
    Horizontal { a: usize, b: usize },
    Vertical { a: usize, b: usize },
    Coincident { a: usize, b: usize },
    EqualLength { a: usize, b: usize, c: usize, d: usize },
    Radius { circle: usize, value: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum SketchError {
    IndexOutOfBounds { index: usize, len: usize },
    NonFinite,
    NegativeRadius,
    OpenLoop,
    BranchingVertex { point: usize, degree: usize },
    NoProfile,
    TooManyPoints { limit: usize },
    Unsolved { residual: f64 },
    DegenerateProfile,
}

impl std::fmt::Display for SketchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SketchError::IndexOutOfBounds { index, len } => {
                write!(f, "sketch index {index} out of bounds for {len}")
            }
            SketchError::NonFinite => write!(f, "sketch contains a non-finite value"),
            SketchError::NegativeRadius => write!(f, "circle radius must be positive"),
            SketchError::OpenLoop => write!(f, "sketch profile is not closed"),
            SketchError::BranchingVertex { point, degree } => {
                write!(f, "sketch point {point} has degree {degree}, expected 2")
            }
            SketchError::NoProfile => write!(f, "sketch has no closed profile"),
            SketchError::TooManyPoints { limit } => {
                write!(f, "sketch exceeds the point limit {limit}")
            }
            SketchError::Unsolved { residual } => {
                write!(f, "constraint solver did not converge, residual {residual}")
            }
            SketchError::DegenerateProfile => write!(f, "sketch profile has zero area"),
        }
    }
}

impl std::error::Error for SketchError {}

/// A sketch on a local 2D frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Sketch {
    pub frame: Frame,
    pub points: Vec<Vec2>,
    pub lines: Vec<Line>,
    pub circles: Vec<Circle>,
    pub constraints: Vec<Constraint>,
    pub fixed: Vec<bool>,
}

impl Default for Sketch {
    fn default() -> Self {
        Self::new(Frame::WORLD_XY)
    }
}

impl Sketch {
    pub const MAX_POINTS: usize = 100_000;

    pub fn new(frame: Frame) -> Self {
        Self {
            frame,
            points: Vec::new(),
            lines: Vec::new(),
            circles: Vec::new(),
            constraints: Vec::new(),
            fixed: Vec::new(),
        }
    }

    pub fn add_point(&mut self, p: Vec2, fixed: bool) -> Result<usize, SketchError> {
        if !p.is_finite() {
            return Err(SketchError::NonFinite);
        }
        if self.points.len() >= Self::MAX_POINTS {
            return Err(SketchError::TooManyPoints {
                limit: Self::MAX_POINTS,
            });
        }
        self.points.push(p);
        self.fixed.push(fixed);
        Ok(self.points.len() - 1)
    }

    pub fn add_line(&mut self, a: usize, b: usize) -> Result<(), SketchError> {
        self.check_point(a)?;
        self.check_point(b)?;
        if a == b {
            return Err(SketchError::DegenerateProfile);
        }
        self.lines.push(Line { a, b });
        Ok(())
    }

    pub fn add_circle(&mut self, center: usize, radius: f64) -> Result<usize, SketchError> {
        self.check_point(center)?;
        if !radius.is_finite() || radius <= 0.0 {
            return Err(SketchError::NegativeRadius);
        }
        self.circles.push(Circle { center, radius });
        Ok(self.circles.len() - 1)
    }

    fn check_point(&self, i: usize) -> Result<(), SketchError> {
        if i >= self.points.len() {
            return Err(SketchError::IndexOutOfBounds {
                index: i,
                len: self.points.len(),
            });
        }
        Ok(())
    }

    /// An axis-aligned rectangle with dimensions expressed as constraints.
    pub fn rectangle(frame: Frame, center: Vec2, width: f64, height: f64) -> Result<Self, SketchError> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err(SketchError::NonFinite);
        }
        let mut s = Self::new(frame);
        let hw = width * 0.5;
        let hh = height * 0.5;
        s.add_point(Vec2::new(center.x - hw, center.y - hh), false)?;
        s.add_point(Vec2::new(center.x + hw, center.y - hh), false)?;
        s.add_point(Vec2::new(center.x + hw, center.y + hh), false)?;
        s.add_point(Vec2::new(center.x - hw, center.y + hh), false)?;
        for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
            s.add_line(a, b)?;
        }
        s.constraints.push(Constraint::Horizontal { a: 0, b: 1 });
        s.constraints.push(Constraint::Vertical { a: 1, b: 2 });
        s.constraints.push(Constraint::Horizontal { a: 2, b: 3 });
        s.constraints.push(Constraint::Vertical { a: 3, b: 0 });
        s.constraints.push(Constraint::Distance {
            a: 0,
            b: 1,
            value: width,
        });
        s.constraints.push(Constraint::Distance {
            a: 1,
            b: 2,
            value: height,
        });
        Ok(s)
    }

    pub fn circle(frame: Frame, center: Vec2, radius: f64) -> Result<Self, SketchError> {
        if !center.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Err(SketchError::NegativeRadius);
        }
        let mut s = Self::new(frame);
        let c = s.add_point(center, true)?;
        s.add_circle(c, radius)?;
        Ok(s)
    }

    pub fn polygon(
        frame: Frame,
        center: Vec2,
        radius: f64,
        sides: usize,
    ) -> Result<Self, SketchError> {
        if sides < 3 || sides > 1024 {
            return Err(SketchError::DegenerateProfile);
        }
        if !center.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Err(SketchError::NegativeRadius);
        }
        let mut s = Self::new(frame);
        for k in 0..sides {
            let a = std::f64::consts::TAU * k as f64 / sides as f64;
            s.add_point(Vec2::new(center.x + radius * a.cos(), center.y + radius * a.sin()), false)?;
        }
        for k in 0..sides {
            s.add_line(k, (k + 1) % sides)?;
        }
        Ok(s)
    }

    /// Solve all constraints iteratively.
    pub fn solve(&mut self) -> Result<f64, SketchError> {
        let scale = self
            .points
            .iter()
            .fold(0.0f64, |m, p| m.max(p.x.abs()).max(p.y.abs()))
            .max(1.0);
        let mut residual = f64::INFINITY;
        for _ in 0..200 {
            residual = 0.0;
            for i in 0..self.constraints.len() {
                let constraint = self.constraints[i];
                residual = residual.max(self.apply_constraint(constraint)?);
            }
            if residual < scale * 1.0e-10 {
                break;
            }
        }
        if !residual.is_finite() || residual > scale * 1.0e-7 {
            return Err(SketchError::Unsolved { residual });
        }
        Ok(residual)
    }

    fn apply_constraint(&mut self, c: Constraint) -> Result<f64, SketchError> {
        match c {
            Constraint::Distance { a, b, value } => {
                self.check_point(a)?;
                self.check_point(b)?;
                if !value.is_finite() || value < 0.0 {
                    return Err(SketchError::NonFinite);
                }
                let pa = self.points[a];
                let pb = self.points[b];
                let delta = pb - pa;
                let dist = delta.length();
                if dist < 1.0e-15 {
                    return Ok((value).abs());
                }
                let unit = delta / dist;
                let err = dist - value;
                let (fa, fb) = (self.fixed[a], self.fixed[b]);
                if fa && fb {
                    return Ok(err.abs());
                } else if fa {
                    self.points[b] = pb - unit * err;
                } else if fb {
                    self.points[a] = pa + unit * err;
                } else {
                    self.points[a] = pa + unit * (err * 0.5);
                    self.points[b] = pb - unit * (err * 0.5);
                }
                Ok(err.abs())
            }
            Constraint::Horizontal { a, b } => {
                self.check_point(a)?;
                self.check_point(b)?;
                let (ya, yb) = (self.points[a].y, self.points[b].y);
                let mid = (ya + yb) * 0.5;
                let err = (ya - yb).abs();
                match (self.fixed[a], self.fixed[b]) {
                    (true, true) => {}
                    (true, false) => self.points[b].y = ya,
                    (false, true) => self.points[a].y = yb,
                    (false, false) => {
                        self.points[a].y = mid;
                        self.points[b].y = mid;
                    }
                }
                Ok(err)
            }
            Constraint::Vertical { a, b } => {
                self.check_point(a)?;
                self.check_point(b)?;
                let (xa, xb) = (self.points[a].x, self.points[b].x);
                let mid = (xa + xb) * 0.5;
                let err = (xa - xb).abs();
                match (self.fixed[a], self.fixed[b]) {
                    (true, true) => {}
                    (true, false) => self.points[b].x = xa,
                    (false, true) => self.points[a].x = xb,
                    (false, false) => {
                        self.points[a].x = mid;
                        self.points[b].x = mid;
                    }
                }
                Ok(err)
            }
            Constraint::Coincident { a, b } => {
                self.check_point(a)?;
                self.check_point(b)?;
                let pa = self.points[a];
                let pb = self.points[b];
                let err = pa.distance(pb);
                let mid = (pa + pb) * 0.5;
                if !self.fixed[a] {
                    self.points[a] = mid;
                }
                if !self.fixed[b] {
                    self.points[b] = mid;
                }
                Ok(err)
            }
            Constraint::EqualLength { a, b, c, d } => {
                for i in [a, b, c, d] {
                    self.check_point(i)?;
                }
                let l0 = self.points[a].distance(self.points[b]);
                let l1 = self.points[c].distance(self.points[d]);
                let target = (l0 + l1) * 0.5;
                self.enforce_length(a, b, target)?;
                self.enforce_length(c, d, target)?;
                Ok((l0 - l1).abs() * 0.5)
            }
            Constraint::Radius { circle, value } => {
                if circle >= self.circles.len() {
                    return Err(SketchError::IndexOutOfBounds {
                        index: circle,
                        len: self.circles.len(),
                    });
                }
                if !value.is_finite() || value <= 0.0 {
                    return Err(SketchError::NegativeRadius);
                }
                let err = (self.circles[circle].radius - value).abs();
                self.circles[circle].radius = value;
                Ok(err)
            }
        }
    }

    fn enforce_length(&mut self, a: usize, b: usize, target: f64) -> Result<(), SketchError> {
        let pa = self.points[a];
        let pb = self.points[b];
        let delta = pb - pa;
        let dist = delta.length();
        if dist < 1.0e-15 {
            return Ok(());
        }
        let unit = delta / dist;
        let err = dist - target;
        match (self.fixed[a], self.fixed[b]) {
            (true, true) => {}
            (true, false) => self.points[b] = pb - unit * err,
            (false, true) => self.points[a] = pa + unit * err,
            (false, false) => {
                self.points[a] = pa + unit * (err * 0.5);
                self.points[b] = pb - unit * (err * 0.5);
            }
        }
        Ok(())
    }

    /// Resolve closed loops in local sketch coordinates. Circles are replaced
    /// with polygonal approximations using `circle_segments`.
    pub fn loops(&self, circle_segments: usize) -> Result<Vec<Vec<Vec2>>, SketchError> {
        let mut loops = Vec::new();
        if !self.lines.is_empty() {
            let mut adjacency: HashMap<usize, Vec<usize>> = HashMap::new();
            for line in &self.lines {
                self.check_point(line.a)?;
                self.check_point(line.b)?;
                adjacency.entry(line.a).or_default().push(line.b);
                adjacency.entry(line.b).or_default().push(line.a);
            }
            let mut visited_edges: HashMap<(usize, usize), bool> = HashMap::new();
            let mut order: Vec<usize> = adjacency.keys().copied().collect();
            order.sort_unstable();
            for &start in &order {
                if let Some(neighbors) = adjacency.get(&start) {
                    if neighbors.len() != 2 {
                        return Err(SketchError::BranchingVertex {
                            point: start,
                            degree: neighbors.len(),
                        });
                    }
                }
            }
            for &start in &order {
                for &next in &adjacency[&start] {
                    let key = if start < next {
                        (start, next)
                    } else {
                        (next, start)
                    };
                    if visited_edges.get(&key).copied().unwrap_or(false) {
                        continue;
                    }
                    let mut loop_points = Vec::new();
                    let mut prev = start;
                    let mut current = next;
                    visited_edges.insert(key, true);
                    loop_points.push(self.points[start]);
                    let mut guard = 0;
                    while current != start {
                        loop_points.push(self.points[current]);
                        let neighbors = &adjacency[&current];
                        if neighbors.len() != 2 {
                            return Err(SketchError::BranchingVertex {
                                point: current,
                                degree: neighbors.len(),
                            });
                        }
                        let following = if neighbors[0] != prev {
                            neighbors[0]
                        } else {
                            neighbors[1]
                        };
                        let key = if current < following {
                            (current, following)
                        } else {
                            (following, current)
                        };
                        if visited_edges.get(&key).copied().unwrap_or(false) {
                            return Err(SketchError::OpenLoop);
                        }
                        visited_edges.insert(key, true);
                        prev = current;
                        current = following;
                        guard += 1;
                        if guard > self.points.len() + 1 {
                            return Err(SketchError::OpenLoop);
                        }
                    }
                    if loop_points.len() >= 3 {
                        loops.push(loop_points);
                    }
                }
            }
            // Every line must belong to a traversed loop.
            if visited_edges.len() != self.lines.len() {
                return Err(SketchError::OpenLoop);
            }
        }
        if !self.circles.is_empty() {
            let segments = circle_segments.clamp(8, 4096);
            for circle in &self.circles {
                let c = self.points[circle.center];
                let mut loop_points = Vec::with_capacity(segments);
                for k in 0..segments {
                    let a = std::f64::consts::TAU * k as f64 / segments as f64;
                    loop_points.push(Vec2::new(
                        c.x + circle.radius * a.cos(),
                        c.y + circle.radius * a.sin(),
                    ));
                }
                loops.push(loop_points);
            }
        }
        if loops.is_empty() {
            return Err(SketchError::NoProfile);
        }
        Ok(loops)
    }
}

/// Twice the signed area of a 2D polygon.
pub fn signed_area2(points: &[Vec2]) -> f64 {
    let mut a = 0.0;
    for i in 0..points.len() {
        let p = points[i];
        let q = points[(i + 1) % points.len()];
        a += p.cross(q);
    }
    a
}

/// Ensure a loop is counter-clockwise.
pub fn ensure_ccw(points: &mut Vec<Vec2>) {
    if signed_area2(points) < 0.0 {
        points.reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ingot_math::Frame;

    #[test]
    fn rectangle_solves_and_has_one_loop() {
        let mut s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 10.0, 6.0).unwrap();
        s.solve().unwrap();
        assert_eq!(s.points.len(), 4);
        let loops = s.loops(64).unwrap();
        assert_eq!(loops.len(), 1);
        assert!((signed_area2(&loops[0]).abs() - 120.0).abs() < 1e-6);
    }

    #[test]
    fn dimensions_drive_geometry() {
        let mut s = Sketch::rectangle(Frame::WORLD_XY, Vec2::ZERO, 10.0, 6.0).unwrap();
        // Change the width dimension and re-solve.
        for c in &mut s.constraints {
            if let Constraint::Distance { a, b, value } = c {
                if *a == 0 && *b == 1 {
                    *value = 14.0;
                }
            }
        }
        s.solve().unwrap();
        let loops = s.loops(64).unwrap();
        assert!((signed_area2(&loops[0]).abs() - 168.0).abs() < 1e-4);
    }

    #[test]
    fn horizontal_vertical_coincident() {
        let mut s = Sketch::new(Frame::WORLD_XY);
        let a = s.add_point(Vec2::new(0.0, 0.0), true).unwrap();
        let b = s.add_point(Vec2::new(5.0, 1.0), false).unwrap();
        let c = s.add_point(Vec2::new(5.0, 5.0), false).unwrap();
        s.constraints.push(Constraint::Horizontal { a, b });
        s.constraints.push(Constraint::Vertical { a: b, b: c });
        s.solve().unwrap();
        assert!((s.points[a].y - s.points[b].y).abs() < 1e-9);
        assert!((s.points[b].x - s.points[c].x).abs() < 1e-9);
    }

    #[test]
    fn circle_profile_and_radius_constraint() {
        let mut s = Sketch::circle(Frame::WORLD_XY, Vec2::ZERO, 2.0).unwrap();
        s.constraints.push(Constraint::Radius { circle: 0, value: 3.0 });
        s.solve().unwrap();
        let loops = s.loops(32).unwrap();
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].len(), 32);
    }

    #[test]
    fn open_and_branching_sketches_fail() {
        let mut s = Sketch::new(Frame::WORLD_XY);
        let a = s.add_point(Vec2::ZERO, false).unwrap();
        let b = s.add_point(Vec2::X, false).unwrap();
        let c = s.add_point(Vec2::Y, false).unwrap();
        s.add_line(a, b).unwrap();
        s.add_line(b, c).unwrap();
        assert!(s.loops(16).is_err());
        s.add_line(c, a).unwrap();
        s.add_line(a, c).unwrap();
        assert!(matches!(
            s.loops(16),
            Err(SketchError::BranchingVertex { .. })
        ));
    }

    #[test]
    fn solver_rejects_conflicting_fixed_points() {
        let mut s = Sketch::new(Frame::WORLD_XY);
        let a = s.add_point(Vec2::ZERO, true).unwrap();
        let b = s.add_point(Vec2::new(10.0, 0.0), true).unwrap();
        s.constraints.push(Constraint::Distance { a, b, value: 5.0 });
        let err = s.solve().unwrap_err();
        assert!(matches!(err, SketchError::Unsolved { .. }));
    }
}

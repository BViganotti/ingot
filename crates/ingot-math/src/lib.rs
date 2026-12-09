//! Ingot math foundation: vectors, matrices, transforms, intervals, tolerances,
//! and robust geometric predicates.

pub mod interval;
pub mod mat;
pub mod tolerance;
pub mod vec;

pub use interval::Interval;
pub use mat::{Affine3, Frame, Mat3, Mat4};
pub use tolerance::{Bounds3, Tolerance};
pub use vec::{Vec2, Vec3, Vec4};

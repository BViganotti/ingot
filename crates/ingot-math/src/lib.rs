//! Ingot math foundation: vectors, matrices, transforms, intervals, tolerances,
//! and robust geometric predicates.

pub mod exact;
pub mod interval;
pub mod mat;
pub mod predicates;
pub mod tolerance;
pub mod vec;

pub use exact::BigInt;
pub use interval::Interval;
pub use mat::{Affine3, Frame, Mat3, Mat4};
pub use predicates::{orient2d, orient3d, try_orient2d, try_orient3d, PredicateError};
pub use tolerance::{Bounds3, Tolerance};
pub use vec::{Vec2, Vec3, Vec4};

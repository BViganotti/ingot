//! Mesh representation, topology, import/export, and spatial acceleration.

pub mod bvh;
pub mod halfedge;
pub mod manifold;
pub mod obj;
pub mod mesh;
pub mod primitives;
pub mod stl;

pub use bvh::{Bvh, BvhStats, ClosestHit, Ray, RayHit};
pub use halfedge::{FaceData, HalfEdge, HalfEdgeMesh, VertexData};
pub use manifold::{analyze, is_watertight_independent, ManifoldReport};
pub use obj::{ObjError, ObjLimits};
pub use stl::{StlError, StlFormat, StlLimits};
pub use mesh::{
    Mesh, MeshError, MeshLimits, MeshSummary, Tri, WeldReport,
};
pub use primitives::*;

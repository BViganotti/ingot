//! Deterministic Studio part library. All parts are generated analytically.

use crate::StudioError;
use ingot_bool::{boolean, BooleanOp, BooleanOptions};
use ingot_math::Vec3;
use ingot_mesh::{primitives, Mesh};

#[derive(Clone, Copy, Debug)]
pub struct PartInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

pub const PARTS: &[PartInfo] = &[
    PartInfo {
        id: "bracket",
        name: "Bracket",
        description: "60 x 40 x 6 mm plate with two through holes",
    },
    PartInfo {
        id: "plate_hole",
        name: "Plate with hole",
        description: "20 x 20 x 4 mm plate with a 6 mm through hole",
    },
    PartInfo {
        id: "pocket_plate",
        name: "Pocket plate",
        description: "Pocketed plate for thickness and feature checks",
    },
    PartInfo {
        id: "boss_plate",
        name: "Boss plate",
        description: "Plate with a cylindrical boss",
    },
    PartInfo {
        id: "rib_plate",
        name: "Ribbed plate",
        description: "Plate with a thin reinforcing rib",
    },
    PartInfo {
        id: "slot_plate",
        name: "Slot plate",
        description: "Plate with an elongated slot pocket",
    },
    PartInfo {
        id: "tube",
        name: "Tube",
        description: "Hollow cylinder with a 1.5 mm wall",
    },
    PartInfo {
        id: "hollow_box",
        name: "Hollow box",
        description: "Sealed box shell with a 2 mm wall",
    },
    PartInfo {
        id: "sphere_shell",
        name: "Sphere",
        description: "Tessellated sphere for curvature sampling",
    },
];

pub fn parts() -> &'static [PartInfo] {
    PARTS
}

pub fn part_mesh(id: &str) -> Result<Mesh, StudioError> {
    match id {
        "bracket" => bracket(),
        "plate_hole" => Ok(primitives::plate_with_circular_hole(20.0, 20.0, 4.0, 3.0, 96)?),
        "pocket_plate" => Ok(primitives::plate_with_rect_pocket(
            30.0, 24.0, 8.0, 14.0, 10.0, 3.0, 96,
        )?),
        "boss_plate" => Ok(primitives::plate_with_boss(30.0, 30.0, 5.0, 5.0, 8.0, 96)?),
        "rib_plate" => Ok(primitives::plate_with_rib(
            50.0, 30.0, 5.0, 5.0, 35.0, 8.0, 96,
        )?),
        "slot_plate" => Ok(primitives::plate_with_rect_pocket(
            40.0, 24.0, 8.0, 26.0, 6.0, 3.0, 96,
        )?),
        "tube" => Ok(primitives::tube(10.0, 8.5, 30.0, 128)?),
        "hollow_box" => Ok(primitives::hollow_box(Vec3::new(40.0, 30.0, 20.0), 2.0)?),
        "sphere_shell" => Ok(primitives::sphere(12.0, 48, 64)?),
        _ => Err(StudioError::UnknownPart {
            id: id.to_string(),
        }),
    }
}

fn bracket() -> Result<Mesh, StudioError> {
    let mut base = primitives::box_mesh(Vec3::new(60.0, 40.0, 6.0))?;
    // Two through holes.
    for x in [-20.0, 20.0] {
        let mut tool = primitives::cylinder(3.0, 20.0, 64)?;
        tool.transform(|p| p + Vec3::new(x, 0.0, 0.0))?;
        base = boolean(&base, &tool, BooleanOp::Subtract, BooleanOptions::default())?.mesh;
    }
    Ok(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_builds_and_is_watertight() {
        for p in parts() {
            let m = part_mesh(p.id).unwrap();
            assert!(!m.is_empty(), "{}", p.id);
            assert!(
                ingot_mesh::is_watertight_independent(&m),
                "{} is not watertight: {:?}",
                p.id,
                ingot_bool::edge_diagnostics(&m)
            );
        }
    }

    #[test]
    fn unknown_part_is_refused() {
        assert!(part_mesh("nope").is_err());
    }
}

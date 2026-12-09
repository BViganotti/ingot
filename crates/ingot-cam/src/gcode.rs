//! G-code serialization for 2.5D toolpaths.

use crate::toolpath::{MoveKind, Toolpath};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GcodeOptions {
    pub feed: f64,
    pub plunge_feed: f64,
    pub spindle: f64,
    pub decimals: usize,
}

impl Default for GcodeOptions {
    fn default() -> Self {
        Self {
            feed: 600.0,
            plunge_feed: 150.0,
            spindle: 10_000.0,
            decimals: 3,
        }
    }
}

/// Produce a safe, deterministic G-code program.
pub fn to_gcode(toolpath: &Toolpath, options: GcodeOptions) -> String {
    let d = options.decimals.min(6);
    let mut out = String::new();
    out.push_str("(Ingot 2.5D toolpath)\n");
    out.push_str(&format!("(operation: {})\n", toolpath.operation.as_str()));
    out.push_str(&format!("(tool radius: {:.3} mm)\n", toolpath.tool_radius));
    out.push_str("G21\nG90\nG17\n");
    out.push_str(&format!(
        "M3 S{:.0}\n",
        options.spindle.max(0.0)
    ));
    let mut current: Option<(f64, f64, f64)> = None;
    for seg in &toolpath.segments {
        if seg.points.is_empty() {
            continue;
        }
        match seg.kind {
            MoveKind::Rapid => {
                for p in &seg.points {
                    out.push_str(&format!(
                        "G0 X{:.*} Y{:.*} Z{:.*}\n",
                        d, p.x, d, p.y, d, p.z
                    ));
                }
            }
            MoveKind::Plunge => {
                for p in &seg.points {
                    out.push_str(&format!(
                        "G1 X{:.*} Y{:.*} Z{:.*} F{:.1}\n",
                        d, p.x, d, p.y, d, p.z, options.plunge_feed
                    ));
                }
            }
            MoveKind::Cut => {
                for p in &seg.points {
                    let is_same = current
                        .map(|(x, y, z)| {
                            (x - p.x).abs() < 1e-9
                                && (y - p.y).abs() < 1e-9
                                && (z - p.z).abs() < 1e-9
                        })
                        .unwrap_or(false);
                    if is_same {
                        continue;
                    }
                    out.push_str(&format!(
                        "G1 X{:.*} Y{:.*} Z{:.*} F{:.1}\n",
                        d, p.x, d, p.y, d, p.z, options.feed
                    ));
                    current = Some((p.x, p.y, p.z));
                }
            }
        }
        if let Some(last) = seg.points.last() {
            current = Some((last.x, last.y, last.z));
        }
    }
    out.push_str("M5\nM30\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolpath::{generate, Operation, ToolpathOptions};
    use ingot_math::Vec3;
    use ingot_mesh::primitives;

    #[test]
    fn gcode_has_header_and_moves() {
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
        let g = to_gcode(&path, GcodeOptions::default());
        assert!(g.contains("G21"));
        assert!(g.contains("G90"));
        assert!(g.contains("M30"));
        assert!(g.contains("G0 X"));
        assert!(g.contains("G1 X"));
        assert!(!g.contains("NaN"));
        assert!(!g.contains("inf"));
    }

    #[test]
    fn feed_and_decimals_are_respected() {
        let m = primitives::box_mesh(Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let path = generate(
            &m,
            ToolpathOptions {
                operation: Operation::Contour,
                tool_radius: 0.5,
                stepdown: 1.0,
                stepover: 1.0,
                ..ToolpathOptions::default()
            },
        )
        .unwrap();
        let g = to_gcode(
            &path,
            GcodeOptions {
                feed: 123.0,
                plunge_feed: 45.0,
                spindle: 8000.0,
                decimals: 2,
            },
        );
        assert!(g.contains("F123.0"));
        assert!(g.contains("F45.0"));
        assert!(g.contains("S8000"));
        assert!(g.contains("M3"));
    }
}

//! Ingot launcher and batch tools.
//!
//! The product surface is the Studio; this binary starts it and also provides
//! deterministic batch analysis for tests, benchmarks, and reports.

use ingot::cam::{
    generate as generate_toolpath, to_gcode, GcodeOptions, Operation, ToolpathOptions,
};
use ingot::dfm::{analyze as analyze_dfm, DfmOptions};
use ingot::math::{Tolerance, Vec2, Vec3};
use ingot::mesh::{obj, stl, Mesh};
use ingot::model::FeatureTree;
use ingot::studio::{part_mesh, parts, StudioOptions, StudioServer};
use std::path::{Path, PathBuf};

fn main() {
    if let Err(e) = run() {
        eprintln!("ingot: {e}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return studio(&[]);
    }
    match args[0].as_str() {
        "studio" => studio(&args[1..]),
        "analyze" => analyze(&args[1..]),
        "info" => info(&args[1..]),
        "export" => export(&args[1..]),
        "cam" => cam(&args[1..]),
        "demo" => demo(),
        "parts" => {
            for p in parts() {
                println!("{:<14} {} — {}", p.id, p.name, p.description);
            }
            Ok(())
        }
        "help" | "--help" | "-h" => {
            usage();
            Ok(())
        }
        other => Err(format!("unknown command '{other}'; try 'ingot help'")),
    }
}

fn usage() {
    println!(
        "Ingot — local CAD and manufacturability workbench\n\
         \n\
         Commands:\n\
           ingot studio [--no-open] [--port N]   Start the Studio and open the browser\n\
           ingot analyze <file> [--json out]     Run DFM analysis on an STL/OBJ file\n\
           ingot info <file>                     Print mesh statistics\n\
           ingot export <file> --format stl|obj --out <file>\n\
           ingot cam <file> --out <file.nc> [--op pocket|contour] [--tool R]\n\
           ingot demo                            Analyze generated demo parts\n\
           ingot parts                           List the Studio part library\n"
    );
}

fn studio(args: &[String]) -> Result<(), String> {
    let mut options = StudioOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--no-open" => options.open_browser = false,
            "--port" => {
                i += 1;
                options.port = args
                    .get(i)
                    .ok_or("--port needs a number")?
                    .parse()
                    .map_err(|_| "--port must be a number")?;
            }
            other => return Err(format!("unknown studio option '{other}'")),
        }
        i += 1;
    }
    let server = StudioServer::bind(options).map_err(|e| e.to_string())?;
    println!("Ingot Studio: {}", server.local_url());
    println!("Press Ctrl-C to stop.");
    if options.open_browser {
        let _ = server.open_browser();
    }
    server.serve().map_err(|e| e.to_string())
}

fn load_mesh(path: &str) -> Result<Mesh, String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(format!("file not found: {path}"));
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "stl" => stl::read_file(p)
            .map(|(m, _)| m)
            .map_err(|e| e.to_string()),
        "obj" => obj::read_file(p).map_err(|e| e.to_string()),
        _ => stl::read_file(p)
            .map(|(m, _)| m)
            .map_err(|e| format!("unsupported extension: {e}")),
    }
}

fn parse_pull(s: &str) -> Result<Vec3, String> {
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 3 {
        return Err("pull must be x,y,z".to_string());
    }
    let x = parts[0].parse::<f64>().map_err(|_| "bad pull x")?;
    let y = parts[1].parse::<f64>().map_err(|_| "bad pull y")?;
    let z = parts[2].parse::<f64>().map_err(|_| "bad pull z")?;
    let v = Vec3::new(x, y, z);
    if v.normalized().is_none() {
        return Err("pull must be non-zero".to_string());
    }
    Ok(v)
}

fn analyze(args: &[String]) -> Result<(), String> {
    let mut file = None;
    let mut out: Option<PathBuf> = None;
    let mut pull = Vec3::Z;
    let mut min_wall = 1.0;
    let mut min_draft = 1.0;
    let mut tool = 2.0;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i).ok_or("--json needs a path")?));
            }
            "--pull" => {
                i += 1;
                pull = parse_pull(args.get(i).ok_or("--pull needs x,y,z")?)?;
            }
            "--min-wall" => {
                i += 1;
                min_wall = args
                    .get(i)
                    .ok_or("--min-wall needs a value")?
                    .parse()
                    .map_err(|_| "bad min-wall")?;
            }
            "--min-draft" => {
                i += 1;
                min_draft = args
                    .get(i)
                    .ok_or("--min-draft needs a value")?
                    .parse()
                    .map_err(|_| "bad min-draft")?;
            }
            "--tool" => {
                i += 1;
                tool = args
                    .get(i)
                    .ok_or("--tool needs a value")?
                    .parse()
                    .map_err(|_| "bad tool radius")?;
            }
            other if !other.starts_with('-') => file = Some(other.to_string()),
            other => return Err(format!("unknown analyze option '{other}'")),
        }
        i += 1;
    }
    let file = file.ok_or("analyze needs an STL or OBJ file")?;
    let mesh = load_mesh(&file)?;
    let report = analyze_dfm(
        &mesh,
        DfmOptions {
            pull,
            min_wall_thickness: min_wall,
            min_draft_deg: min_draft,
            tool_radius: tool,
            tolerance: Tolerance::default(),
            ..DfmOptions::default()
        },
    )
    .map_err(|e| e.to_string())?;
    let json = report.to_json_string();
    if let Some(path) = out {
        std::fs::write(&path, &json).map_err(|e| e.to_string())?;
        println!("wrote {}", path.display());
    } else {
        println!("{json}");
    }
    Ok(())
}

fn info(args: &[String]) -> Result<(), String> {
    let file = args.first().ok_or("info needs a file")?;
    let mesh = load_mesh(file)?;
    let report = ingot::mesh::analyze(&mesh).map_err(|e| e.to_string())?;
    println!("file: {file}");
    println!("vertices: {}", mesh.vertex_count());
    println!("triangles: {}", mesh.triangle_count());
    println!("area: {:.6}", mesh.area());
    println!("signed volume: {:.6}", mesh.signed_volume());
    println!("watertight: {}", report.is_watertight());
    println!("components: {}", report.connected_components);
    println!("euler: {}", report.euler_characteristic);
    Ok(())
}

fn export(args: &[String]) -> Result<(), String> {
    let mut file = None;
    let mut format = None;
    let mut output = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                i += 1;
                format = Some(args.get(i).ok_or("--format needs stl or obj")?.to_string());
            }
            "--out" => {
                i += 1;
                output = Some(PathBuf::from(args.get(i).ok_or("--out needs a path")?));
            }
            other if !other.starts_with('-') => file = Some(other.to_string()),
            other => return Err(format!("unknown export option '{other}'")),
        }
        i += 1;
    }
    let file = file.ok_or("export needs a file")?;
    let output = output.ok_or("export needs --out")?;
    let mesh = load_mesh(&file)?;
    let format = format.unwrap_or_else(|| {
        output
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("stl")
            .to_ascii_lowercase()
    });
    match format.as_str() {
        "stl" => stl::write_binary(&mesh, std::fs::File::create(&output).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?,
        "obj" => obj::write_obj(&mesh, std::fs::File::create(&output).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?,
        other => return Err(format!("unsupported format '{other}'")),
    }
    println!("wrote {}", output.display());
    Ok(())
}

fn cam(args: &[String]) -> Result<(), String> {
    let mut file = None;
    let mut out = None;
    let mut operation = Operation::Pocket;
    let mut tool = 1.5;
    let mut step = 1.0;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i).ok_or("--out needs a path")?));
            }
            "--op" => {
                i += 1;
                operation = match args.get(i).map(String::as_str) {
                    Some("pocket") => Operation::Pocket,
                    Some("contour") => Operation::Contour,
                    _ => return Err("--op must be pocket or contour".to_string()),
                };
            }
            "--tool" => {
                i += 1;
                tool = args
                    .get(i)
                    .ok_or("--tool needs a value")?
                    .parse()
                    .map_err(|_| "bad tool radius")?;
            }
            "--step" => {
                i += 1;
                step = args
                    .get(i)
                    .ok_or("--step needs a value")?
                    .parse()
                    .map_err(|_| "bad step")?;
            }
            other if !other.starts_with('-') => file = Some(other.to_string()),
            other => return Err(format!("unknown cam option '{other}'")),
        }
        i += 1;
    }
    let file = file.ok_or("cam needs a file")?;
    let out = out.ok_or("cam needs --out")?;
    let mesh = load_mesh(&file)?;
    let path = generate_toolpath(
        &mesh,
        ToolpathOptions {
            operation,
            tool_radius: tool,
            stepdown: step,
            stepover: step,
            ..ToolpathOptions::default()
        },
    )
    .map_err(|e| e.to_string())?;
    let gcode = to_gcode(&path, GcodeOptions::default());
    std::fs::write(&out, gcode).map_err(|e| e.to_string())?;
    println!(
        "wrote {} ({} levels, {:.1} mm cutting)",
        out.display(),
        path.levels.len(),
        path.cutting_length
    );
    Ok(())
}

fn demo() -> Result<(), String> {
    for p in parts() {
        let mesh = part_mesh(p.id).map_err(|e| e.to_string())?;
        let report = analyze_dfm(&mesh, DfmOptions::default()).map_err(|e| e.to_string())?;
        println!(
            "{:<14} tris={:<6} min_wall={:.3} draft={:.2} undercut={:.1} features={} pass={}",
            p.id,
            mesh.triangle_count(),
            report.thickness.stats.min,
            report.draft.min_angle_deg,
            report.undercut.undercut_area,
            report.features_summary.len(),
            report.pass
        );
    }
    // A tiny parametric model demonstration.
    let tree = FeatureTree::plate_with_hole(Vec2::new(40.0, 30.0), 6.0, 4.0)
        .map_err(|e| e.to_string())?;
    let rebuilt = tree.rebuild().map_err(|e| e.to_string())?;
    println!(
        "parametric plate: tris={} volume={:.3}",
        rebuilt.mesh.triangle_count(),
        rebuilt.mesh.volume()
    );
    Ok(())
}

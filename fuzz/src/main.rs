//! Deterministic fuzz harness for parsers and geometric queries.
//!
//! Run with `cargo run --release -p ingot-fuzz -- --iterations 10000`.
//! A panic is a failure: the harness records it and exits non-zero.

use ingot::json;
use ingot::math::{Tolerance, Vec3};
use ingot::mesh::{bvh::Ray, obj, primitives, stl, Bvh};
use std::panic::{catch_unwind, AssertUnwindSafe};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn byte(&mut self) -> u8 {
        self.next() as u8
    }
    fn f(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (self.next() as f64 / u64::MAX as f64) * (hi - lo)
    }
}

fn main() {
    let mut iterations = 10_000u64;
    let mut seed = 0x1234_5678_9abc_def0u64;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--iterations" | "-n" => {
                i += 1;
                iterations = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(iterations);
            }
            "--seed" => {
                i += 1;
                seed = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(seed);
            }
            "--help" | "-h" => {
                println!("usage: ingot-fuzz [--iterations N] [--seed S]");
                return;
            }
            _ => {}
        }
        i += 1;
    }
    let mut rng = Rng(seed);
    let mut panics = 0usize;
    let mut stl_ok = 0usize;
    let mut obj_ok = 0usize;
    let mut json_ok = 0usize;
    let mut mesh_queries = 0usize;

    let ascii_stl = b"solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid x\n";
    let obj_text = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    let json_text = br#"{"part":"bracket","pull":[0,0,1],"size":[1,2,3],"ok":true}"#;

    for iteration in 0..iterations {
        let len = 1 + (rng.next() % 512) as usize;
        let soup: Vec<u8> = (0..len).map(|_| rng.byte()).collect();
        let result = catch_unwind(AssertUnwindSafe(|| {
            match iteration % 8 {
                0 | 1 => {
                    if let Ok((m, _)) = stl::parse(&soup) {
                        let _ = m.bounds();
                        return 3;
                    }
                }
                2 | 3 => {
                    if let Ok(m) = obj::parse(&soup) {
                        let _ = m.volume();
                        return 4;
                    }
                }
                4 => {
                    let text = String::from_utf8_lossy(&soup);
                    if json::parse(&text).is_ok() {
                        return 5;
                    }
                }
                5 => {
                    let mutated = mutate(ascii_stl, &mut rng);
                    if stl::parse(&mutated).is_ok() {
                        return 3;
                    }
                }
                6 => {
                    let mutated = mutate(obj_text, &mut rng);
                    if obj::parse(&mutated).is_ok() {
                        return 4;
                    }
                }
                _ => {
                    let mutated = mutate(json_text, &mut rng);
                    let text = String::from_utf8_lossy(&mutated);
                    if json::parse(&text).is_ok() {
                        return 5;
                    }
                }
            }
            0
        }));
        match result {
            Ok(3) => stl_ok += 1,
            Ok(4) => obj_ok += 1,
            Ok(5) => json_ok += 1,
            Ok(_) => {}
            Err(_) => panics += 1,
        }

        // Random mesh and ray queries.
        if iteration % 17 == 0 {
            let r = catch_unwind(AssertUnwindSafe(|| {
                let m = primitives::sphere(1.0, 8, 12).unwrap();
                let bvh = Bvh::build(&m).unwrap();
                for _ in 0..8 {
                    let o = Vec3::new(
                        rng.f(-3.0, 3.0),
                        rng.f(-3.0, 3.0),
                        rng.f(-3.0, 3.0),
                    );
                    let d = Vec3::new(
                        rng.f(-1.0, 1.0),
                        rng.f(-1.0, 1.0),
                        rng.f(-1.0, 1.0),
                    );
                    if let Some(ray) = Ray::new(o, d) {
                        let _ = bvh.raycast(&m, ray);
                        let _ = bvh.raycast_all(&m, ray);
                    }
                    let _ = bvh.closest_point(&m, o, f64::INFINITY);
                }
                let caster = ingot::field::RayCaster::build(&m, Tolerance::default()).unwrap();
                let _ = caster.classify(Vec3::new(rng.f(-2.0, 2.0), 0.0, 0.0));
                let _ = ingot::field::signed_distance(&caster, o_of(&mut rng));
            }));
            match r {
                Ok(()) => mesh_queries += 1,
                Err(_) => panics += 1,
            }
        }
    }
    println!(
        "iterations={iterations} panics={panics} stl_valid={stl_ok} obj_valid={obj_ok} json_valid={json_ok} mesh_queries={mesh_queries}"
    );
    if panics > 0 {
        std::process::exit(1);
    }
}

fn o_of(rng: &mut Rng) -> Vec3 {
    Vec3::new(rng.f(-2.0, 2.0), rng.f(-2.0, 2.0), rng.f(-2.0, 2.0))
}

fn mutate(seed: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut out = seed.to_vec();
    for _ in 0..(1 + rng.next() % 8) {
        if out.is_empty() {
            out.push(rng.byte());
            continue;
        }
        match rng.next() % 4 {
            0 => {
                let i = (rng.next() as usize) % out.len();
                out[i] = rng.byte();
            }
            1 => {
                let i = (rng.next() as usize) % out.len();
                out.truncate(i);
            }
            2 => {
                let i = (rng.next() as usize) % out.len();
                out.insert(i, rng.byte());
            }
            _ => out.push(rng.byte()),
        }
    }
    out
}

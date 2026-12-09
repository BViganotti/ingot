//! Malformed-input hardening: 1,000 mutated STL/OBJ buffers must fail cleanly.

use ingot::mesh::{obj, stl};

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

    fn range(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn mutate(seed: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut out = seed.to_vec();
    let mutations = 1 + rng.range(12);
    for _ in 0..mutations {
        if out.is_empty() {
            out.push(rng.byte());
            continue;
        }
        match rng.range(5) {
            0 => {
                let i = rng.range(out.len());
                out[i] = rng.byte();
            }
            1 => {
                let i = rng.range(out.len());
                out.truncate(i);
            }
            2 => {
                let i = rng.range(out.len());
                out.insert(i, rng.byte());
            }
            3 => {
                let i = rng.range(out.len());
                out.remove(i);
            }
            _ => {
                let n = rng.range(24);
                for _ in 0..n {
                    out.push(rng.byte());
                }
            }
        }
    }
    out
}

#[test]
fn one_thousand_malformed_stl_and_obj_inputs_never_panic() {
    let ascii_stl = b"solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid x\n";
    let obj_text = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    let mut rng = Rng(0x1234_5678_9abc_def0);
    let mut stl_count = 0usize;
    let mut obj_count = 0usize;
    for i in 0..1000 {
        let (bytes, is_stl) = if i % 2 == 0 {
            stl_count += 1;
            (mutate(ascii_stl, &mut rng), true)
        } else {
            obj_count += 1;
            (mutate(obj_text, &mut rng), false)
        };
        // Both parsers must return normally. A mutation may accidentally
        // remain valid; the contract is "no panic, bounded work".
        if is_stl {
            let _ = stl::parse(&bytes);
        } else {
            let _ = obj::parse(&bytes);
        }
        // Also exercise the byte-soup path independently.
        let soup: Vec<u8> = (0..(rng.range(300))).map(|_| rng.byte()).collect();
        if i % 3 == 0 {
            let _ = stl::parse(&soup);
        } else if i % 3 == 1 {
            let _ = obj::parse(&soup);
        }
    }
    assert_eq!(stl_count, 500);
    assert_eq!(obj_count, 500);
}

#[test]
fn pathological_headers_and_counts_are_bounded() {
    let mut binary = vec![0u8; 84];
    binary[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(stl::parse(&binary).is_err());

    let mut truncated = vec![0u8; 84];
    truncated[80..84].copy_from_slice(&100u32.to_le_bytes());
    assert!(stl::parse(&truncated).is_err());

    let long_line = format!("v {} 0 0\n", "9".repeat(1_000_000));
    assert!(obj::parse(long_line.as_bytes()).is_err());

    let deep_faces = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n".repeat(1000);
    assert!(obj::parse(deep_faces.as_bytes()).is_ok());
}

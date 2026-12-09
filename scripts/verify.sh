#!/bin/sh
# Local release verification. This is not CI; run it from the repository root.
set -eu

echo "== build =="
cargo build --release

echo "== tests (debug) =="
cargo test

echo "== tests (release) =="
cargo test --release

echo "== examples =="
cargo run --release --example make_parts >/dev/null
cargo run --release --example analyze_part -- examples/parts/plate_hole.stl >/dev/null
cargo run --release --example boolean_demo >/dev/null
cargo run --release --example feature_tree >/dev/null
cargo run --release --example cam_demo >/dev/null

echo "== fuzz =="
cargo run --release -p ingot-fuzz -- --iterations 10000

echo "== bench =="
cargo run --release -p ingot-bench -- --quick

echo "all checks complete"

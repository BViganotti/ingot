# Fuzz harness

The fuzz harness is deterministic and uses only the standard library.

```sh
cargo run --release -p ingot-fuzz -- --iterations 10000 --seed 12345
```

## Modes

For each iteration, one of the following is exercised:

- raw byte soup through the STL parser;
- raw byte soup through the OBJ parser;
- raw byte soup through the JSON parser;
- structured mutation of a valid ASCII STL;
- structured mutation of a valid OBJ;
- structured mutation of a valid JSON document;
- random ray, closest-point, point-classification, and SDF queries on a
  deterministic sphere.

Every case runs inside `catch_unwind`. A panic increments the panic counter and
the process exits non-zero. A valid parse is counted but is not a failure.

## Expectations

Malformed input must fail with a typed error and bounded work. Memory is bounded
by the parser limits: 64 MiB for STL, 128 MiB for OBJ, and the JSON byte/depth/
node/string limits. The harness intentionally uses small buffers so the run is
fast; targeted limit tests live in `tests/parser_limits.rs` and
`tests/malformed.rs`.

## Output

```text
iterations=10000 panics=0 stl_valid=... obj_valid=... json_valid=... mesh_queries=...
```

A non-zero exit means at least one panic was observed.

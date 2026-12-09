# Feature corpus

The acceptance corpus is generated, not downloaded. Each entry has a single
expected class unless marked negative.

| Class | Count | Shape |
|---|---|---|
| Hole | 4 | square plate with a circular through hole |
| Pocket | 4 | square plate with a compact rectangular pocket |
| Boss | 4 | square plate with a cylindrical boss |
| Rib | 4 | square plate with a thin rectangular rib |
| Slot | 4 | square plate with an elongated rectangular pocket |
| Negative | 2 | plain box, tessellated sphere |

The unit test in `crates/ingot-dfm/src/features.rs` uses three variants per
class; `tests/acceptance_features.rs` uses four plus both negatives. Variants
change plate size, hole radius, pocket dimensions, boss radius/height, rib
length/width, and slot aspect ratio.

## Metrics

For each part:

- a true positive is recorded when the expected class is present;
- every emitted feature of another class is a false positive;
- a missing expected class is a false negative;
- a negative part counts every emitted feature as a false positive.

The test asserts precision and recall of at least 0.95.

## Why these shapes

The corpus exercises the actual rules rather than labels attached to opaque
meshes:

- holes test cylinder fit, concavity, diameter, and depth;
- pockets and slots test depression, interior boundary, and aspect ratio;
- bosses and ribs test elevation, interior boundary, and aspect ratio;
- the box and sphere test that base surfaces and curved patches do not become
  spurious features.

Adding a new class requires a new geometric predicate, a negative case, and a
new row here. There is no training step to tune.

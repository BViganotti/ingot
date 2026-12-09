# Mesh formats

## STL

Binary and ASCII STL are supported.

Binary layout:

```text
80-byte header
u32 little-endian triangle count
for each triangle:
  f32 normal[3]
  f32 vertex[3][3]
  u16 attribute byte count
```

The parser accepts a buffer as binary only when the declared count produces the
exact byte length `84 + 50 * count`. This prevents an ASCII file whose bytes at
offset 80 happen to look like a count from being misread. The normal is parsed
but recomputed from the triangle winding, because STL normals are frequently
wrong.

ASCII parsing accepts `solid`, `facet`, `outer loop`, `vertex`, `endloop`,
`endfacet`, and `endsolid`. A facet must contain exactly three vertices.

Hard limits:

- 64 MiB input;
- 1,500,000 triangles;
- 4,096 bytes per ASCII line;
- coordinates must be finite and at most `1e9` in magnitude.

Imported triangles are welded at `1e-9` and degenerate faces are removed.

## OBJ

The importer reads vertex positions (`v`) and faces (`f`). Texture and normal
indices are accepted and ignored. Faces may be triangles or polygons; polygons
are fan-triangulated. Positive and negative (relative) indices are supported.
Zero indices and forward references are rejected.

Hard limits:

- 128 MiB input;
- 2,000,000 vertices;
- 4,000,000 faces;
- 16 KiB per line;
- 4,096 vertices per face;
- coordinates must be finite and at most `1e9` in magnitude.

## Export

Binary STL and OBJ are written deterministically from the current indexed mesh.
ASCII STL is also available from the library. Export never mutates the mesh.

## Failure modes

Every parser returns a typed error with a line number or context where possible.
Malformed input is tested with 1,000 mutated buffers in the integration suite
and the fuzz harness. No parser panics on malformed input.

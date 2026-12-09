# Security and privacy

Ingot is a local desktop workbench. It does not upload models, call cloud
services, include analytics, or use external assets.

## Network surface

- The Studio listener binds only to `127.0.0.1`.
- The port is ephemeral unless `--port N` is passed.
- A 192-bit token is read from `/dev/urandom` when available and falls back to a
  time/process-id xorshift only if the OS source cannot be read.
- The token is required for every API request, in the query string or in the
  `X-Ingot-Token` header. Comparison is constant-time with respect to the token
  value.
- Static assets contain no secrets. There is no filesystem path parameter, so
  path traversal is not possible.
- Responses use `Cache-Control: no-store`, `Connection: close`, and
  `X-Content-Type-Options: nosniff`.

## Resource bounds

- HTTP headers: 32 KiB.
- HTTP bodies: 16 MiB.
- JSON: byte, depth, node, and string limits.
- STL: 64 MiB, 1.5M triangles, 4 KiB lines.
- OBJ: 128 MiB, 2M vertices, 4M faces, 16 KiB lines, 4K vertices per face.
- Boolean, BSP, thickness, CAM, and feature options have explicit limits.
- The server handles one request at a time and sets read/write timeouts.

## Robustness

- Parsers never trust a declared count for allocation or indexing.
- Non-finite and out-of-range coordinates are refused.
- Geometric operations return typed errors for unsupported input.
- Malformed parser input is covered by 1,000 mutated buffers and a deterministic
  fuzz harness.
- Studio handlers are wrapped with `catch_unwind` so a logic bug returns a 500
  rather than terminating the process.

## Data

The part library is generated analytically. It contains no customer CAD files,
personal data, proprietary models, or secrets. Example metadata uses generic
names only.

## Reporting a problem

Open an issue with a minimal synthetic reproduction. Do not attach customer
geometry. If a model triggers a panic, include the byte length and format, not
the model itself, until a synthetic reduction is available.

# Studio

## Launch

```sh
cargo run --release -- studio
```

The launcher binds an ephemeral port on `127.0.0.1`, generates a random token
from the operating system, prints the tokenized URL, and opens the default
browser. `--no-open` suppresses the browser and `--port N` selects a fixed port.
There is no terminal interaction after launch.

## Security model

- The listener is bound only to `127.0.0.1`.
- Every API request requires the token in the query string or in
  `X-Ingot-Token`.
- Token comparison iterates all bytes and accumulates differences.
- Header size, body size, and parser depth are bounded.
- Static assets are served from compile-time strings; there is no filesystem
  path traversal surface.
- HTTP responses set `Cache-Control: no-store`, `Connection: close`, and
  `X-Content-Type-Options: nosniff`.

## Viewer

The viewer is original raw WebGL, not a rendering library:

- indexed mesh expanded to per-triangle attributes for crisp per-face colors;
- perspective orbit camera with pan and zoom;
- Lambert shading with a two-sided normal flip for clipped interiors;
- wall-thickness heatmap from the kernel's per-face values;
- clipping plane along Z with a discard shader;
- feature, undercut, and low-draft face highlights;
- pull-direction arrow gizmo;
- CAM toolpath overlay with rapid/plunge/cut colors.

No CDN, web font, image, or external asset is used.

## API

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/parts` | part library |
| GET | `/api/part?id=` | mesh geometry |
| POST | `/api/analyze` | full DFM analysis + mesh heatmap |
| POST | `/api/cam` | 2.5D toolpath, interference, G-code |
| POST | `/api/model` | rebuild a parametric plate with a hole |
| POST | `/api/boolean` | union/subtract/intersect two library parts |
| GET | `/api/report?part=` | DFM report and heatmap JSON |
| GET | `/api/health` | version and liveness |

Request bodies are JSON. Errors are JSON objects with an `error` string and an
HTTP 4xx/5xx status.

## Demo flow

1. Select a part (the bracket has two holes).
2. Analysis runs automatically and colors the mesh by thickness.
3. Move the pull direction or thresholds and press Analyze.
4. Drag the clip slider to inspect the cross-section.
5. Click a recognized feature to highlight its faces.
6. Generate a pocket or contour toolpath and inspect the overlay and G-code.
7. Download the DFM JSON or G-code.

Playwright covers the load → heatmap → cross-section → DFM report → undercut
highlight sequence.

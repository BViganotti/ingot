# DFM JSON schema

The Studio and batch tools exchange DFM results as JSON. The schema name is
`ingot.dfm.v1`.

## Top level

```json
{
  "schema": "ingot.dfm.v1",
  "pass": false,
  "pull": [0, 0, 1],
  "options": {},
  "summary": {},
  "thickness": {},
  "draft": {},
  "undercut": {},
  "reach": {},
  "features": [],
  "issues": []
}
```

## summary

| Field | Meaning |
|---|---|
| `min_wall` | minimum measured thickness |
| `min_draft_deg` | minimum face draft angle |
| `undercut_area` | total undercut area |
| `min_feature_size` | minimum of wall, hole diameter, pocket/slot width, rib width |
| `feature_count` | recognized feature count |

## thickness

`min`, `max`, `mean`, `median`, `p05`, `p95`, `threshold`, `below_ratio`,
`valid`, `samples`, and `face_thickness` (one value or `null` per triangle).

## draft

`min_deg`, `max_deg`, `mean_deg`, `offending_ratio`, `offending_faces`,
and `face_angles_deg` (one value per triangle).

## undercut

`ratio`, `area`, `faces`, and `face_flags` (one boolean per triangle).

## reach

`tool_radius`, `blocked_ratio`, `blocked_area`, `reachable_area`,
`blocked_faces`, and `face_flags`.

## features

Each feature has:

```json
{
  "kind": "hole",
  "position": [x, y, z],
  "axis": [x, y, z],
  "diameter": 6.0,
  "depth": 4.0,
  "height": 0.0,
  "length": 6.0,
  "width": 6.0,
  "area": 75.4,
  "confidence": 0.98,
  "faces": [12, 13]
}
```

`kind` is one of `hole`, `pocket`, `boss`, `rib`, `slot`.

## issues

Each issue has `kind`, `severity` (`error` or `warning`), `message`, `value`,
and `limit`. Issue kinds are `thin_wall`, `low_draft`, `undercut`,
`unreachable`, and `small_feature`.

## Determinism

Object key order is insertion order and numbers are serialized without
locale-dependent formatting. Arrays are ordered by face index or feature sort
order. Repeated runs on the same mesh and options produce identical JSON.

# Project format v1

`.studio.json` is UTF-8 JSON. `format_version` is mandatory and currently must equal `1`; unsupported versions fail rather than being silently reinterpreted. Unknown fields in authored structures are rejected. Future incompatible schema changes require an explicit migration.

The complete schema is defined by public serde types in `studio-core/src/scene.rs` and `geometry.rs`.

```json
{
  "format_version": 1,
  "name": "Empty project",
  "revision": 0,
  "objects": {},
  "next_id": 1,
  "duration": 6.0,
  "fps": 24,
  "tracks": [],
  "camera": {"eye": [11,8,13], "target": [0,1,0], "orthographic": false, "fov": 50},
  "active_camera": null,
  "light_direction": [-0.379,0.758,0.531]
}
```

## Objects

`objects` maps decimal ID strings to objects containing `id`, `name`, `parent`, `geometry`, `transform`, `material`, and `dynamic`. IDs must match the map key and be below `next_id`.

- Geometry: `{"kind":"cube"}`, `{"kind":"sphere"}`, `{"kind":"group"}`, `{"kind":"camera","orthographic":false,"fov":50}`, or `{"kind":"mesh","mesh":{"vertices":[[x,y,z],...],"triangles":[[i,j,k],...]}}`.
- Transform: `position` and positive `scale` are three-component arrays; `rotation` is a normalized quaternion `[x,y,z,w]`.
- Material: `color` is an RGB float array in 0–1 and `emission` is a scalar in 0–1. No texture paths or external URLs are accepted.
- Parent: another ID or `null`. Cycles, missing parents and depth above 64 are rejected.

## Animation

`tracks` contains `{ "object": ID, "keys": [{"time": seconds, "transform": ...}] }`.

There is at most one track per object. Key times must be finite, unique, sorted, nonnegative and inside the duration. Endpoint values hold outside the keyed interval. Position/scale interpolate linearly; normalized rotations use quaternion slerp. Browser playback loops at the project duration.

## Storage and concurrency

Server mutations increment the revision and reject stale `expected_revision` values. Immutable previous documents are retained under `history/`, with the latest 20 revisions kept. A restore is a new revision, not a rollback of the revision counter.

Browser autosave uses eframe's local persistence every five seconds. Browser storage may be cleared by the browser or user; export important projects. Remote saves are explicit. A damaged saved document is not used as a live scene.

Native files are written atomically and fsynced. No database is required for the initial single-host server. File-backed revision storage is not a multi-host transactional database and must not be shared by multiple server processes.

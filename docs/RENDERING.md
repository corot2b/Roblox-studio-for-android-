# Rendering and recovery

Opt-in cinematic exports use `Project.environment`: bounded ambient/sky/moon colors, up to 16 practical point lights and distance fog. `Material.surface` selects plain, brick, stone, wood or metal; metal currently uses the plain surface response. Existing files that omit these fields retain their original render path. `studio-render/src/cinematic.rs` adds shadow mapping, patterned surfaces, fog, a highlight shoulder and bounded bloom. This is a CPU export path; the wgpu editor preview remains the existing flat shader. The complete original production example and reproduction steps are in `productions/last-light/README.md`.

## Two real rendering paths

**Viewport:** a custom wgpu raster pipeline with a perspective/orthographic camera, depth buffer and reusable GPU resources. egui displays its texture.

**Export:** a custom Rust CPU triangle rasterizer. It performs homogeneous frustum clipping, pixel coverage and depth testing, with directional diffuse/emissive flat shading. It is a deterministic fallback renderer, not a ray tracer, PBR renderer or production-quality film renderer.

## Job lifecycle

```text
queued → running → complete
            ├──→ paused → queued
            ├──→ cancelled → queued
            └──→ failed → queued
process restart: running → queued; paused stays paused
```

Each job gets an immutable `scene.json` snapshot, `job.json`, `frame-NNNNNN.png`, a bounded-by-process `worker.log`, and eventually `output.mp4` under `data/jobs/<server-generated UUID>/`.

For each frame the coordinator:

1. Checks job state and free disk reserve.
2. Reuses a cached frame only if it decodes and has the expected dimensions.
3. Launches a fresh `studio-server --render-frame <job-directory> <frame>` child.
4. Bounds the child with a 60-second watchdog.
5. Writes the PNG to a unique file on the same filesystem, fsyncs, atomically renames and fsyncs the directory.
6. Saves the updated progress checkpoint.

After all frames are saved, FFmpeg encodes a fixed input pattern to `output.partial.mp4`. Only a successful encoder exit allows renaming to `output.mp4`. Encoding has a 120-second watchdog. Failed encoding retains all PNGs; fix the encoder and resume to avoid rerendering.

Pause/cancel checks occur while child work runs, at approximately 100 ms intervals. Children are killed and reaped on a normal cancel. Graceful shutdown returns active work to `queued`. The supplied systemd unit kills the full process group after an abnormal coordinator failure, preventing orphan workers in that deployment.

## Limits

| Resource | Initial limit |
|---|---|
| Scene | 2,000 objects, 100,000 triangles |
| Mesh | 20,000 vertices, 40,000 triangles |
| Animation | 20,000 keys; 120 seconds; up to 60 fps |
| Frame | Even dimensions, each 16–1920, at most 2,073,600 pixels |
| Job | Up to 7,200 frames |
| Retained jobs | 32; operator archives/removes completed directories |
| Concurrent frame workers | 1 |
| Disk reserve | 512 MiB before admission, 128 MiB before a frame |
| Frame deadline | 60 seconds |
| Encoder deadline | 120 seconds |
| Deployment memory | systemd `MemoryMax=2G` for the service cgroup |

The API never accepts an executable, shell fragment or output path. Export is limited to the job's generated output file.

## What is measured vs pending

The editor reports CPU time spent preparing the UI/frame, triangle count and allocated mesh-buffer bytes. That value is **not GPU frame time, total RAM, total VRAM, or a 60 fps benchmark**.

The automated end-to-end test renders a short actual sequence, pauses after a completed frame, kills the coordinator, restarts, resumes and validates the MP4 with ffprobe. Long-duration, near-budget, memory-growth, physical-GPU-loss and disk-exhaustion soak tests are still required before a production reliability claim.

No zero-crash guarantee is made. Corrupted manifests fail startup visibly; automatic manifest reconstruction is not implemented. Only validated PNG frames are reused. Keep an external backup of project and job directories.

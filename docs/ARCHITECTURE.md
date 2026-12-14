# Architecture

## Dependency direction

```text
studio-core  ───────→  studio-render
    ↑                       ↑
    └──── studio-editor ────┘   (native or browser/WASM)
    └──── studio-server ────┘   (native server / frame worker)
```

The arrows indicate consumption in the first row and both host applications consume the core and renderer. The core has no browser, filesystem, network or GPU dependency.

### `studio-core`

- Versioned project schema; finite-number, hierarchy, quaternion, ID, mesh and animation validation.
- Indexed triangle geometry, cube/sphere generation, triangular extrusion and seeded terrain.
- Parent/local transforms with a maximum hierarchy depth of 64.
- Piecewise linear position/scale interpolation and quaternion slerp.
- Procedural six-part characters, transform walk cycles and seeded streets.
- A deliberately limited fixed-step gravity helper against a ground plane. It is tested but is not presented as a general rigid-body simulator.
- Bounded undo/redo snapshots and transactional document validation.

A `BTreeMap<u32, Object>` is the initial scene store. A general-purpose ECS would add complexity before a measured component-query bottleneck exists. Geometry is bounded to 2,000 objects and 100,000 triangles. These are admission limits, not demonstrated interactive performance targets.

### `studio-render`

The scene is flattened into triangle vertices with deterministic directional diffuse/emissive shading. Selection coloring is a viewport-only override. The CPU renderer clips in homogeneous coordinates, projects triangles and uses a depth buffer. Triangle picking uses ray/triangle intersection against the same scene geometry.

### `studio-editor`

egui/eframe supplies the Rust UI and platform event adapter. Our wgpu pipeline owns the 3D shader, vertex buffer, offscreen color attachment and depth attachment. egui only displays the resulting texture. It does not supply the 3D scene engine.

GPU buffers grow geometrically and are reused. Targets are recreated only on size changes, and old egui texture registrations are released. Unchanged geometry is not re-uploaded. Camera changes only update a uniform. Animated geometry currently flattens each frame; instancing, skeletal GPU deformation and incremental object updates are future performance work.

The editor works without a server. Remote inspection is polled every two seconds while connected and clean. A local edit suspends remote replacement until explicitly saved; optimistic revisions reject stale saves. This is **not collaborative merge** and is not advertised as WebSocket streaming.

### `studio-server`

- Axum HTTP routes with an explicitly bounded Hyper accept loop.
- Stateless Streamable HTTP MCP request/response transport, bearer token authorization, project scopes, per-principal rate limits, audit records and owner approvals.
- File-backed project storage with atomic writes, fsync and 20 prior revisions.
- A render coordinator on its own thread/runtime, separate from HTTP request execution.
- A single active child process per frame, followed by an external encoder process.

There is no shell tool. Agents cannot provide executable names, filesystem paths, FFmpeg arguments, remote asset URLs or arbitrary host code. Render paths are server-generated IDs under the configured data directory.

## Non-Rust boundaries

| Boundary | Reason |
|---|---|
| Generated wasm-bindgen JS and tiny HTML loader | Browser WASM initialization, DOM/event integration |
| Browser file-download helper | Blob/anchor compatibility; no scene logic |
| WGSL | WebGPU shader language; our own vertex/fragment program |
| FFmpeg executable | MP4/H.264 encoding only; fixed argument list, no shell |
| Python setup/e2e scripts | Developer credential generation and independent integration test harness |
| Playwright/Node | Browser verification only |
| Nginx/systemd templates | TLS termination and OS resource/process supervision |

## Browser host contract

- Target: `wasm32-unknown-unknown`, core module, `wasm-bindgen --target web` ES modules.
- Browser with WebAssembly and WebGPU in a secure context; Chromium CI is the first test host.
- No WASI, filesystem, shell, native process or direct host memory capability in the browser.
- Browser imports are generated web-sys/JS APIs for DOM, GPU, HTTP, storage, clipboard and download.
- No optional Wasm SIMD or browser threads are enabled by this project.
- Rust 1.88's default WebAssembly engine features are required; legacy WebAssembly 1.0-only hosts are not supported.
- Browser time uses `web-time`/egui input time; the portable animation sampler accepts explicit time.

## AI boundary

An external AI agent plans the story and invokes actual scene/animation/render tools. No model key or inference provider is bundled. `create_project_from_prompt` and similar names are not exposed because a real provider-backed workflow is not yet implemented. The API makes no claims of understanding arbitrary natural language.

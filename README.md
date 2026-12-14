# Studio — Rust-native 3D production

An independent 3D editor and agent-controlled production foundation. The scene engine, mesh operations, animation sampler, viewport renderer, CPU frame renderer, editor UI, project storage, render coordinator and MCP server are Rust.

**Status: early engineering release, not the finished production-grade platform described in the brief.** See [the feature/evidence ledger](docs/STATUS.md). No Blender embedding, Three.js, Babylon.js, Roblox runtime, pretend model-provider calls or success-only MCP tools are included.

## What you can do

- Edit a real GPU-rendered scene in a browser or native window.
- Create cubes, spheres, indexed meshes, terrain, streets and reusable six-part block characters.
- Select actual triangles, orbit/pinch the camera, move objects, edit numeric transforms and materials, and undo/redo.
- Create transform keyframes, animate a generated character walking, scrub the timeline and select render cameras.
- Save a versioned project locally, import/export its JSON, and synchronize with a server using revision checks.
- Connect an external MCP agent with project-scoped permissions. Tools mutate the same document the editor displays.
- Render PNG frames with the custom Rust CPU renderer and encode MP4 using FFmpeg. Each frame runs in a fresh process and is saved atomically; paused or interrupted work can resume.

Materials currently use **directional flat shading and emission**, not production PBR. Generated characters use rigid part transform tracks, not skinning or IK. The final renderer is currently CPU-based; the interactive viewport is GPU-based. These distinctions are intentional and visible in the editor.

## Browser / Android

The browser editor is published at [corot2b.github.io/Roblox-studio-for-android-/](https://corot2b.github.io/Roblox-studio-for-android-/) after a successful verification run. Pages deploys the same tested website artifact, without rebuilding the engine during deployment.

The `verification-artifacts` download on a successful [GitHub Actions run](https://github.com/corot2b/Roblox-studio-for-android-/actions/workflows/ci.yml) also contains `dist/`, the deployable website. To host it elsewhere, serve the complete directory over HTTPS and keep the generated `pkg/` directory beside `index.html`.

Use a current WebGPU-capable browser. Android compatibility depends on the browser, GPU and driver; it is not guaranteed for every Android device. Desktop Chrome CI and phone-size layout checks are separate from physical-device qualification.

Browser-only editing runs locally. A server is needed for remote MCP access and checkpointed MP4 production. GitHub Pages hosts static files only and cannot run that server. The repository is public and Pages is enabled; server deployment remains a separate step.

### Controls

| Action | Control |
|---|---|
| Add geometry | Scene → Cube / Sphere / Ground plane |
| Generate assets | Scene → Block character / Terrain / Generate street |
| Orbit | Orbit camera mode, drag viewport |
| Zoom | Mouse wheel or two-finger pinch |
| Select | Tap geometry or its scene row |
| Move | Move axes mode, drag a colored axis (or drag freely in XZ); numeric inspector for precise XYZ |
| Rotate / scale | Inspector numeric controls |
| Animate | Keyframe at playhead; move playhead, change transform, add another key |
| Walk cycle | Select character root → Animate walk |
| Playback | Play/Pause and timeline slider |
| Save backup | Project → Download project (browser) or Copy project JSON |
| Import | Project → paste versioned JSON → Load JSON |
| Connect | Connect AI → server URL, project ID, token → Load server project |
| Push edits | Connect AI → Save to server |
| Render | Save to server → Render → Queue animation |

Side panels resize on desktop; the timeline resizes vertically. Panel buttons collapse regions. Swap side panels changes their dock positions. On small screens, the inspector and scene become movable windows. Arbitrary docking is not implemented.

## Development

Rust is pinned in `rust-toolchain.toml`. This workspace uses Cargo's resolver 3 and a committed lockfile.

```sh
rustup toolchain install 1.88.0 --profile minimal --component rustfmt --component clippy --target wasm32-unknown-unknown
cargo test --locked --workspace
cargo run --locked -p studio-editor
```

On this project's Android development device, run native builds and tests through GitHub CI rather than compiling the workspace on the phone.

### Build the website

```sh
cargo build --locked --release --target wasm32-unknown-unknown -p studio-editor --lib
cargo install wasm-bindgen-cli --locked --version 0.2.100
mkdir -p dist/pkg
cp web/index.html dist/index.html
wasm-bindgen --target web --out-dir dist/pkg target/wasm32-unknown-unknown/release/studio_editor.wasm
python3 -m http.server 8080 --directory dist
```

`wasm-bindgen`'s CLI version must match the locked Rust crate. The hand-written JavaScript only loads WASM and downloads browser files. `package.json` contains Playwright verification tooling, not the application runtime.

### Run the server

Install FFmpeg with the `libx264` encoder for MP4 export. Then:

```sh
cargo build --locked --release -p studio-server
python3 scripts/configure.py https://studio.your-domain.example
target/release/studio-server config.local.json
```

The setup script prints separate **owner**, **agent**, and **viewer** tokens once and stores only SHA-256 hashes. Keep the owner token out of agent configuration. Use the owner token in your editor when performing intentional replacement/deletion.

The server binds only to loopback. Serve it through a TLS reverse proxy for remote access; templates are in `deploy/`. Configure the exact browser origin. The simplest supported deployment serves the website and `/mcp` on the same HTTPS origin. Do not place configuration or project data in `dist/`.

## Documentation

- [Architecture and Rust boundaries](docs/ARCHITECTURE.md)
- [MCP connection and tool contract](docs/MCP.md)
- [Render recovery and operations](docs/RENDERING.md)
- [Project format](docs/PROJECT_FORMAT.md)
- [Feature status and remaining phases](docs/STATUS.md)
- [Verification](docs/VERIFICATION.md)

## License

The repository's existing Apache-2.0 license is retained. Dependency licenses remain their owners'. FFmpeg/libx264 is an external executable with its own distribution and licensing requirements. This product is independent of Roblox Corporation and does not include Roblox assets, services or engine code.

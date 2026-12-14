# Verification

## Required checks

```sh
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked -p studio-server
python3 scripts/e2e.py target/debug/studio-server
cargo build --locked --release --target wasm32-unknown-unknown -p studio-editor --lib
# Package with matching wasm-bindgen CLI, then:
python3 scripts/wasm_budget.py
pnpm install --frozen-lockfile
pnpm exec playwright test
```

Native tests and builds run in GitHub CI. The phone is used for source edits, lockfile resolution and lightweight formatting checks.

### Subsystem tests

- Mesh index/finite-value validation, real extrusion, sphere/cube validity, deterministic terrain.
- Parent transforms, hierarchy cycles, project JSON round-trip, keyframe interpolation, recursive deletion.
- Transaction failure preservation and undo/redo.
- Character tracks and ground-plane gravity.
- Actual CPU-rendered pixels, animated frame differences, triangle ray picking, clipping and frame memory admission.
- Atomic project revisions and render checkpoint reopening.
- HTTP authentication, project isolation, revision conflicts and destructive approval requirements.

### End-to-end production

`scripts/e2e.py` runs the compiled server and calls its real HTTP MCP interface. It creates a character, multiple buildings, ground, animation tracks and a camera, requests a frame sequence, pauses after a real frame exists, terminates the coordinator process, restarts and resumes. It verifies that the original cached frame hash is retained and uses `ffprobe` to assert output dimensions and all 48 video frames. Output is uploaded as a CI artifact.

### Browser packaging

Playwright serves the **packaged** WASM/JS/HTML directory over HTTP. It waits for Rust initialization, checks the exported validation error path, captures screenshots at desktop/tablet/phone sizes and rejects runtime exceptions. This does not by itself prove physical Android support or every canvas UI interaction.

Browser artifact budgets: under 32 MiB raw WASM and 10 MiB gzipped. Actual sizes are printed by CI; these are budgets, not fabricated measurements.

### Design checks

The requested `design-taste-frontend` skill informs neutral surfaces, hierarchy, clear controls and functional visuals. Its marketing-page hero/section/moment rules are not a functional acceptance test for a full-screen canvas editor. Its gate result and browser screenshot review must be reported accurately; an unavailable local Chrome/WebGPU check is not a pass.

### Evidence still required before production claims

Physical Android browser/GPU coverage, full canvas interaction/accessibility checks, independent security review, memory and GPU leak tracking, 7,200-frame soak, corrupt-manifest repair, disk-full injection, concurrent-client stress, encoder failure recovery and GPU device-loss tests. The implementation must not be called production-ready before those checks and the remaining feature phases are complete.

# Verification evidence

Record only observed results. A successful workload is not a production-readiness claim.

## Workload hardening — 2026-12-14

- Source: `d6a0c43` (full SHA available in GitHub run metadata).
- Run: https://github.com/corot2b/Roblox-studio-for-android-/actions/runs/49366506042
- Command: `cargo test --locked --release -p studio-render --test stress -- --ignored --nocapture`.
- Actual output: **2 passed; 0 failed**.
- Deterministic CPU workload: **95,040 triangles, 120 frames at 128×128**, completed in **1.761 seconds** on the GitHub runner.
- Serialization workload: **2,000 objects, 100 parse/validation round trips**, serialized document **462,070 bytes**.
- `/usr/bin/time` reported **658,144 KiB maximum resident set size** for the complete Cargo invocation, including compilation. This is **not** renderer-only RAM or a memory-leak measurement.
- Raw logs are retained in that run's `workload-measurements` artifact.

VERDICT: PASS

## Final published browser revision — 911faff

- Verification: https://github.com/corot2b/Roblox-studio-for-android-/actions/runs/49372327996 — success.
- Deployment: https://github.com/corot2b/Roblox-studio-for-android-/actions/runs/49372754602 — success.
- Native validation includes 21 passing tests; the browser controls, translation drag, animation, GPU-pixel, dark-theme, project restoration and phone-toolbar paint assertions pass.
- The actual 120-frame MCP/video interruption and corrupt-frame repair integration passes again.
- The dark interface is pinned independently of system theme; side panels collapse on phones and short windows; toolbar repaint after resizing is checked explicitly.
- Reviewed the final 390×844 screenshot: all four wrapped toolbar rows paint correctly, the viewport renders geometry, and the timeline remains visible.
- Public HTML, generated JavaScript and WASM returned HTTP 200 and matched the verified artifact by SHA-256.
- No CI or deployment job remains pending for the published engine revision.

VERDICT: PASS

Native/browser/video integration results are recorded separately when their run completes.

## Deployment authorization and configuration — 2026-12-14

The user confirmed the repository is now public. GitHub reports `isPrivate: false`. Pages creation succeeded with HTTPS enforced and the expected project URL. The deployment workflow accepts only artifacts from successful push verification runs on this repository's main branch. The Rust/HTML application source remains unchanged by this deployment configuration update.

## Native and browser packaging evidence

Run `49366275669` on source `d6a0c43` passed **20 native tests** (12 core, 4 renderer, 4 server), built the native server and passed the actual 120-frame MCP/interruption/corrupt-cache-repair/MP4 integration test. Its browser WASM package built successfully: **4,194,688 bytes raw; 1,750,215 bytes gzip**. This run's browser interaction test failed because it attempted to use a gizmo without selecting the object restored by redo. That test sequence and pointer-origin drag locking were corrected in `274e983`.

The next run `49368705300` exposed a CI cache packaging issue: restored wasm-bindgen binaries lacked Cargo installation metadata, so unconditional installation refused to overwrite them. `c98c3a9` checks the installed CLI version before installing and uses `--force` only when needed. It also improves the production-test camera and adds a visible-character pixel assertion; these checks are pending their new run.

## Local design skill gate

The gate was run against the actual packaged website from run `49366275669`. It could not locate Chrome through its browser-discovery mechanism; its consistency and layout browser checks did not execute. Per the skill's error instruction, it was not rerun. No design gate pass is claimed. Rust canvas interaction and rendering are tested separately by the GitHub browser test.

GATE: ERROR — consistency.mjs and check.mjs could not locate Chrome.

## Full native/browser/video verification — source c98c3a9

- Successful run: https://github.com/corot2b/Roblox-studio-for-android-/actions/runs/49369500783
- Native tests, native server build, release browser WASM build and strict Clippy gate all passed.
- Browser interaction test passed: actual canvas create/select/undo/redo, translation-axis dragging, Rust animation sampling, visible GPU object pixels, desktop/tablet/phone viewport captures and local project restoration.
- End-to-end server evidence: 30 permitted MCP tools, 13 scene objects, 120 rendered frames, paused and active interruptions recovered, corrupted cached PNG repaired, original valid frame hash retained.
- Character visibility assertion counted 323 blue actor pixels in the first rendered frame; ffprobe confirmed 320×180 and 120 video frames.
- Packaged browser WASM: 4,195,278 bytes raw.

VERDICT: PASS

## Public deployment — verified c98c3a9 artifact

- Deployment run: https://github.com/corot2b/Roblox-studio-for-android-/actions/runs/49370182555 — success.
- Public URL: https://corot2b.github.io/Roblox-studio-for-android-/
- HTTP checks returned 200 for the HTML, generated JavaScript and WebAssembly; JavaScript and WASM had the correct MIME types.
- SHA-256 comparisons matched all three live files against the successful verification artifact.
- Screenshot review identified the system-theme override and oversized phone panel. Those were corrected in source 228f388, together with explicit linear/sRGB transfer for CPU/GPU output. New verification is required for that update; the deployed c98c3a9 result remains valid for its source.

VERDICT: PASS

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

Native/browser/video integration results are recorded separately when their run completes.

## Deployment authorization and configuration — 2026-12-14

The user confirmed the repository is now public. GitHub reports `isPrivate: false`. Pages creation succeeded with HTTPS enforced and the expected project URL. The deployment workflow accepts only artifacts from successful push verification runs on this repository's main branch. The Rust/HTML application source remains unchanged by this deployment configuration update.

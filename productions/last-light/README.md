# The Last Light

An original 36⅔-second haunted-town short: 1,100 frames at 1080×1920 and 30 fps. Scene geometry and pixels are produced by this repository's Rust engine. The film has eight directed shots, generated English narration, service-supplied word timings, short highlighted captions and an original synthesized sound bed. FFmpeg encodes the video, mixes audio and composites captions.

The cast interprets gamer_kai and ranger from the supplied Roblox Video Instructions character sheet. Every character, prop and building is built as editable studio geometry. The set includes ten dressed shopfronts/houses, a clock-tower town hall, sidewalks, cobbles, lamps, window displays, benches, bins and trees. The final-render profile adds moon shadows, practical lights, procedural brick/stone/wood surfaces, distance fog and bloom. The browser's fast viewport still uses the existing flat preview shader.

## Reproduce

From the repository root:

```sh
python -m pip install edge-tts==7.4.2
python productions/last-light/produce.py voice
cargo test --locked -p studio-core -p studio-render --all-targets
cargo build --locked --release -p studio-render --example last_light
target/release/examples/last_light productions/last-light/voice/timing.json productions/last-light/out stills
target/release/examples/last_light productions/last-light/voice/timing.json productions/last-light/out frames
python productions/last-light/produce.py finish
```

FFmpeg must include H.264, AAC and libass, with DejaVu Sans available. The checked-in line recordings and timing belong to this project; voice regeneration needs the speech service. The GitHub `Render The Last Light` workflow reconstructs uncompressed audio from those line recordings and renders in two bounded processes. It does not call a speech provider.

Each PNG is atomically committed and decoded before reuse. A checkpoint records the timing and renderer/scene source; changed input requires a fresh output folder. Optional positional arguments after `frames` are worker index, worker count (1–16), and a frame limit for recovery checks. Workers must use distinct indices with the same worker count. Frame rendering is Rust-only, with bounded per-frame memory. This production path has no pause API; stopping and restarting reuses completed valid frames.

Delivery files are under `productions/last-light/out`: `the-last-light-1080x1920.mp4`, `cover.png`, `stills/`, editable scene snapshots in `projects/`, and `evidence.json`. `finish` checks final dimensions, actual decoded frame count, audio presence/duration and a complete FFmpeg decode before writing evidence. Visual and listening review are separate from those automated checks.

Current visual limits: procedural geometry, flat face shading, one directional shadow map and approximate point lighting. This is an engine-produced stylized film; skeletal skinning, ray tracing, physically based reflections and cloth/hair simulation remain outside this implementation.

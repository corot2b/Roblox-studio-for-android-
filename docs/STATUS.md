# Feature and evidence ledger

This repository is an **initial Rust engineering implementation**, not completion of all eleven requested phases. A feature is only verified when the corresponding check passes on the committed source. GitHub Actions is the authoritative build record; do not infer a pass from this table's implementation column.

Published engine revision `911faff` passed [native, browser and video-recovery verification](https://github.com/corot2b/Roblox-studio-for-android-/actions/runs/49372327996) and [Pages deployment](https://github.com/corot2b/Roblox-studio-for-android-/actions/runs/49372754602). The live website files match that tested artifact. This verifies the initial implemented scope; the remaining capabilities below are still open.

| Requested phase | Implemented scope | Verification target | Remaining scope |
|---|---|---|---|
| 1. Foundation | Four-crate Rust workspace, strict versioned project model, bounded transactions | Native unit tests; locked native/WASM builds | Packaging/MSRV matrix beyond first hosts |
| 2. Custom engine | wgpu depth-tested viewport; Rust clipped/z-buffered CPU renderer; real triangle selection | Pixel tests; packaged browser smoke | PBR, shadows, reflection, HDR, particles, GPU final rendering |
| 3. Editor | Hierarchy, numeric transforms, translation-axis gizmos, depth-tested grid, XZ drag/snap, selection, resizable/collapsible panels, undo/redo | Browser UI checks and screenshots | Rotation/scale gizmos, arbitrary docking, mesh component selection, keyboard/accessibility coverage |
| 4. Assets | Indexed mesh creation/replacement/extrusion, colors/emission, seeded terrain/buildings | Geometry/serialization tests | glTF, textures, asset library, bevel/topology toolkit, async imports |
| 5. Animation | Transform tracks, quaternion interpolation, timeline, key markers, rigid-part character walk | Sampling and character tests | Skinning, joint-pivot rigging, IK/FK, curves, graph editor, blends, retiming |
| 6. Rendering/recovery | Isolated CPU frame workers, PNG checkpoints, pause/resume/cancel, watchdogs, disk reserve, FFmpeg MP4 | Actual interrupted-render/export integration | GPU recovery, progressive/path-traced rendering, distributed queue, deeper memory instrumentation |
| 7. MCP | Authenticated stateless HTTP tools, project permissions, revision conflicts, owner approval, audit | HTTP integration and permission tests | SSE progress, OAuth discovery, persistent session UX, collaborative WebSocket updates |
| 8. AI production | Actual scene/character/animation tools composable by an external agent | E2E tool-driven sequence | Provider-backed prompt planning, story generation, storyboard orchestration, visual correction |
| 9. Video workflow | Character → geometry → tracks → camera → checkpointed frames → MP4 | ffprobe frame/dimension verification; 120-frame test | Shot system, audio/SFX/music, captions, nonlinear timeline, full prompt-to-video workflow |
| 10. UI/performance | Rust dark editor, bounded resource reuse, geometry upload caching, mobile windows | Desktop/phone-size browser checks | Measured large-scene interactivity, LOD, instancing, culling, native touch/accessibility qualification |
| 11. Hardening | Negative validation tests, 2,000-object admission test, recovery integration, transport/resource limits | CI | Long-duration soak, leak/GPU stress, penetration review, production operations qualification |

## Capability disclosure

- Advertised MCP tools perform their documented operations. Missing advanced features are not exposed as fake tools.
- `generate_environment` is a seeded block-building generator, not a text-to-world model.
- `create_character_rig` creates rigid hierarchical body parts; `animate_character` writes real transform keyframes. It does not implement skeletal skinning or IK.
- Frame export is a real CPU renderer but is not yet a professional cinematic renderer.
- The current gravity helper supports only a ground plane and is not a full collision/constraint solver.
- The initial UI uses translation gizmos, numeric transform editing and XZ dragging. Rotation and scale are numeric; full production transform gizmos are not claimed.
- The repository is public and GitHub Pages is enabled. Website deployment consumes a successful verification artifact. Remote MCP/render service hosting remains separate from the static website.

## Next development gates

1. Finish the initial native/browser/recovery evidence and fix observed failures.
2. Add GPU final-frame readback and validate pixel parity, device loss and resource disposal.
3. Add material/texture pipeline and shadow mapping, with reference image tests.
4. Implement asset import and skeletal animation/IK against real fixture assets.
5. Build shot/audio/timeline production and provider-backed prompt orchestration.
6. Run budget-edge, multi-agent, long-duration, physical-Android and memory/GPU soak tests before a production release.

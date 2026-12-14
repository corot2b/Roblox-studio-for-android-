Software: independent Rust-native 3D production studio for browsers and native hosts.

Supersedes the initial JS editor plan at the user's explicit request. Only agent-created scaffolding is removed. Preserve the existing Apache license.

Decision: four crates, core → render → editor/server. Custom indexed mesh scene, hierarchy, animation sampling, procedural generators and validation are platform independent Rust. wgpu is a GPU abstraction, egui is the Rust tooling UI; neither supplies a scene engine. CPU triangle rasterization provides a deterministic final-render fallback. FFmpeg is an isolated optional video-encoding executable, never an engine.

Engineering order: typed model and invariants; geometry and animation tests; GPU and CPU renderer; editor; persisted jobs and frame child processes; HTTP MCP with capability-scoped tokens; end-to-end recovery/export checks. Native compilation and browser packaging run on GitHub CI, not the phone.

UI: one full-screen working creative tool with charcoal panels, neutral borders, clear type, amber selection and restrained controls. Resizable hierarchy/inspector/timeline, mobile panel toggles. No marketing hero or simulated viewport. Apply the requested frontend skill's typography, spacing, functional visuals and motion discipline; report marketing-only gate incompatibilities rather than pretending a landing-page validator verifies a 3D application.

Release status is tracked in docs/STATUS.md. A usable foundation is not the complete production-grade platform: advanced PBR/shadows, skeletal IK, glTF, full asset processing, audio and autonomous model-provider orchestration require further phases and must not appear as working tools.

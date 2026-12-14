# The Last Light

Original haunted-town short. The user selected our Rust renderer and a haunted-town story; this is authorization to complete all scenes. Output: 1080×1920, 30 fps, H.264 MP4 with narration, score, effects and captions.

Want: Kai wants to get home before the street goes dark. Obstacle: the failing lamps and the rumored ghost. Visible device: the repeated brass streetlamp and its warm bulb. Reversal: the ghost is repairing the lamps, rather than extinguishing them.

Cast: gamer_kai from character1.png (blue hoodie, dark trousers, black layered hair); ranger from the same sheet adapted to the old lamplighter role (green workwear, cap, gray hair, work boots). Narration only: characters' mouths stay still. Faces change through brows, eye direction and expression geometry.

All 3D geometry, animation, camera projection, lighting, shadows and frame rendering must run in studio-core/studio-render. FFmpeg only encodes/composites text and audio. No Three.js, Blender or generated-video substitute.

| Beat | Shot and readable action | Continuity check |
|---|---|---|
| 1 | High gliding establishing view: connected street, gabled houses, cafe, bakery, warm windows, lamps | Same street layout throughout |
| 2 | Eye-level medium of Kai: concerned eyes and brows, backpack, lamp behind him flickers | Keep hoodie, hair and scale |
| 3 | Low three-quarter tracking: Kai turns back as the nearest lamp dims | Feet meet sidewalk, stop before turn |
| 4 | Slow follow through the street toward one remaining warm lamp | No teleporting between spaces |
| 5 | Medium reveal: lamplighter beside the lamp, tiny bird in a cupped hand, Kai listening | Hands, bird and faces unobscured |
| 6 | Insert of gloved hand, brass fitting and wrench; warm light returns, cut to Kai's relieved face | Contact precedes illumination |
| 7 | Low insert: work boots hover visibly above paving, no fake ground contact | Hold the gap long enough to read |
| 8 | Warm wide and reaction: restored lamps, bird on lamp finial, Kai smiles | Same props and wardrobe; no lip-sync |

Reference study: read the pack's existing timestamped notes for all four linked videos. Their playback has not been independently inspected in this session. Apply the documented establishing geography, recurring physical clue, face reaction and final reveal principles without claiming new playback observations. Review the provided cast and visual sheets and actual Rust-rendered frames.

Engineering decision: add an opt-in cinematic profile to the existing CPU renderer, with moon shadow mapping, local practical lights, distance fog, surface patterns and bloom. Existing projects keep their existing rendering path. Add a Rust production example that writes editable project files and independently checkpointed frames; use actual generated voice timings to set shot boundaries.

Required evidence: core/render tests, reference-frame review, render checkpoint/restart check, final ffprobe and complete decode; production workflow artifacts; source commit/run IDs. A finished film cannot be claimed until the MP4 exists and has been inspected.

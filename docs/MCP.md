# MCP and remote agents

## Transport

Endpoint: `https://<your deployment>/mcp`.

Use Streamable HTTP with `Authorization: Bearer <agent token>`. The server negotiates MCP `2025-03-26` and returns JSON responses. It is stateless at the MCP transport layer: no session header is issued, and GET/SSE is not offered. Multiple clients can connect using separately configured principals. Project revisions serialize competing edits.

Supported protocol methods: `initialize`, `ping`, `tools/list`, `tools/call`; notifications receive HTTP 202. Unsupported methods and tools fail explicitly. Tool execution errors use MCP `isError: true`.

Example client configuration (adapt property names to your MCP client):

```json
{
  "mcpServers": {
    "studio": {
      "url": "https://studio.your-domain.example/mcp",
      "headers": {"Authorization": "Bearer <your agent token>"}
    }
  }
}
```

## Mutation contract

1. Call `inspect_scene` with `project_id`.
2. Pass its `revision` as `expected_revision` to every edit.
3. Use the returned new revision for the next edit.
4. On a conflict, inspect again and decide how to apply your change. Do not blindly retry a mutation with a new revision.

Every successful mutation validates and persists the entire project before acknowledging it. A lost HTTP response can have an unknown outcome; inspect the revision and scene rather than replaying the operation.

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "create_object",
    "arguments": {
      "project_id": "main",
      "expected_revision": 0,
      "name": "Platform",
      "geometry": {"kind": "cube"},
      "transform": {"position": [0, 0, 0], "scale": [8, 0.5, 8]}
    }
  }
}
```

Discover the current schemas with `tools/list`. Unknown arguments are rejected. Nested objects are deserialized into strict Rust types and validated. Quaternion arrays use `[x,y,z,w]` and must be normalized; omitted transform members use identity defaults.

## Implemented tools

| Family | Tools |
|---|---|
| Inspection | `inspect_scene`, `get_scene_hierarchy` |
| Objects | `create_object`, `transform_object`, `duplicate_object`, `request_delete_object`, `delete_object` |
| Mesh / appearance | `edit_mesh`, `extrude_geometry`, `assign_material`, `set_lighting` |
| Procedural assets | `generate_terrain`, `generate_environment`, `create_character_rig` |
| Animation | `create_keyframe`, `animate_character`, `set_animation_duration` |
| Cameras | `set_view_camera`, `set_active_camera` (create cameras with `create_object`) |
| Projects | `replace_project`, `save_project`, `list_project_versions`, `restore_project_version` |
| Production | `render_frame`, `render_animation`, `inspect_render`, `get_render_progress`, `pause_render`, `resume_render`, `cancel_render`, `export_video` |

`render_animation` queues work and returns a job ID. It does not report the video as complete. `export_video` returns an authenticated download path only when an MP4 exists. Progress is queried explicitly; MCP progress notifications are not implemented.

## Permissions and approvals

Each principal has a token hash, allowed project IDs, and explicit `read`, `edit`, `render`, and/or `approve` permissions. `tools/list` only advertises allowed tools. Rate limit: 180 authenticated requests per principal per minute. Rotate a token by replacing its hash and restarting the server.

An agent deletion requires:

1. Agent calls `request_delete_object`.
2. Human reviews the project, object ID and revision.
3. Human uses a separate owner token to `POST /api/approvals/<approval-id>`.
4. Agent calls `delete_object` with that ID and the unchanged project revision.

Approvals are single-use, bound to a project/object/revision and limited to 128 pending entries. Restart clears pending approvals. `replace_project` cannot remove existing object IDs with an agent token. Version restoration is owner-only. Do not give an `approve` token to an AI agent.

## Practical production sequence

Use `create_character_rig` and retain its object ID. Generate terrain/buildings, add props with explicit transforms, assign colors, create a camera, and keyframe the character root, limbs and camera. Queue a short preview first. Inspect its real PNG/MP4 output, revise, then queue final frames. Consistency comes from reusing the same scene objects and tracks, not regenerating an actor for every shot.

This release does not yet provide shot sequencing, audio generation, arbitrary prompt-to-scene inference, skeletal IK, external asset loading or automatic visual critique. Agents must not treat these as implemented capabilities.

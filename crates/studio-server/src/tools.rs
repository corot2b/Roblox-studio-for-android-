use crate::{AppState, Approval, Principal, storage};
use glam::Vec3;
use serde_json::{Value, json};
use studio_core::{Geometry, Material, Project, Transform, ViewCamera, geometry, workflow};

fn catalog() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    Value,
    Vec<&'static str>,
)> {
    vec![
        (
            "inspect_scene",
            "read",
            "Read the complete validated project and current revision.",
            json!({}),
            vec![],
        ),
        (
            "get_scene_hierarchy",
            "read",
            "Read object IDs, parents, names and geometry.",
            json!({}),
            vec![],
        ),
        (
            "create_object",
            "edit",
            "Create an actual cube, sphere, mesh, group or camera.",
            json!({"name":{"type":"string","maxLength":160},"geometry":{"type":"object"},"transform":{"type":"object"},"parent":{"type":"integer"}}),
            vec!["name", "geometry"],
        ),
        (
            "transform_object",
            "edit",
            "Set an object's local position, normalized quaternion and positive scale.",
            json!({"object_id":{"type":"integer"},"transform":{"type":"object"}}),
            vec!["object_id", "transform"],
        ),
        (
            "duplicate_object",
            "edit",
            "Duplicate one object; children are not duplicated.",
            json!({"object_id":{"type":"integer"}}),
            vec!["object_id"],
        ),
        (
            "request_delete_object",
            "read",
            "Request a single-use human approval bound to object and revision.",
            json!({"object_id":{"type":"integer"}}),
            vec!["object_id"],
        ),
        (
            "delete_object",
            "edit",
            "Delete an object and descendants after separate owner approval.",
            json!({"object_id":{"type":"integer"},"approval_id":{"type":"string"}}),
            vec!["object_id", "approval_id"],
        ),
        (
            "assign_material",
            "edit",
            "Set flat-shaded RGB color and emission, each 0–1.",
            json!({"object_id":{"type":"integer"},"material":{"type":"object"}}),
            vec!["object_id", "material"],
        ),
        (
            "edit_mesh",
            "edit",
            "Replace an object's indexed triangle mesh after validation.",
            json!({"object_id":{"type":"integer"},"mesh":{"type":"object"}}),
            vec!["object_id", "mesh"],
        ),
        (
            "extrude_geometry",
            "edit",
            "Extrude one triangle face and create side-wall triangles.",
            json!({"object_id":{"type":"integer"},"face":{"type":"integer","minimum":0},"distance":{"type":"number"}}),
            vec!["object_id", "face", "distance"],
        ),
        (
            "generate_terrain",
            "edit",
            "Create deterministic indexed terrain from size, height and seed.",
            json!({"size":{"type":"integer","minimum":2,"maximum":64},"seed":{"type":"integer","minimum":0},"height":{"type":"number","minimum":0,"maximum":30}}),
            vec!["size", "seed", "height"],
        ),
        (
            "generate_environment",
            "edit",
            "Generate a seeded street of block buildings (not an AI prompt model).",
            json!({"count":{"type":"integer","minimum":1,"maximum":40},"seed":{"type":"integer","minimum":0}}),
            vec!["count", "seed"],
        ),
        (
            "create_character_rig",
            "edit",
            "Create a consistent six-part block character under a root group.",
            json!({"name":{"type":"string"},"position":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},"color":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}}),
            vec!["name", "position", "color"],
        ),
        (
            "animate_character",
            "edit",
            "Create actual transform tracks for a generated character walk cycle.",
            json!({"object_id":{"type":"integer"},"seconds":{"type":"number"},"distance":{"type":"number"}}),
            vec!["object_id", "seconds", "distance"],
        ),
        (
            "create_keyframe",
            "edit",
            "Insert or replace a transform keyframe; quaternion rotation interpolates with slerp.",
            json!({"object_id":{"type":"integer"},"time":{"type":"number"},"transform":{"type":"object"}}),
            vec!["object_id", "time", "transform"],
        ),
        (
            "set_animation_duration",
            "edit",
            "Set duration and fps; rejects keys beyond the new duration.",
            json!({"duration":{"type":"number"},"fps":{"type":"integer"}}),
            vec!["duration", "fps"],
        ),
        (
            "set_view_camera",
            "edit",
            "Set render eye, target, projection and fov.",
            json!({"camera":{"type":"object"}}),
            vec!["camera"],
        ),
        (
            "set_active_camera",
            "edit",
            "Select an existing camera object, or null to use the view camera.",
            json!({"object_id":{"type":["integer","null"]}}),
            vec!["object_id"],
        ),
        (
            "set_lighting",
            "edit",
            "Set the directional light vector used by both renderers.",
            json!({"direction":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}}),
            vec!["direction"],
        ),
        (
            "replace_project",
            "edit",
            "Validate and save a full project, with optimistic revision checking. Removing existing objects also requires owner permission.",
            json!({"project":{"type":"object"}}),
            vec!["project"],
        ),
        (
            "save_project",
            "read",
            "Return the latest durable project revision; every successful mutation is already saved.",
            json!({}),
            vec![],
        ),
        (
            "list_project_versions",
            "read",
            "List the last 20 saved revisions.",
            json!({}),
            vec![],
        ),
        (
            "restore_project_version",
            "approve",
            "Restore a saved revision as a new revision; owner-only destructive operation.",
            json!({"version":{"type":"integer"}}),
            vec!["version"],
        ),
        (
            "render_animation",
            "render",
            "Queue real CPU triangle frames and FFmpeg MP4 encoding with checkpoints. Returns a job ID, not a completed render.",
            json!({"settings":{"type":"object"}}),
            vec!["settings"],
        ),
        (
            "render_frame",
            "render",
            "Queue one actual rendered frame and one-frame video.",
            json!({"settings":{"type":"object"}}),
            vec!["settings"],
        ),
        (
            "get_render_progress",
            "read",
            "Read persisted job state and completed frame count.",
            json!({"job_id":{"type":"string"}}),
            vec!["job_id"],
        ),
        (
            "pause_render",
            "render",
            "Pause the job; terminate the current child and keep completed frames.",
            json!({"job_id":{"type":"string"}}),
            vec!["job_id"],
        ),
        (
            "resume_render",
            "render",
            "Resume a paused, failed or cancelled job, validating cached frames.",
            json!({"job_id":{"type":"string"}}),
            vec!["job_id"],
        ),
        (
            "cancel_render",
            "render",
            "Cancel a job and retain its completed frames.",
            json!({"job_id":{"type":"string"}}),
            vec!["job_id"],
        ),
        (
            "export_video",
            "read",
            "Return an authenticated download path only after encoding completed.",
            json!({"job_id":{"type":"string"}}),
            vec!["job_id"],
        ),
        (
            "inspect_render",
            "read",
            "Read dimensions and an authenticated image path for an actual completed PNG frame. Does not pretend to perform AI visual critique.",
            json!({"job_id":{"type":"string"},"frame":{"type":"integer","minimum":0}}),
            vec!["job_id", "frame"],
        ),
    ]
}
fn mutates(name: &str) -> bool {
    matches!(
        name,
        "create_object"
            | "transform_object"
            | "duplicate_object"
            | "delete_object"
            | "assign_material"
            | "edit_mesh"
            | "extrude_geometry"
            | "generate_terrain"
            | "generate_environment"
            | "create_character_rig"
            | "animate_character"
            | "create_keyframe"
            | "set_animation_duration"
            | "set_view_camera"
            | "set_active_camera"
            | "set_lighting"
            | "replace_project"
            | "restore_project_version"
    )
}
pub fn definitions(principal: &Principal) -> Vec<Value> {
    catalog().into_iter().filter(|(_,permission,_,_,_)|principal.allows(permission)).map(|(name,_,description,mut properties,mut required)|{
    properties["project_id"]=json!({"type":"string","description":"One of the projects granted to this token"});required.push("project_id");
    if mutates(name){properties["expected_revision"]=json!({"type":"integer","minimum":0});required.push("expected_revision");}
    json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}})
}).collect()
}
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}
fn uint(v: &Value, key: &str) -> Result<u32, String> {
    v.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| format!("{key} must be a nonnegative u32"))
}
fn float(v: &Value, key: &str) -> Result<f32, String> {
    let number = v
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("{key} must be a number"))? as f32;
    if !number.is_finite() {
        Err(format!("{key} must be finite"))
    } else {
        Ok(number)
    }
}
fn decode<T: serde::de::DeserializeOwned>(v: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(
        v.get(key)
            .cloned()
            .ok_or_else(|| format!("missing {key}"))?,
    )
    .map_err(|e| e.to_string())
}

pub fn execute(state: &AppState, principal: &Principal, params: &Value) -> Result<Value, String> {
    let name = text(params, "name")?;
    let args = params.get("arguments").ok_or("arguments required")?;
    let definition = definitions(principal)
        .into_iter()
        .find(|d| d["name"] == name)
        .ok_or("unknown tool or permission denied")?;
    let schema = &definition["inputSchema"];
    let fields = args.as_object().ok_or("arguments must be an object")?;
    for key in fields.keys() {
        if schema["properties"].get(key).is_none() {
            return Err(format!("unknown argument {key}"));
        }
    }
    for key in schema["required"].as_array().unwrap() {
        if args.get(key.as_str().unwrap()).is_none() {
            return Err(format!("missing argument {key}"));
        }
    }
    let project_id = text(args, "project_id")?;
    if !principal.projects.iter().any(|id| id == project_id) {
        return Err("project permission denied".into());
    }
    storage::safe_id(project_id)?;
    let _guard = state.mutation.lock().map_err(|_| "project lock poisoned")?;
    // Reserve an audit record before effects, so an unwritable audit sink fails closed.
    state
        .store
        .audit(&principal.name, project_id, name, false)?;
    let result = execute_locked(state, principal, name, args, project_id);
    state
        .store
        .audit(&principal.name, project_id, name, result.is_ok())?;
    result
}
fn execute_locked(
    state: &AppState,
    principal: &Principal,
    name: &str,
    args: &Value,
    project_id: &str,
) -> Result<Value, String> {
    let mut project = state.store.load(project_id)?;
    if mutates(name)
        && args.get("expected_revision").and_then(Value::as_u64) != Some(project.revision)
    {
        return Err(format!(
            "revision conflict: current revision {}. Inspect and retry deliberately.",
            project.revision
        ));
    }
    let current_revision = project.revision;
    let mut output = json!({});
    match name {
        "inspect_scene" => return serde_json::to_value(project).map_err(|e| e.to_string()),
        "get_scene_hierarchy" => {
            return Ok(
                json!({"revision":project.revision,"objects":project.objects.values().map(|o|json!({"id":o.id,"name":o.name,"parent":o.parent,"geometry":o.geometry})).collect::<Vec<_>>()}),
            );
        }
        "save_project" => return Ok(json!({"revision":project.revision,"durable":true})),
        "list_project_versions" => {
            return Ok(json!({"versions":state.store.versions(project_id)?}));
        }
        "restore_project_version" => {
            let version = args["version"].as_u64().ok_or("version must be u64")?;
            let path = state
                .store
                .project_path(project_id)?
                .parent()
                .unwrap()
                .join("history")
                .join(format!("{version:020}.json"));
            project = storage::read_json(&path, 8 * 1024 * 1024)?;
        }
        "request_delete_object" => {
            let object = uint(args, "object_id")?;
            if !project.objects.contains_key(&object) {
                return Err("object not found".into());
            }
            let mut approvals = state
                .approvals
                .lock()
                .map_err(|_| "approval lock poisoned")?;
            if approvals.len() >= 128 {
                return Err("approval queue full".into());
            }
            let id = uuid::Uuid::new_v4().to_string();
            let approval = Approval {
                id: id.clone(),
                project: project_id.into(),
                object,
                revision: project.revision,
                approved: false,
            };
            approvals.insert(id, approval.clone());
            return Ok(
                json!({"approval":approval,"next":"Human owner must POST /api/approvals/{id} using a separate approve-capable token; then call delete_object."}),
            );
        }
        "delete_object" => {
            let id = uint(args, "object_id")?;
            let approval_id = text(args, "approval_id")?;
            let mut approvals = state
                .approvals
                .lock()
                .map_err(|_| "approval lock poisoned")?;
            let approval = approvals.get(approval_id).ok_or("approval not found")?;
            if !approval.approved
                || approval.project != project_id
                || approval.object != id
                || approval.revision != project.revision
            {
                return Err("owner approval is absent or stale".into());
            }
            project.remove(id).map_err(|e| e.to_string())?;
            approvals.remove(approval_id);
        }
        "create_object" => {
            let geometry: Geometry = decode(args, "geometry")?;
            let id = project
                .create(text(args, "name")?, geometry)
                .map_err(|e| e.to_string())?;
            let object = project.objects.get_mut(&id).unwrap();
            if args.get("transform").is_some() {
                object.transform = decode(args, "transform")?;
            }
            if args.get("parent").is_some() {
                object.parent = Some(uint(args, "parent")?);
            }
            output = json!({"object_id":id});
        }
        "duplicate_object" => {
            output = json!({"object_id":project.duplicate(uint(args,"object_id")?).map_err(|e|e.to_string())?});
        }
        "transform_object" => {
            project
                .objects
                .get_mut(&uint(args, "object_id")?)
                .ok_or("object not found")?
                .transform = decode::<Transform>(args, "transform")?;
        }
        "assign_material" => {
            project
                .objects
                .get_mut(&uint(args, "object_id")?)
                .ok_or("object not found")?
                .material = decode::<Material>(args, "material")?;
        }
        "edit_mesh" => {
            project
                .objects
                .get_mut(&uint(args, "object_id")?)
                .ok_or("object not found")?
                .geometry = Geometry::Mesh {
                mesh: decode(args, "mesh")?,
            };
        }
        "extrude_geometry" => {
            let object = project
                .objects
                .get_mut(&uint(args, "object_id")?)
                .ok_or("object not found")?;
            let mut mesh = object.geometry.mesh().ok_or("object has no mesh")?;
            mesh.extrude(uint(args, "face")? as usize, float(args, "distance")?)
                .map_err(|e| e.to_string())?;
            object.geometry = Geometry::Mesh { mesh };
        }
        "generate_terrain" => {
            let mesh = geometry::terrain(
                uint(args, "size")?,
                uint(args, "seed")?,
                float(args, "height")?,
            )
            .map_err(|e| e.to_string())?;
            let id = project
                .create("Terrain", Geometry::Mesh { mesh })
                .map_err(|e| e.to_string())?;
            project.objects.get_mut(&id).unwrap().material.color = [0.28, 0.39, 0.26];
            output = json!({"object_id":id});
        }
        "generate_environment" => {
            output = json!({"object_ids":workflow::town(&mut project,uint(args,"count")?,uint(args,"seed")?).map_err(|e|e.to_string())?});
        }
        "create_character_rig" => {
            output = json!({"object_id":workflow::character(&mut project,text(args,"name")?,decode::<Vec3>(args,"position")?,decode(args,"color")?).map_err(|e|e.to_string())?});
        }
        "animate_character" => workflow::animate_character(
            &mut project,
            uint(args, "object_id")?,
            float(args, "seconds")?,
            float(args, "distance")?,
        )
        .map_err(|e| e.to_string())?,
        "create_keyframe" => project
            .keyframe(
                uint(args, "object_id")?,
                float(args, "time")?,
                decode(args, "transform")?,
            )
            .map_err(|e| e.to_string())?,
        "set_animation_duration" => {
            project.duration = float(args, "duration")?;
            project.fps = uint(args, "fps")?;
        }
        "set_view_camera" => {
            project.camera = decode::<ViewCamera>(args, "camera")?;
            project.active_camera = None;
        }
        "set_active_camera" => {
            project.active_camera = if args["object_id"].is_null() {
                None
            } else {
                Some(uint(args, "object_id")?)
            };
        }
        "set_lighting" => project.light_direction = decode(args, "direction")?,
        "replace_project" => {
            let next: Project = decode(args, "project")?;
            if !principal.allows("approve")
                && project
                    .objects
                    .keys()
                    .any(|id| !next.objects.contains_key(id))
            {
                return Err(
                    "removing objects through project replacement requires owner permission".into(),
                );
            }
            project = next;
        }
        "render_frame" | "render_animation" => {
            let settings: studio_render::RenderSettings = decode(args, "settings")?;
            if name == "render_frame" && settings.start_frame != settings.end_frame {
                return Err("render_frame requires start_frame == end_frame".into());
            }
            return Ok(json!({"job":state.queue.enqueue(project_id,&project,settings)?}));
        }
        "get_render_progress" => {
            return Ok(json!({"job":state.queue.get(text(args,"job_id")?,project_id)?}));
        }
        "pause_render" | "resume_render" | "cancel_render" => {
            return Ok(json!({"job":state.queue.control(text(args,"job_id")?,project_id,name)?}));
        }
        "inspect_render" => {
            let job = state.queue.get(text(args, "job_id")?, project_id)?;
            let frame = uint(args, "frame")?;
            if frame < job.settings.start_frame || frame > job.settings.end_frame {
                return Err("frame outside job range".into());
            }
            let path = state
                .queue
                .root
                .join(&job.id)
                .join(format!("frame-{frame:06}.png"));
            let metadata = std::fs::metadata(&path).map_err(|_| "frame is not available yet")?;
            let (width, height) = image::image_dimensions(&path).map_err(|e| e.to_string())?;
            return Ok(
                json!({"width":width,"height":height,"bytes":metadata.len(),"frame":frame,"path":format!("/api/projects/{project_id}/jobs/{}/frames/{frame}",job.id)}),
            );
        }
        "export_video" => {
            let job = state.queue.get(text(args, "job_id")?, project_id)?;
            if !job.video {
                return Err("video is not encoded yet; inspect render progress".into());
            }
            return Ok(json!({"path":format!("/api/projects/{project_id}/jobs/{}/video",job.id)}));
        }
        _ => return Err("tool not implemented".into()),
    }
    project.revision = current_revision
        .checked_add(1)
        .ok_or("revision exhausted")?;
    project.validate().map_err(|e| e.to_string())?;
    state.store.save(project_id, &project)?;
    output["revision"] = json!(project.revision);
    Ok(output)
}

#![forbid(unsafe_code)]
mod gpu;
use eframe::egui::{self, Color32, Pos2, RichText, Stroke, Vec2};
use glam::{Quat, Vec3};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use studio_core::{Geometry, History, Project, geometry, workflow};

type Inbox = Arc<Mutex<Vec<(String, std::result::Result<Value, String>)>>>;
pub struct Editor {
    project: Project,
    history: History,
    selected: Option<u32>,
    gpu: Option<gpu::GpuViewport>,
    uploaded: (u64, u32, Option<u32>),
    time: f32,
    playing: bool,
    orbit: bool,
    snap: f32,
    left: bool,
    right: bool,
    timeline: bool,
    json_open: bool,
    connection_open: bool,
    render_open: bool,
    json_text: String,
    status: String,
    delete_pending: Option<u32>,
    dirty: bool,
    endpoint: String,
    token: String,
    remote_project: String,
    remote_revision: Option<u64>,
    connected: bool,
    inflight: bool,
    last_poll: f64,
    inbox: Inbox,
    job: Option<String>,
    job_status: String,
    settings: studio_render::RenderSettings,
    last_frame_ms: f32,
    triangles: usize,
    swap_panels: bool,
    drag_before: Option<Project>,
    control_regions: std::collections::BTreeMap<String, [f32; 4]>,
    context: egui::Context,
    grid: bool,
    drag_axis: Option<Vec3>,
    was_mobile: bool,
    was_compact: bool,
    last_screen_size: Vec2,
}
impl Editor {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(29, 31, 35);
        style.visuals.window_fill = Color32::from_rgb(33, 35, 39);
        style.visuals.extreme_bg_color = Color32::from_rgb(21, 23, 26);
        style.visuals.selection.bg_fill = Color32::from_rgb(97, 71, 34);
        style.visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(242, 180, 84));
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(42, 44, 49);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(58, 61, 67);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(80, 66, 43);
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 8.0);
        style.spacing.interact_size = Vec2::new(44.0, 40.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        cc.egui_ctx.set_style(style);
        let saved: Option<Project> = cc
            .storage
            .and_then(|s| eframe::get_value(s, "studio-project-v1"));
        let (project, status) = match saved {
            Some(p) if p.validate().is_ok() => (p, "Restored local project".into()),
            Some(_) => (
                Project::default(),
                "Saved project failed validation. Original storage is retained until you edit."
                    .into(),
            ),
            None => (
                Project::default(),
                "Local workspace · add an object to begin".into(),
            ),
        };
        let gpu = cc
            .wgpu_render_state
            .as_ref()
            .map(|state| gpu::GpuViewport::new(state.clone()));
        Self {
            project,
            history: History::new(),
            selected: None,
            gpu,
            uploaded: (u64::MAX, 0, None),
            time: 0.0,
            playing: false,
            orbit: true,
            snap: 0.5,
            left: true,
            right: true,
            timeline: true,
            json_open: false,
            connection_open: false,
            render_open: false,
            json_text: String::new(),
            status,
            delete_pending: None,
            dirty: false,
            endpoint: String::new(),
            token: String::new(),
            remote_project: "main".into(),
            remote_revision: None,
            connected: false,
            inflight: false,
            last_poll: 0.0,
            inbox: Arc::new(Mutex::new(Vec::new())),
            job: None,
            job_status: "No render queued".into(),
            settings: Default::default(),
            last_frame_ms: 0.0,
            triangles: 0,
            swap_panels: false,
            drag_before: None,
            control_regions: Default::default(),
            context: cc.egui_ctx.clone(),
            grid: true,
            drag_axis: None,
            was_mobile: false,
            was_compact: false,
            last_screen_size: Vec2::ZERO,
        }
    }
    fn commit(&mut self, next: Project) {
        match self.history.commit(&mut self.project, next) {
            Ok(()) => {
                self.dirty = true;
                self.uploaded.0 = u64::MAX;
                self.context.request_repaint();
                self.status = "Local changes · autosave runs every 5 seconds".into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn control(&mut self, ui: &mut egui::Ui, label: &str) -> bool {
        let response = ui.button(label);
        let r = response.rect;
        self.control_regions
            .insert(label.into(), [r.min.x, r.min.y, r.max.x, r.max.y]);
        response.clicked()
    }
    fn operation(&mut self, action: impl FnOnce(&mut Project) -> studio_core::Result<Option<u32>>) {
        let mut next = self.project.clone();
        match action(&mut next) {
            Ok(id) => {
                self.commit(next);
                if let Some(id) = id {
                    self.selected = Some(id);
                }
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn request(&mut self, ctx: &egui::Context, name: &str, mut args: Value) {
        if self.inflight {
            return;
        }
        let base = self.endpoint.trim_end_matches('/');
        if !base.starts_with("https://")
            && !base.starts_with("http://127.0.0.1:")
            && !base.starts_with("http://localhost:")
        {
            self.status = "Use an HTTPS server, or localhost for development".into();
            return;
        }
        args["project_id"] = json!(self.remote_project);
        let body=json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}).to_string().into_bytes();
        let mut request = ehttp::Request::post(format!("{base}/mcp"), body);
        request.headers.insert("Content-Type", "application/json");
        request
            .headers
            .insert("Authorization", format!("Bearer {}", self.token));
        request.headers.insert("MCP-Protocol-Version", "2025-03-26");
        let inbox = self.inbox.clone();
        let name = name.to_owned();
        let ctx = ctx.clone();
        self.inflight = true;
        ehttp::fetch(request, move |response| {
            let result = response.map_err(|e| e.to_string()).and_then(|r| {
                if !r.ok {
                    return Err(format!("HTTP {}", r.status));
                }
                let value: Value = serde_json::from_slice(&r.bytes).map_err(|e| e.to_string())?;
                let result = &value["result"];
                let text = result["content"][0]["text"]
                    .as_str()
                    .ok_or("invalid MCP response")?;
                if result["isError"] == true {
                    return Err(text.into());
                }
                serde_json::from_str(text).map_err(|e| e.to_string())
            });
            if let Ok(mut messages) = inbox.lock() {
                messages.push((name, result));
            }
            ctx.request_repaint();
        });
    }
    fn receive(&mut self) {
        let messages = self
            .inbox
            .lock()
            .map(|mut m| std::mem::take(&mut *m))
            .unwrap_or_default();
        for (name, result) in messages {
            self.inflight = false;
            match result {
                Err(e) => {
                    self.status = e;
                    self.connected = false;
                }
                Ok(value) => match name.as_str() {
                    "inspect_scene" => match serde_json::from_value::<Project>(value) {
                        Ok(p) => {
                            if let Err(e) = p.validate() {
                                self.status = e.to_string();
                                continue;
                            }
                            self.remote_revision = Some(p.revision);
                            self.connected = true;
                            if !self.dirty {
                                self.project = p;
                                self.uploaded.0 = u64::MAX;
                                self.status = "Connected · scene synchronized".into();
                            }
                        }
                        Err(e) => self.status = e.to_string(),
                    },
                    "replace_project" => {
                        self.remote_revision = value["revision"].as_u64();
                        self.dirty = false;
                        self.status = "Project saved to server".into();
                    }
                    "render_animation" => {
                        self.job = value["job"]["id"].as_str().map(String::from);
                        self.job_status = "Queued; completed frames will be checkpointed".into();
                    }
                    "get_render_progress" | "pause_render" | "resume_render" | "cancel_render" => {
                        let job = &value["job"];
                        self.job_status = format!(
                            "{} · {} frames saved{}",
                            job["status"].as_str().unwrap_or("unknown"),
                            job["completed"],
                            job["error"]
                                .as_str()
                                .map(|e| format!(" · {e}"))
                                .unwrap_or_default()
                        );
                    }
                    _ => self.status = value.to_string(),
                },
            }
        }
    }
    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("STUDIO")
                        .strong()
                        .size(17.0)
                        .color(Color32::from_rgb(242, 180, 84)),
                );
                ui.separator();
                let mut name = self.project.name.clone();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(160.0)
                            .char_limit(160),
                    )
                    .changed()
                    && name != self.project.name
                {
                    let mut next = self.project.clone();
                    next.name = name;
                    self.commit(next);
                }
                if ui.button("Project").clicked() {
                    self.json_text =
                        serde_json::to_string_pretty(&self.project).unwrap_or_default();
                    self.json_open = true;
                }
                if ui.button("Connect AI").clicked() {
                    self.connection_open = true;
                }
                if ui
                    .button(if self.playing { "Pause" } else { "Play" })
                    .clicked()
                {
                    self.playing = !self.playing;
                }
                if ui.button("Render").clicked() {
                    self.render_open = true;
                }
                if self.control(ui, "Undo") {
                    self.history.undo(&mut self.project);
                    self.dirty = true;
                }
                if self.control(ui, "Redo") {
                    self.history.redo(&mut self.project);
                    self.dirty = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(self.left, "Scene").clicked() {
                    self.left = !self.left;
                }
                if ui.selectable_label(self.right, "Inspector").clicked() {
                    self.right = !self.right;
                }
                if ui.selectable_label(self.timeline, "Timeline").clicked() {
                    self.timeline = !self.timeline;
                }
                ui.separator();
                if self.control(
                    ui,
                    if self.orbit {
                        "Move axes"
                    } else {
                        "Orbit camera"
                    },
                ) {
                    self.orbit = !self.orbit;
                }
                if ui.selectable_label(self.grid, "Grid").clicked() {
                    self.grid = !self.grid;
                    self.uploaded.0 = u64::MAX;
                }
                ui.label("Snap");
                ui.add(
                    egui::DragValue::new(&mut self.snap)
                        .range(0.0..=10.0)
                        .speed(0.1),
                );
                if ui.button("Focus").clicked() {
                    let target = self
                        .selected
                        .map(|id| {
                            self.project
                                .world_matrix(id, self.time)
                                .transform_point3(Vec3::ZERO)
                        })
                        .unwrap_or(Vec3::ZERO);
                    let offset = self.project.camera.eye - self.project.camera.target;
                    self.project.camera.target = target;
                    self.project.camera.eye = target + offset;
                    self.project.active_camera = None;
                }
                if ui
                    .button(if self.project.camera.orthographic {
                        "Orthographic"
                    } else {
                        "Perspective"
                    })
                    .clicked()
                {
                    let mut next = self.project.clone();
                    next.camera.orthographic = !next.camera.orthographic;
                    next.active_camera = None;
                    self.commit(next);
                }
            });
        });
    }
    fn hierarchy(&mut self, ui: &mut egui::Ui) {
        ui.heading("Scene");
        ui.label(format!("{} objects", self.project.objects.len()));
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("scene-scroll")
            .max_height(ui.available_height() * 0.5)
            .show(ui, |ui| {
                let rows: Vec<_> = self
                    .project
                    .objects
                    .values()
                    .map(|o| (o.id, o.name.clone(), o.parent))
                    .collect();
                for (id, name, parent) in rows {
                    ui.horizontal(|ui| {
                        if parent.is_some() {
                            ui.add_space(12.0);
                        }
                        let response = ui.selectable_label(self.selected == Some(id), name);
                        let r = response.rect;
                        if ui.is_rect_visible(r) {
                            self.control_regions.insert(
                                format!("Object {id}"),
                                [r.min.x, r.min.y, r.max.x, r.max.y],
                            );
                        }
                        if response.clicked() {
                            self.selected = Some(id);
                        }
                    });
                }
            });
        ui.separator();
        ui.heading("Create");
        ui.horizontal_wrapped(|ui| {
            if self.control(ui, "Cube") {
                self.operation(|p| p.create("Cube", Geometry::Cube).map(Some));
            }
            if self.control(ui, "Sphere") {
                self.operation(|p| p.create("Sphere", Geometry::Sphere).map(Some));
            }
            if ui.button("Camera").clicked() {
                self.operation(|p| {
                    let id = p.create(
                        "Camera",
                        Geometry::Camera {
                            orthographic: false,
                            fov: 50.0,
                        },
                    )?;
                    let eye = p.camera.eye;
                    let target = p.camera.target;
                    let o = p.objects.get_mut(&id).unwrap();
                    o.transform.position = eye;
                    o.transform.rotation =
                        Quat::from_mat4(&glam::Mat4::look_at_rh(eye, target, Vec3::Y).inverse());
                    Ok(Some(id))
                });
            }
        });
        if self.control(ui, "Block character") {
            self.operation(|p| {
                workflow::character(p, "Character", Vec3::ZERO, [0.2, 0.42, 0.53]).map(Some)
            });
        }
        if self.control(ui, "Terrain") {
            self.operation(|p| {
                let mesh = geometry::terrain(24, 17, 1.2)?;
                let id = p.create("Terrain", Geometry::Mesh { mesh })?;
                p.objects.get_mut(&id).unwrap().material.color = [0.29, 0.39, 0.27];
                Ok(Some(id))
            });
        }
        if self.control(ui, "Generate street") {
            self.operation(|p| {
                workflow::town(p, 8, p.next_id)?;
                Ok(None)
            });
        }
        if self.control(ui, "Ground plane") {
            self.operation(|p| {
                let id = p.create("Ground", Geometry::Cube)?;
                let o = p.objects.get_mut(&id).unwrap();
                o.transform.position.y = -0.25;
                o.transform.scale = Vec3::new(40.0, 0.5, 40.0);
                o.material.color = [0.32, 0.34, 0.32];
                Ok(Some(id))
            });
        }
        ui.separator();
        if ui.button("Swap side panels").clicked() {
            self.swap_panels = !self.swap_panels;
        }
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Inspector");
        let Some(id) = self.selected else {
            ui.label("Select an object in the scene or viewport.");
            return;
        };
        let Some(mut object) = self.project.objects.get(&id).cloned() else {
            self.selected = None;
            return;
        };
        ui.label(format!("Object {id}"));
        let mut changed = ui.text_edit_singleline(&mut object.name).changed();
        ui.separator();
        ui.label("Position");
        changed |= vector_edit(
            ui,
            &mut object.transform.position,
            0.1,
            -10_000.0..=10_000.0,
        );
        ui.label("Rotation · degrees");
        let (x, y, z) = object.transform.rotation.to_euler(glam::EulerRot::XYZ);
        let mut angles = Vec3::new(x, y, z) * 180.0 / std::f32::consts::PI;
        if vector_edit(ui, &mut angles, 1.0, -360.0..=360.0) {
            object.transform.rotation = Quat::from_euler(
                glam::EulerRot::XYZ,
                angles.x.to_radians(),
                angles.y.to_radians(),
                angles.z.to_radians(),
            );
            changed = true;
        }
        ui.label("Scale");
        changed |= vector_edit(ui, &mut object.transform.scale, 0.05, 0.001..=1000.0);
        ui.separator();
        ui.label("Material · flat shading");
        changed |= ui
            .color_edit_button_rgb(&mut object.material.color)
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut object.material.emission, 0.0..=1.0).text("Emission"))
            .changed();
        if changed {
            let mut next = self.project.clone();
            next.objects.insert(id, object.clone());
            self.commit(next);
        }
        ui.separator();
        if ui.button("Keyframe at playhead").clicked() {
            let time = self.time;
            let transform = object.transform;
            self.operation(|p| {
                p.keyframe(id, time, transform)?;
                Ok(None)
            });
        }
        if matches!(object.geometry, Geometry::Group) && ui.button("Animate walk").clicked() {
            let duration = self.project.duration.min(4.0);
            self.operation(|p| {
                workflow::animate_character(p, id, duration, 5.0)?;
                Ok(None)
            });
        }
        if matches!(object.geometry, Geometry::Camera { .. })
            && ui.button("Use as render camera").clicked()
        {
            let mut next = self.project.clone();
            next.active_camera = Some(id);
            self.commit(next);
        }
        if object.geometry.mesh().is_some() && ui.button("Extrude face 0 by 0.5").clicked() {
            self.operation(|p| {
                let object = p
                    .objects
                    .get_mut(&id)
                    .ok_or(studio_core::Error::Missing(id))?;
                let mut mesh = object
                    .geometry
                    .mesh()
                    .ok_or_else(|| studio_core::invalid("not a mesh"))?;
                mesh.extrude(0, 0.5)?;
                object.geometry = Geometry::Mesh { mesh };
                Ok(None)
            });
        }
        if ui.button("Duplicate object").clicked() {
            self.operation(|p| p.duplicate(id).map(Some));
        }
        if ui.button("Delete object…").clicked() {
            self.delete_pending = Some(id);
        }
    }
    fn timeline(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline")
            .resizable(true)
            .default_height(170.0)
            .min_height(95.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Timeline");
                    ui.label(format!(
                        "{:04} / {:04}",
                        (self.time * self.project.fps as f32).round() as u32,
                        (self.project.duration * self.project.fps as f32) as u32
                    ));
                    let mut duration = self.project.duration;
                    ui.label("Seconds");
                    if ui
                        .add(
                            egui::DragValue::new(&mut duration)
                                .range(0.1..=120.0)
                                .speed(0.1),
                        )
                        .changed()
                    {
                        let mut next = self.project.clone();
                        next.duration = duration;
                        self.commit(next);
                    }
                    let mut fps = self.project.fps;
                    ui.label("FPS");
                    if ui
                        .add(egui::DragValue::new(&mut fps).range(1..=60))
                        .changed()
                    {
                        let mut next = self.project.clone();
                        next.fps = fps;
                        self.commit(next);
                    }
                });
                ui.add(
                    egui::Slider::new(&mut self.time, 0.0..=self.project.duration)
                        .show_value(true)
                        .suffix(" s"),
                );
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for track in &self.project.tracks {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [110.0, 24.0],
                                egui::Label::new(
                                    self.project
                                        .objects
                                        .get(&track.object)
                                        .map(|o| o.name.as_str())
                                        .unwrap_or("Missing"),
                                ),
                            );
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 24.0),
                                egui::Sense::click(),
                            );
                            ui.painter().line_segment(
                                [rect.left_center(), rect.right_center()],
                                Stroke::new(1.0, Color32::from_gray(65)),
                            );
                            for key in &track.keys {
                                let x =
                                    rect.left() + key.time / self.project.duration * rect.width();
                                ui.painter().circle_filled(
                                    Pos2::new(x, rect.center().y),
                                    4.0,
                                    Color32::from_rgb(232, 175, 87),
                                );
                            }
                            let x = rect.left() + self.time / self.project.duration * rect.width();
                            ui.painter().line_segment(
                                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                                Stroke::new(1.0, Color32::WHITE),
                            );
                            if response.clicked() {
                                if let Some(pos) = response.interact_pointer_pos() {
                                    self.time = ((pos.x - rect.left()) / rect.width()
                                        * self.project.duration)
                                        .clamp(0.0, self.project.duration);
                                    self.selected = Some(track.object);
                                }
                            }
                        });
                    }
                });
            });
    }
    fn viewport(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size().max(Vec2::splat(1.0));
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let aspect = rect.width() / rect.height();
        let gizmos = if !self.orbit {
            self.selected
                .map(|id| gizmo_axes(&self.project, id, self.time, rect))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if response.drag_started() {
            self.drag_before = Some(self.project.clone());
            self.drag_axis = ui.input(|i| i.pointer.press_origin()).and_then(|pos| {
                gizmos
                    .iter()
                    .filter_map(|(axis, line, _, _)| {
                        let delta = line[1] - line[0];
                        let along = ((pos - line[0]).dot(delta) / delta.length_sq().max(1.0))
                            .clamp(0.0, 1.0);
                        let distance = pos.distance(line[0] + delta * along);
                        if distance < 18.0 {
                            Some((*axis, distance))
                        } else {
                            None
                        }
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|a| a.0)
            });
        }
        if response.dragged() {
            let delta = response.drag_motion();
            if self.orbit {
                let offset = self.project.camera.eye - self.project.camera.target;
                let yaw = Quat::from_rotation_y(-delta.x * 0.008);
                let right = offset.cross(Vec3::Y).normalize_or_zero();
                let pitch = Quat::from_axis_angle(right, delta.y * 0.008);
                let rotated = yaw * pitch * offset;
                if rotated.normalize().dot(Vec3::Y).abs() < 0.98 {
                    self.project.camera.eye = self.project.camera.target + rotated;
                }
                self.project.active_camera = None;
            } else if let Some(id) = self.selected {
                let mut next = self.project.clone();
                let world_delta = if let Some(axis) = self.drag_axis {
                    gizmos
                        .iter()
                        .find(|g| g.0 == axis)
                        .map(|(_, line, length, _)| {
                            let screen = line[1] - line[0];
                            axis * (delta.dot(screen) / screen.length_sq().max(1.0) * length)
                        })
                        .unwrap_or(Vec3::ZERO)
                } else {
                    Vec3::new(delta.x * 0.03, 0.0, delta.y * 0.03)
                };
                let local_delta = next
                    .objects
                    .get(&id)
                    .and_then(|o| o.parent)
                    .map(|parent| {
                        next.world_matrix(parent, self.time)
                            .inverse()
                            .transform_vector3(world_delta)
                    })
                    .unwrap_or(world_delta);
                if let Some(object) = next.objects.get_mut(&id) {
                    object.transform.position += local_delta;
                    object.transform.position = object
                        .transform
                        .position
                        .clamp(Vec3::splat(-9990.0), Vec3::splat(9990.0));
                }
                self.project = next;
                self.project.revision += 1;
                self.dirty = true;
            }
        }
        if response.drag_stopped() && !self.orbit && self.snap > 0.0 {
            if let Some(id) = self.selected {
                if let Some(object) = self.project.objects.get_mut(&id) {
                    object.transform.position =
                        (object.transform.position / self.snap).round() * self.snap;
                    self.project.revision += 1;
                }
            }
        }
        if response.drag_stopped() {
            self.drag_axis = None;
            if let Some(before) = self.drag_before.take() {
                let next = std::mem::replace(&mut self.project, before);
                self.commit(next);
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                let offset = self.project.camera.eye - self.project.camera.target;
                let distance = (offset.length() * (-scroll * 0.002).exp()).clamp(0.5, 500.0);
                self.project.camera.eye =
                    self.project.camera.target + offset.normalize() * distance;
                self.project.active_camera = None;
                self.dirty = true;
            }
        }
        if let Some(touch) = ui.input(|i| i.multi_touch()) {
            if touch.zoom_delta.is_finite() && touch.zoom_delta > 0.0 {
                let offset = self.project.camera.eye - self.project.camera.target;
                self.project.camera.eye = self.project.camera.target
                    + offset.normalize() * (offset.length() / touch.zoom_delta).clamp(0.5, 500.0);
                self.dirty = true;
            }
        }
        let camera = self.project.render_camera(self.time);
        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                self.selected = studio_render::pick(
                    &self.project,
                    &camera,
                    aspect,
                    [
                        (pos.x - rect.left()) / rect.width() * 2.0 - 1.0,
                        1.0 - (pos.y - rect.top()) / rect.height() * 2.0,
                    ],
                    self.time,
                );
            }
        }
        let key = (self.project.revision, self.time.to_bits(), self.selected);
        if let Some(gpu) = self.gpu.as_mut() {
            if self.uploaded != key {
                let mut vertices = studio_render::vertices(&self.project, self.time, self.selected);
                self.triangles = vertices.len() / 3;
                if self.grid {
                    vertices.extend(studio_render::grid_vertices());
                }
                gpu.upload(&vertices);
                self.uploaded = key;
            }
            let scale = ui.ctx().pixels_per_point().min(1.5);
            let id = gpu.render(
                [
                    (rect.width() * scale) as u32,
                    (rect.height() * scale) as u32,
                ],
                camera.matrix(aspect),
            );
            ui.painter().image(
                id,
                rect,
                egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "GPU renderer unavailable. Try a WebGPU-capable browser.",
                egui::FontId::proportional(15.0),
                Color32::WHITE,
            );
        }
        ui.painter().text(
            rect.left_top() + Vec2::new(16.0, 16.0),
            egui::Align2::LEFT_TOP,
            if self.project.active_camera.is_some() {
                "Camera view"
            } else if self.project.camera.orthographic {
                "Orthographic"
            } else {
                "Perspective"
            },
            egui::FontId::proportional(12.0),
            Color32::from_gray(180),
        );
        if self.project.objects.is_empty() {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Your scene starts here\nAdd a cube, terrain, or character from Scene.",
                egui::FontId::proportional(18.0),
                Color32::from_gray(165),
            );
        }
        for (axis, line, _, color) in gizmos {
            ui.painter()
                .arrow(line[0], line[1] - line[0], Stroke::new(3.0, color));
            ui.painter().circle_filled(line[1], 6.0, color);
            let label = if axis == Vec3::X {
                "Move X"
            } else if axis == Vec3::Y {
                "Move Y"
            } else {
                "Move Z"
            };
            let r = egui::Rect::from_center_size(line[1], Vec2::splat(36.0));
            self.control_regions
                .insert(label.into(), [r.min.x, r.min.y, r.max.x, r.max.y]);
        }
        // An orientation marker conveys actual world axes, without painting a fake ground over objects.
        let origin = rect.right_bottom() - Vec2::new(45.0, 45.0);
        let direction = (camera.target - camera.eye).normalize();
        let up = if direction.dot(Vec3::Y).abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let view = glam::Mat4::look_at_rh(camera.eye, camera.target, up);
        for (axis, label, color) in [
            (Vec3::X, "X", Color32::from_rgb(229, 119, 114)),
            (Vec3::Y, "Y", Color32::from_rgb(149, 196, 136)),
            (Vec3::Z, "Z", Color32::from_rgb(128, 173, 217)),
        ] {
            let axis = view.transform_vector3(axis);
            let end = origin + Vec2::new(axis.x, -axis.y) * 26.0;
            ui.painter()
                .line_segment([origin, end], Stroke::new(2.0, color));
            ui.painter().text(
                end,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::monospace(11.0),
                color,
            );
        }
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.json_open {
            let mut open = true;
            egui::Window::new("Project files")
                .open(&mut open)
                .default_width(640.0)
                .show(ctx, |ui| {
                    ui.label(
                        "Versioned JSON · includes geometry, materials, cameras and animation",
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Copy project JSON").clicked() {
                            ctx.copy_text(self.json_text.clone());
                            self.status = "Project JSON copied".into();
                        }
                        if ui.button("Load JSON").clicked() {
                            match studio_core::parse_project(self.json_text.as_bytes()) {
                                Ok(p) => {
                                    self.commit(p);
                                    self.selected = None;
                                }
                                Err(e) => self.status = e.to_string(),
                            }
                        }
                        #[cfg(target_arch = "wasm32")]
                        if ui.button("Download project").clicked() {
                            match download_text("project.studio.json", &self.json_text) {
                                Ok(()) => self.status = "Project download started".into(),
                                Err(_) => {
                                    self.status =
                                        "Browser refused download; use Copy project JSON".into()
                                }
                            }
                        }
                    });
                    egui::ScrollArea::both().max_height(380.0).show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.json_text)
                                .code_editor()
                                .desired_width(f32::INFINITY)
                                .desired_rows(16),
                        );
                    });
                    ui.label(&self.status);
                });
            self.json_open = open;
        }
        if self.connection_open {
            let mut open = true;
            egui::Window::new("AI and project server").open(&mut open).default_width(420.0).show(ctx,|ui|{
            ui.label("Server URL (HTTPS)");ui.text_edit_singleline(&mut self.endpoint);ui.label("Project ID");ui.text_edit_singleline(&mut self.remote_project);ui.label("Access token · kept in memory only");ui.add(egui::TextEdit::singleline(&mut self.token).password(true));
            ui.label("Connect loads the server project. Export local work before replacing it.");
            ui.horizontal_wrapped(|ui|{if ui.add_enabled(!self.inflight,egui::Button::new("Load server project")).clicked(){self.dirty=false;self.request(ctx,"inspect_scene",json!({}));}
                if ui.add_enabled(!self.inflight && self.remote_revision.is_some(),egui::Button::new("Save to server")).clicked(){self.request(ctx,"replace_project",json!({"expected_revision":self.remote_revision,"project":self.project}));}
                if ui.button("Disconnect").clicked(){self.connected=false;self.token.clear();self.remote_revision=None;}
            });ui.label("External agents connect to /mcp with their own project-scoped bearer token. See docs/MCP.md.");ui.label(&self.status);
        });
            self.connection_open = open;
        }
        if self.render_open {
            let mut open = true;
            egui::Window::new("Render queue")
                .open(&mut open)
                .default_width(440.0)
                .show(ctx, |ui| {
                    ui.label("CPU final renderer · isolated frame jobs · PNG + H.264 MP4");
                    ui.horizontal(|ui| {
                        ui.label("Width");
                        ui.add(egui::DragValue::new(&mut self.settings.width).range(16..=1920));
                        ui.label("Height");
                        ui.add(egui::DragValue::new(&mut self.settings.height).range(16..=1920));
                    });
                    ui.horizontal(|ui| {
                        ui.label("FPS");
                        ui.add(egui::DragValue::new(&mut self.settings.fps).range(1..=60));
                        ui.label("Last frame");
                        ui.add(egui::DragValue::new(&mut self.settings.end_frame).range(0..=7199));
                    });
                    if !self.connected {
                        ui.label(
                            "Connect a render server first. Browser-only editing needs no server.",
                        );
                    }
                    if self.dirty {
                        ui.label("Save changes to the server before rendering.");
                    }
                    if ui
                        .add_enabled(
                            self.connected && !self.dirty && !self.inflight,
                            egui::Button::new("Queue animation"),
                        )
                        .clicked()
                    {
                        match self.settings.validate(&self.project) {
                            Ok(()) => self.request(
                                ctx,
                                "render_animation",
                                json!({"settings":self.settings}),
                            ),
                            Err(e) => self.status = e.to_string(),
                        }
                    }
                    if let Some(id) = self.job.clone() {
                        ui.horizontal_wrapped(|ui| {
                            for (label, name) in [
                                ("Refresh", "get_render_progress"),
                                ("Pause", "pause_render"),
                                ("Resume", "resume_render"),
                                ("Cancel", "cancel_render"),
                            ] {
                                if ui
                                    .add_enabled(!self.inflight, egui::Button::new(label))
                                    .clicked()
                                {
                                    self.request(ctx, name, json!({"job_id":id}));
                                }
                            }
                        });
                        ui.label(format!("Job {id}"));
                        ui.label(
                            "Download completed MP4 using the authenticated export_video tool.",
                        );
                    }
                    ui.label(&self.job_status);
                    ui.label(&self.status);
                });
            self.render_open = open;
        }
        if let Some(id) = self.delete_pending {
            egui::Window::new("Delete object and descendants?")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(
                        "This also removes their animation tracks. Undo restores local changes.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            self.operation(|p| {
                                p.remove(id)?;
                                Ok(None)
                            });
                            self.selected = None;
                            self.delete_pending = None;
                        }
                        if ui.button("Keep object").clicked() {
                            self.delete_pending = None;
                        }
                    });
                });
        }
    }
}
type GizmoAxis = (Vec3, [Pos2; 2], f32, Color32);
fn gizmo_axes(project: &Project, id: u32, time: f32, rect: egui::Rect) -> Vec<GizmoAxis> {
    let camera = project.render_camera(time);
    let matrix = camera.matrix(rect.width() / rect.height());
    let origin = project.world_matrix(id, time).transform_point3(Vec3::ZERO);
    let length = (camera.eye.distance(origin) * 0.1).clamp(0.5, 5.0);
    let project_point = |point: Vec3| {
        let clip = matrix * point.extend(1.0);
        if clip.w <= 0.001 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < 0.0 || ndc.z > 1.0 {
            return None;
        }
        Some(Pos2::new(
            rect.left() + (ndc.x + 1.0) * 0.5 * rect.width(),
            rect.top() + (1.0 - ndc.y) * 0.5 * rect.height(),
        ))
    };
    let Some(start) = project_point(origin) else {
        return vec![];
    };
    [
        (Vec3::X, Color32::from_rgb(229, 119, 114)),
        (Vec3::Y, Color32::from_rgb(149, 196, 136)),
        (Vec3::Z, Color32::from_rgb(128, 173, 217)),
    ]
    .into_iter()
    .filter_map(|(axis, color)| {
        project_point(origin + axis * length)
            .filter(|end| end.distance(start) > 8.0)
            .map(|end| (axis, [start, end], length, color))
    })
    .collect()
}

fn vector_edit(
    ui: &mut egui::Ui,
    value: &mut Vec3,
    speed: f64,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for (axis, v) in [
            ("X", &mut value.x),
            ("Y", &mut value.y),
            ("Z", &mut value.z),
        ] {
            changed |= ui
                .add(
                    egui::DragValue::new(v)
                        .speed(speed)
                        .range(range.clone())
                        .prefix(format!("{axis} "))
                        .max_decimals(2),
                )
                .changed();
        }
    });
    changed
}

impl eframe::App for Editor {
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let start = web_time::Instant::now();
        self.control_regions.clear();
        self.receive();
        let screen_size = ctx.screen_rect().size();
        if screen_size != self.last_screen_size {
            self.last_screen_size = screen_size;
            // Wrapped toolbars need a second layout pass after the canvas changes size.
            ctx.request_repaint();
        }
        let compact = ctx.screen_rect().height() < 520.0;
        let mobile = ctx.screen_rect().width() < 760.0 || compact;
        if mobile && !self.was_mobile {
            self.left = false;
            self.right = false;
        }
        if !mobile && self.was_mobile {
            self.left = true;
            self.right = true;
        }
        if compact && !self.was_compact {
            self.timeline = false;
        }
        self.was_mobile = mobile;
        self.was_compact = compact;
        ctx.style_mut(|s| s.spacing.interact_size.y = if mobile { 44.0 } else { 36.0 });
        if self.playing {
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            self.time = (self.time + dt) % self.project.duration;
            ctx.request_repaint();
        }
        if self.connected {
            let now = ctx.input(|i| i.time);
            if !self.inflight && !self.dirty && now - self.last_poll > 2.0 {
                self.last_poll = now;
                self.request(ctx, "inspect_scene", json!({}));
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        self.toolbar(ctx);
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.small(&self.status);
                ui.separator();
                ui.small(format!(
                    "{} triangles · {:.1} ms UI · {} KiB mesh buffer",
                    self.triangles,
                    self.last_frame_ms,
                    self.gpu.as_ref().map_or(0, |g| g.buffer_bytes() / 1024)
                ));
            });
        });
        if self.timeline {
            self.timeline(ctx);
        }
        if mobile {
            if self.left {
                let mut open = true;
                egui::Window::new("Scene panel")
                    .open(&mut open)
                    .default_pos([8.0, 140.0])
                    .default_width(230.0)
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height((ctx.screen_rect().height() - 220.0).max(120.0))
                            .show(ui, |ui| self.hierarchy(ui));
                    });
                self.left = open;
            }
            if self.right && self.selected.is_some() {
                let mut open = true;
                egui::Window::new("Object panel")
                    .open(&mut open)
                    .default_pos([40.0, 160.0])
                    .default_width(280.0)
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(400.0)
                            .show(ui, |ui| self.inspector(ui));
                    });
                self.right = open;
            }
        } else {
            if self.left {
                egui::SidePanel::left("left")
                    .resizable(true)
                    .default_width(224.0)
                    .width_range(190.0..=400.0)
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            if self.swap_panels {
                                self.inspector(ui)
                            } else {
                                self.hierarchy(ui)
                            }
                        });
                    });
            }
            if self.right {
                egui::SidePanel::right("right")
                    .resizable(true)
                    .default_width(282.0)
                    .width_range(250.0..=450.0)
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            if self.swap_panels {
                                self.hierarchy(ui)
                            } else {
                                self.inspector(ui)
                            }
                        });
                    });
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.viewport(ui));
        self.dialogs(ctx);
        self.last_frame_ms = start.elapsed().as_secs_f32() * 1000.0;
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.project.validate().is_ok() && (self.dirty || self.connected) {
            eframe::set_value(storage, "studio-project-v1", &self.project);
        }
    }
    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(5)
    }
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(
    inline_js = "export function download_text(name,text){const u=URL.createObjectURL(new Blob([text],{type:'application/json'}));const a=document.createElement('a');a.href=u;a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(u),10000);}"
)]
extern "C" {
    #[wasm_bindgen(catch)]
    fn download_text(name: &str, text: &str) -> std::result::Result<(), JsValue>;
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub async fn start(
    canvas: web_sys::HtmlCanvasElement,
) -> std::result::Result<StudioHandle, JsValue> {
    console_error_panic_hook::set_once();
    let runner = eframe::WebRunner::new();
    runner
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|cc| Ok(Box::new(Editor::new(cc)))),
        )
        .await?;
    Ok(StudioHandle { runner })
}

/// Owned browser automation boundary. All scene operations still execute in Rust.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct StudioHandle {
    runner: eframe::WebRunner,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl StudioHandle {
    pub fn inspect_scene(&self) -> std::result::Result<String, JsValue> {
        let app = self
            .runner
            .app_mut::<Editor>()
            .ok_or_else(|| JsValue::from_str("workspace is unavailable"))?;
        serde_json::to_string(&app.project).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    /// Real, visible control bounds in CSS pixels for accessibility/automation adapters.
    pub fn controls_json(&self) -> std::result::Result<String, JsValue> {
        let app = self
            .runner
            .app_mut::<Editor>()
            .ok_or_else(|| JsValue::from_str("workspace is unavailable"))?;
        serde_json::to_string(&app.control_regions).map_err(|e| JsValue::from_str(&e.to_string()))
    }
    pub fn load_project_json(&self, text: &str) -> std::result::Result<(), JsValue> {
        let next = studio_core::parse_project(text.as_bytes())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let mut app = self
            .runner
            .app_mut::<Editor>()
            .ok_or_else(|| JsValue::from_str("workspace is unavailable"))?;
        let Editor {
            project, history, ..
        } = &mut *app;
        history
            .commit(project, next)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        app.dirty = true;
        app.selected = None;
        app.uploaded.0 = u64::MAX;
        app.context.request_repaint();
        Ok(())
    }
    pub fn set_time(&self, time: f32) -> std::result::Result<(), JsValue> {
        let mut app = self
            .runner
            .app_mut::<Editor>()
            .ok_or_else(|| JsValue::from_str("workspace is unavailable"))?;
        if !time.is_finite() || time < 0.0 || time > app.project.duration {
            return Err(JsValue::from_str("time outside timeline"));
        }
        app.time = time;
        app.playing = false;
        app.context.request_repaint();
        Ok(())
    }
    pub fn sample_transform(&self, id: u32, time: f32) -> std::result::Result<String, JsValue> {
        let app = self
            .runner
            .app_mut::<Editor>()
            .ok_or_else(|| JsValue::from_str("workspace is unavailable"))?;
        if !time.is_finite()
            || time < 0.0
            || time > app.project.duration
            || !app.project.objects.contains_key(&id)
        {
            return Err(JsValue::from_str("invalid object or timeline position"));
        }
        serde_json::to_string(&app.project.sample(id, time))
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for StudioHandle {
    fn drop(&mut self) {
        self.runner.destroy();
    }
}

/// Browser integration contract: validates serialized projects through the same Rust core.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn validate_project_json(text: &str) -> std::result::Result<String, JsValue> {
    let project = studio_core::parse_project(text.as_bytes())
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&project).map_err(|e| JsValue::from_str(&e.to_string()))
}

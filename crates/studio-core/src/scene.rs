use crate::{Error, Result, geometry::Mesh, invalid};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_OBJECTS: usize = 2_000;
pub const MAX_TRIANGLES: usize = 100_000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}
impl Transform {
    pub fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
    pub fn validate(self) -> Result<()> {
        if !self.position.is_finite()
            || self.position.abs().max_element() > 10_000.0
            || !self.scale.is_finite()
            || self.scale.min_element() < 0.001
            || self.scale.max_element() > 1_000.0
            || !self.rotation.is_finite()
            || (self.rotation.length_squared() - 1.0).abs() > 0.01
        {
            return Err(invalid(
                "invalid transform; scale must be positive and quaternion normalized",
            ));
        }
        Ok(())
    }
    pub fn interpolate(self, other: Self, t: f32) -> Self {
        Self {
            position: self.position.lerp(other.position, t),
            rotation: self.rotation.slerp(other.rotation, t).normalize(),
            scale: self.scale.lerp(other.scale, t),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Material {
    pub color: [f32; 3],
    pub emission: f32,
    pub surface: Surface,
}
impl Default for Material {
    fn default() -> Self {
        Self {
            color: [0.63, 0.65, 0.68],
            emission: 0.0,
            surface: Surface::Plain,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    #[default]
    Plain,
    Brick,
    Stone,
    Wood,
    Metal,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointLight {
    pub position: Vec3,
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Environment {
    pub sky: [f32; 3],
    pub ambient: [f32; 3],
    pub moon: [f32; 3],
    pub fog_density: f32,
    pub lights: Vec<PointLight>,
}
impl Default for Environment {
    fn default() -> Self {
        Self {
            sky: [0.018, 0.032, 0.065],
            ambient: [0.12, 0.18, 0.30],
            moon: [0.45, 0.56, 0.78],
            fog_density: 0.018,
            lights: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Geometry {
    Cube,
    Sphere,
    Mesh { mesh: Mesh },
    Group,
    Camera { orthographic: bool, fov: f32 },
}
impl Geometry {
    pub fn mesh(&self) -> Option<Mesh> {
        match self {
            Self::Cube => Some(Mesh::cube()),
            Self::Sphere => Some(Mesh::sphere(12)),
            Self::Mesh { mesh } => Some(mesh.clone()),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    pub id: u32,
    pub name: String,
    pub parent: Option<u32>,
    pub geometry: Geometry,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub material: Material,
    #[serde(default)]
    pub dynamic: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub time: f32,
    pub transform: Transform,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub object: u32,
    pub keys: Vec<Keyframe>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ViewCamera {
    pub eye: Vec3,
    pub target: Vec3,
    pub orthographic: bool,
    pub fov: f32,
}
impl Default for ViewCamera {
    fn default() -> Self {
        Self {
            eye: Vec3::new(11.0, 8.0, 13.0),
            target: Vec3::new(0.0, 1.0, 0.0),
            orthographic: false,
            fov: 50.0,
        }
    }
}
impl ViewCamera {
    pub fn matrix(&self, aspect: f32) -> Mat4 {
        let projection = if self.orthographic {
            let h = self.eye.distance(self.target).max(1.0) * 0.5;
            Mat4::orthographic_rh(-h * aspect, h * aspect, -h, h, 0.05, 2000.0)
        } else {
            Mat4::perspective_rh(self.fov.to_radians(), aspect, 0.05, 2000.0)
        };
        let direction = (self.target - self.eye).normalize();
        let up = if direction.dot(Vec3::Y).abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        projection * Mat4::look_at_rh(self.eye, self.target, up)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    pub revision: u64,
    pub objects: BTreeMap<u32, Object>,
    pub next_id: u32,
    pub duration: f32,
    pub fps: u32,
    pub tracks: Vec<Track>,
    pub camera: ViewCamera,
    #[serde(default)]
    pub active_camera: Option<u32>,
    #[serde(default = "default_light")]
    pub light_direction: Vec3,
    /// Opt-in final-render lighting; legacy projects preserve their original appearance.
    #[serde(default)]
    pub environment: Option<Environment>,
}
fn default_light() -> Vec3 {
    Vec3::new(-0.5, 1.0, 0.7).normalize()
}
impl Default for Project {
    fn default() -> Self {
        Self {
            format_version: 1,
            name: "Untitled project".into(),
            revision: 0,
            objects: BTreeMap::new(),
            next_id: 1,
            duration: 6.0,
            fps: 24,
            tracks: Vec::new(),
            camera: ViewCamera::default(),
            active_camera: None,
            light_direction: default_light(),
            environment: None,
        }
    }
}
impl Project {
    pub fn estimated_bytes(&self) -> usize {
        self.objects
            .values()
            .map(|o| match &o.geometry {
                Geometry::Mesh { mesh } => mesh.vertices.len() * 12 + mesh.triangles.len() * 12,
                _ => 256,
            })
            .sum::<usize>()
            + self.tracks.iter().map(|t| t.keys.len() * 48).sum::<usize>()
    }
    pub fn validate(&self) -> Result<()> {
        if let Some(env) = &self.environment {
            let valid_color = |color: &[f32; 3]| {
                color
                    .iter()
                    .all(|c| c.is_finite() && (0.0..=4.0).contains(c))
            };
            if !valid_color(&env.sky)
                || !valid_color(&env.ambient)
                || !valid_color(&env.moon)
                || !env.fog_density.is_finite()
                || !(0.0..=0.2).contains(&env.fog_density)
                || env.lights.len() > 16
                || env.lights.iter().any(|l| {
                    !l.position.is_finite()
                        || l.position.abs().max_element() > 10_000.0
                        || !valid_color(&l.color)
                        || !l.intensity.is_finite()
                        || !(0.0..=100.0).contains(&l.intensity)
                        || !l.radius.is_finite()
                        || !(0.1..=100.0).contains(&l.radius)
                })
            {
                return Err(invalid(
                    "cinematic environment exceeds finite lighting budgets",
                ));
            }
        }
        if self.revision >= u64::MAX - 1000 {
            return Err(invalid("revision counter exhausted"));
        }
        if self.format_version != 1 {
            return Err(invalid("unsupported format_version"));
        }
        if self.name.is_empty() || self.name.len() > 160 || self.objects.len() > MAX_OBJECTS {
            return Err(invalid("project name or object budget"));
        }
        if !self.duration.is_finite()
            || !(0.1..=120.0).contains(&self.duration)
            || !(1..=60).contains(&self.fps)
        {
            return Err(invalid("duration 0.1–120 seconds, fps 1–60"));
        }
        if self.next_id == 0
            || self.next_id >= u32::MAX - 1000
            || self.objects.keys().any(|id| *id >= self.next_id)
        {
            return Err(invalid("invalid object ID allocator"));
        }
        let mut scale_bounds: BTreeMap<u32, (f32, f32)> = self
            .objects
            .iter()
            .map(|(&id, o)| {
                (
                    id,
                    (
                        o.transform.scale.min_element(),
                        o.transform.scale.max_element(),
                    ),
                )
            })
            .collect();
        for track in &self.tracks {
            if let Some((minimum, maximum)) = scale_bounds.get_mut(&track.object) {
                for key in &track.keys {
                    *minimum = minimum.min(key.transform.scale.min_element());
                    *maximum = maximum.max(key.transform.scale.max_element());
                }
            }
        }
        let mut triangles = 0;
        for (&id, object) in &self.objects {
            if object.id != id || object.name.is_empty() || object.name.len() > 160 {
                return Err(invalid("object ID or name"));
            }
            object.transform.validate()?;
            if object
                .material
                .color
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
                || !object.material.emission.is_finite()
                || !(0.0..=1.0).contains(&object.material.emission)
            {
                return Err(invalid("material color and emission must be 0–1"));
            }
            match &object.geometry {
                Geometry::Mesh { mesh } => {
                    mesh.validate()?;
                    triangles += mesh.triangles.len();
                }
                Geometry::Cube => triangles += 12,
                Geometry::Sphere => triangles += 528,
                Geometry::Camera { fov, .. } => {
                    if !fov.is_finite() || !(10.0..=120.0).contains(fov) {
                        return Err(invalid("camera fov 10–120"));
                    }
                }
                _ => {}
            }
            let mut cursor = object.parent;
            let mut visited = BTreeSet::from([id]);
            let (mut minimum_scale, mut maximum_scale) = scale_bounds[&id];
            while let Some(parent) = cursor {
                if !visited.insert(parent) || visited.len() > 64 {
                    return Err(invalid("hierarchy cycle or depth exceeds 64"));
                }
                let bounds = scale_bounds.get(&parent).ok_or(Error::Missing(parent))?;
                minimum_scale *= bounds.0;
                maximum_scale *= bounds.1;
                if minimum_scale < 1e-6 || maximum_scale > 1e6 {
                    return Err(invalid("combined hierarchy scale exceeds numerical limits"));
                }
                cursor = self
                    .objects
                    .get(&parent)
                    .ok_or(Error::Missing(parent))?
                    .parent;
            }
        }
        if triangles > MAX_TRIANGLES {
            return Err(invalid("scene exceeds 100,000 triangle budget"));
        }
        let mut tracked = BTreeSet::new();
        let mut key_count = 0;
        for track in &self.tracks {
            if !self.objects.contains_key(&track.object) || !tracked.insert(track.object) {
                return Err(invalid("missing or duplicate animation target"));
            }
            let mut previous = -1.0;
            for key in &track.keys {
                if !key.time.is_finite()
                    || key.time < 0.0
                    || key.time > self.duration
                    || key.time <= previous
                {
                    return Err(invalid(
                        "keyframes must be unique, sorted and inside duration",
                    ));
                }
                previous = key.time;
                key.transform.validate()?;
                key_count += 1;
            }
        }
        if key_count > 20_000 {
            return Err(invalid("keyframe budget exceeded"));
        }
        let cam = &self.camera;
        if !cam.eye.is_finite()
            || !cam.target.is_finite()
            || cam.eye.abs().max_element() > 10_000.0
            || cam.target.abs().max_element() > 10_000.0
            || cam.eye.distance(cam.target) < 0.01
            || !cam.fov.is_finite()
            || !(10.0..=120.0).contains(&cam.fov)
        {
            return Err(invalid("invalid view camera"));
        }
        if !self.light_direction.is_finite()
            || self.light_direction.length_squared() < 0.01
            || self.light_direction.abs().max_element() > 1e6
        {
            return Err(invalid("light direction must be nonzero"));
        }
        if let Some(id) = self.active_camera {
            if !matches!(
                self.objects.get(&id).map(|o| &o.geometry),
                Some(Geometry::Camera { .. })
            ) {
                return Err(invalid("active camera is not a camera object"));
            }
        }
        Ok(())
    }
    pub fn create(&mut self, name: &str, geometry: Geometry) -> Result<u32> {
        if self.objects.len() >= MAX_OBJECTS
            || name.is_empty()
            || name.len() > 160
            || self.next_id >= u32::MAX - 1000
        {
            return Err(invalid("object budget, ID budget or invalid name"));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.objects.insert(
            id,
            Object {
                id,
                name: name.into(),
                parent: None,
                geometry,
                transform: Transform::default(),
                material: Material::default(),
                dynamic: false,
            },
        );
        Ok(id)
    }
    pub fn remove(&mut self, id: u32) -> Result<()> {
        if !self.objects.contains_key(&id) {
            return Err(Error::Missing(id));
        }
        let mut deleted = BTreeSet::from([id]);
        loop {
            let old = deleted.len();
            for (&id, o) in &self.objects {
                if o.parent.is_some_and(|p| deleted.contains(&p)) {
                    deleted.insert(id);
                }
            }
            if old == deleted.len() {
                break;
            }
        }
        self.objects.retain(|id, _| !deleted.contains(id));
        self.tracks.retain(|t| !deleted.contains(&t.object));
        if self.active_camera.is_some_and(|id| deleted.contains(&id)) {
            self.active_camera = None;
        }
        Ok(())
    }
    pub fn duplicate(&mut self, id: u32) -> Result<u32> {
        let object = self.objects.get(&id).ok_or(Error::Missing(id))?.clone();
        let mut name = object.name.clone();
        while name.len() > 155 {
            name.pop();
        }
        name.push_str(" copy");
        let copy = self.create(&name, object.geometry.clone())?;
        let mut object = object;
        object.id = copy;
        object.name = name;
        object.transform.position.x = (object.transform.position.x + 1.0).min(10_000.0);
        self.objects.insert(copy, object);
        Ok(copy)
    }
    pub fn keyframe(&mut self, id: u32, time: f32, transform: Transform) -> Result<()> {
        if !self.objects.contains_key(&id) {
            return Err(Error::Missing(id));
        }
        if !time.is_finite() || time < 0.0 || time > self.duration {
            return Err(invalid("keyframe outside timeline"));
        }
        transform.validate()?;
        let index = match self.tracks.iter().position(|t| t.object == id) {
            Some(i) => i,
            None => {
                self.tracks.push(Track {
                    object: id,
                    keys: vec![],
                });
                self.tracks.len() - 1
            }
        };
        let keys = &mut self.tracks[index].keys;
        if let Some(key) = keys.iter_mut().find(|k| (k.time - time).abs() < 0.0001) {
            key.transform = transform;
        } else {
            keys.push(Keyframe { time, transform });
            keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        Ok(())
    }
    pub fn sample(&self, id: u32, time: f32) -> Transform {
        let base = self
            .objects
            .get(&id)
            .map(|o| o.transform)
            .unwrap_or_default();
        let Some(track) = self.tracks.iter().find(|t| t.object == id) else {
            return base;
        };
        let Some(first) = track.keys.first() else {
            return base;
        };
        if time <= first.time {
            return first.transform;
        }
        for pair in track.keys.windows(2) {
            if time <= pair[1].time {
                return pair[0].transform.interpolate(
                    pair[1].transform,
                    (time - pair[0].time) / (pair[1].time - pair[0].time),
                );
            }
        }
        track.keys.last().map(|k| k.transform).unwrap_or(base)
    }
    pub fn world_matrix(&self, id: u32, time: f32) -> Mat4 {
        let mut matrix = self.sample(id, time).matrix();
        let mut parent = self.objects.get(&id).and_then(|o| o.parent);
        for _ in 0..64 {
            let Some(id) = parent else {
                break;
            };
            matrix = self.sample(id, time).matrix() * matrix;
            parent = self.objects.get(&id).and_then(|o| o.parent);
        }
        matrix
    }
    pub fn render_camera(&self, time: f32) -> ViewCamera {
        if let Some(id) = self.active_camera {
            if let Some(Object {
                geometry: Geometry::Camera { orthographic, fov },
                ..
            }) = self.objects.get(&id)
            {
                let world = self.world_matrix(id, time);
                let eye = world.transform_point3(Vec3::ZERO);
                return ViewCamera {
                    eye,
                    target: eye + world.transform_vector3(-Vec3::Z),
                    orthographic: *orthographic,
                    fov: *fov,
                };
            }
        }
        self.camera.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projects_without_cinematic_fields_keep_legacy_defaults() {
        let mut project = Project::default();
        project.create("Legacy cube", Geometry::Cube).unwrap();
        let mut json = serde_json::to_value(&project).unwrap();
        json.as_object_mut().unwrap().remove("environment");
        json["objects"]["1"]["material"]
            .as_object_mut()
            .unwrap()
            .remove("surface");
        let restored: Project = serde_json::from_value(json).unwrap();
        restored.validate().unwrap();
        assert!(restored.environment.is_none());
        assert!(matches!(
            restored.objects[&1].material.surface,
            Surface::Plain
        ));
    }
    #[test]
    fn hierarchy_and_serialization() {
        let mut p = Project::default();
        let root = p.create("Root", Geometry::Group).unwrap();
        let child = p.create("Child", Geometry::Cube).unwrap();
        p.objects.get_mut(&root).unwrap().transform.position.x = 3.0;
        p.objects.get_mut(&child).unwrap().parent = Some(root);
        assert_eq!(
            p.world_matrix(child, 0.0).transform_point3(Vec3::ZERO).x,
            3.0
        );
        let bytes = serde_json::to_vec(&p).unwrap();
        crate::parse_project(&bytes).unwrap();
        p.objects.get_mut(&root).unwrap().parent = Some(child);
        assert!(p.validate().is_err());
    }
    #[test]
    fn interpolation_and_recursive_delete() {
        let mut p = Project::default();
        let id = p.create("Cube", Geometry::Cube).unwrap();
        p.keyframe(id, 0.0, Transform::default()).unwrap();
        let mut end = Transform::default();
        end.position.x = 10.0;
        p.keyframe(id, 2.0, end).unwrap();
        assert_eq!(p.sample(id, 1.0).position.x, 5.0);
        p.remove(id).unwrap();
        assert!(p.tracks.is_empty());
    }
    #[test]
    fn failed_history_commit_preserves_document() {
        let mut p = Project::default();
        let mut h = crate::History::new();
        let mut next = p.clone();
        next.duration = f32::NAN;
        assert!(h.commit(&mut p, next).is_err());
        assert_eq!(p.duration, 6.0);
        let mut next = p.clone();
        next.create("Cube", Geometry::Cube).unwrap();
        h.commit(&mut p, next).unwrap();
        h.undo(&mut p);
        assert!(p.objects.is_empty());
        h.redo(&mut p);
        assert_eq!(p.objects.len(), 1);
    }
    #[test]
    fn large_scene_budget_is_enforced() {
        let mut p = Project::default();
        for _ in 0..MAX_OBJECTS {
            p.create("Box", Geometry::Cube).unwrap();
        }
        p.validate().unwrap();
        assert!(p.create("Overflow", Geometry::Cube).is_err());
    }
    #[test]
    fn exhausted_revision_is_rejected_at_file_boundary() {
        let project = Project {
            revision: u64::MAX,
            ..Default::default()
        };
        let bytes = serde_json::to_vec(&project).unwrap();
        assert!(crate::parse_project(&bytes).is_err());
    }
    #[test]
    fn nested_scale_cannot_overflow_world_matrices() {
        let mut project = Project::default();
        let mut parent = None;
        for _ in 0..4 {
            let id = project.create("Group", Geometry::Group).unwrap();
            let o = project.objects.get_mut(&id).unwrap();
            o.parent = parent;
            o.transform.scale = Vec3::splat(1000.0);
            parent = Some(id);
        }
        assert!(project.validate().is_err());
    }
    #[test]
    fn duplicate_preserves_valid_unicode_name_budget() {
        let mut project = Project::default();
        let id = project.create(&"é".repeat(80), Geometry::Cube).unwrap();
        project.duplicate(id).unwrap();
        project.validate().unwrap();
    }
}

#![forbid(unsafe_code)]
pub mod cinematic;
use glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};
use studio_core::{Project, Result, ViewCamera, invalid};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
}

pub fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}
pub fn linear_to_srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

/// Viewport-only ground grid, rendered as actual depth-tested triangles.
pub fn grid_vertices() -> Vec<Vertex> {
    let mut output = Vec::with_capacity(984);
    for i in -40..=40 {
        let c = if i == 0 {
            [0.12, 0.10, 0.08]
        } else if i % 5 == 0 {
            [0.055, 0.061, 0.068]
        } else {
            [0.025, 0.029, 0.035]
        };
        let t = if i % 5 == 0 { 0.018 } else { 0.009 };
        let q = i as f32;
        for points in [
            [
                [q - t, 0.002, -40.0],
                [q + t, 0.002, -40.0],
                [q + t, 0.002, 40.0],
                [q - t, 0.002, 40.0],
            ],
            [
                [-40.0, 0.003, q - t],
                [40.0, 0.003, q - t],
                [40.0, 0.003, q + t],
                [-40.0, 0.003, q + t],
            ],
        ] {
            for index in [0, 1, 2, 0, 2, 3] {
                output.push(Vertex {
                    position: points[index],
                    color: c,
                });
            }
        }
    }
    output
}

/// Shared flat-shaded geometry for GPU preview and deterministic CPU export.
pub fn vertices(project: &Project, time: f32, selected: Option<u32>) -> Vec<Vertex> {
    let mut result = Vec::new();
    let light = project.light_direction.normalize();
    for object in project.objects.values() {
        let Some(mesh) = object.geometry.mesh() else {
            continue;
        };
        let matrix = project.world_matrix(object.id, time);
        for tri in mesh.triangles {
            let points = tri.map(|i| matrix.transform_point3(mesh.vertices[i as usize]));
            let normal = (points[1] - points[0])
                .cross(points[2] - points[0])
                .normalize_or_zero();
            let brightness =
                (0.28 + 0.72 * normal.dot(light).max(0.0) + object.material.emission).min(1.6);
            let base = if selected == Some(object.id) {
                [0.96, 0.65, 0.25]
            } else {
                object.material.color
            };
            let color = base.map(|c| (c * brightness).min(1.0));
            result.extend(points.map(|p| Vertex {
                position: p.to_array(),
                color,
            }));
        }
    }
    result
}

pub fn pick(
    project: &Project,
    camera: &ViewCamera,
    aspect: f32,
    ndc: [f32; 2],
    time: f32,
) -> Option<u32> {
    let inverse = camera.matrix(aspect).inverse();
    let near = inverse.project_point3(Vec3::new(ndc[0], ndc[1], 0.0));
    let far = inverse.project_point3(Vec3::new(ndc[0], ndc[1], 1.0));
    let direction = (far - near).normalize();
    let mut nearest = f32::INFINITY;
    let mut hit = None;
    for object in project.objects.values() {
        let Some(mesh) = object.geometry.mesh() else {
            continue;
        };
        let matrix = project.world_matrix(object.id, time);
        for triangle in mesh.triangles {
            let [a, b, c] = triangle.map(|i| matrix.transform_point3(mesh.vertices[i as usize]));
            let edge1 = b - a;
            let edge2 = c - a;
            let h = direction.cross(edge2);
            let det = edge1.dot(h);
            if det.abs() < 1e-7 {
                continue;
            }
            let inv = 1.0 / det;
            let s = near - a;
            let u = inv * s.dot(h);
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = s.cross(edge1);
            let v = inv * direction.dot(q);
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = inv * edge2.dot(q);
            if t > 0.0 && t < nearest {
                nearest = t;
                hit = Some(object.id);
            }
        }
    }
    hit
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub start_frame: u32,
    pub end_frame: u32,
}
impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            width: 640,
            height: 360,
            fps: 24,
            start_frame: 0,
            end_frame: 47,
        }
    }
}
impl RenderSettings {
    pub fn validate(&self, project: &Project) -> Result<()> {
        if !(16..=1920).contains(&self.width)
            || !(16..=1920).contains(&self.height)
            || self.width * self.height > 2_073_600
            || self.width % 2 != 0
            || self.height % 2 != 0
        {
            return Err(invalid(
                "render dimensions must be even, 16–1920, at most 2,073,600 pixels",
            ));
        }
        if self.fps == 0
            || self.fps > 60
            || self.end_frame < self.start_frame
            || self.end_frame - self.start_frame >= 7200
            || self.end_frame as f32 / self.fps as f32 > project.duration
        {
            return Err(invalid("invalid frame range or fps"));
        }
        Ok(())
    }
}

fn distance(v: Vec4, plane: usize) -> f32 {
    match plane {
        0 => v.x + v.w,
        1 => v.w - v.x,
        2 => v.y + v.w,
        3 => v.w - v.y,
        4 => v.z,
        _ => v.w - v.z,
    }
}
fn clipped(points: [Vec4; 3]) -> Vec<Vec4> {
    let mut polygon = points.to_vec();
    for plane in 0..6 {
        let input = std::mem::take(&mut polygon);
        if input.is_empty() {
            break;
        }
        let mut previous = *input.last().unwrap();
        let mut prev_distance = distance(previous, plane);
        for current in input {
            let d = distance(current, plane);
            if (d >= 0.0) != (prev_distance >= 0.0) {
                polygon.push(previous.lerp(current, prev_distance / (prev_distance - d)));
            }
            if d >= 0.0 {
                polygon.push(current);
            }
            previous = current;
            prev_distance = d;
        }
    }
    polygon
}
fn edge(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)
}

/// Z-buffered triangle rasterizer with homogeneous clipping. Each call owns bounded frame memory.
pub fn render_frame(
    project: &Project,
    time: f32,
    width: u32,
    height: u32,
) -> Result<image::RgbImage> {
    project.validate()?;
    if width == 0
        || height == 0
        || width > 1920
        || height > 1920
        || width as u64 * height as u64 > 2_073_600
        || !time.is_finite()
        || time < 0.0
        || time > project.duration
    {
        return Err(invalid("frame exceeds time or memory budget"));
    }
    let camera = project.render_camera(time);
    if project.environment.is_some() {
        return cinematic::render(project, time, width, height);
    }
    let matrix = camera.matrix(width as f32 / height as f32);
    let mut image = image::RgbImage::from_pixel(width, height, image::Rgb([27, 30, 35]));
    let mut depth = vec![f32::INFINITY; (width * height) as usize];
    for triangle in vertices(project, time, None).chunks_exact(3) {
        let points =
            clipped([0, 1, 2].map(|i| matrix * Vec3::from_array(triangle[i].position).extend(1.0)));
        if points.len() < 3 {
            continue;
        }
        let color = image::Rgb(triangle[0].color.map(linear_to_srgb));
        for i in 1..points.len() - 1 {
            let screen = [points[0], points[i], points[i + 1]].map(|p| {
                let p = p.truncate() / p.w;
                Vec3::new(
                    (p.x + 1.0) * 0.5 * width as f32,
                    (1.0 - p.y) * 0.5 * height as f32,
                    p.z,
                )
            });
            let [a, b, c] = screen;
            let area = edge(a, b, c);
            if area.abs() < 1e-7 {
                continue;
            }
            let min = screen
                .iter()
                .copied()
                .fold(Vec3::splat(f32::INFINITY), Vec3::min);
            let max = screen
                .iter()
                .copied()
                .fold(Vec3::splat(f32::NEG_INFINITY), Vec3::max);
            for y in (min.y.floor().max(0.0) as u32)
                ..=(max.y.ceil().min((height - 1) as f32).max(0.0) as u32)
            {
                for x in (min.x.floor().max(0.0) as u32)
                    ..=(max.x.ceil().min((width - 1) as f32).max(0.0) as u32)
                {
                    let p = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                    let bary = Vec3::new(edge(b, c, p), edge(c, a, p), edge(a, b, p)) / area;
                    if bary.min_element() < -1e-5 {
                        continue;
                    }
                    let z = bary.dot(Vec3::new(a.z, b.z, c.z));
                    let index = (y * width + x) as usize;
                    if (0.0..=1.0).contains(&z) && z < depth[index] {
                        depth[index] = z;
                        image.put_pixel(x, y, color);
                    }
                }
            }
        }
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Geometry, Transform};

    #[test]
    fn color_transfer_matches_srgb_output() {
        assert_eq!(linear_to_srgb(0.0), 0);
        assert_eq!(linear_to_srgb(1.0), 255);
        assert_eq!(linear_to_srgb(0.5), 188);
        for channel in 0..=255 {
            assert_eq!(
                linear_to_srgb(srgb_to_linear(channel as f32 / 255.0)),
                channel as u8
            );
        }
    }
    #[test]
    fn actual_pixels_occlusion_and_animation() {
        let mut p = Project::default();
        let id = p.create("Box", Geometry::Cube).unwrap();
        p.objects.get_mut(&id).unwrap().transform.scale = Vec3::splat(4.0);
        let a = render_frame(&p, 0.0, 128, 128).unwrap();
        let colored = a.pixels().filter(|p| p.0 != [27, 30, 35]).count();
        assert!(colored > 100);
        let start = p.objects[&id].transform;
        p.keyframe(id, 0.0, start).unwrap();
        p.keyframe(
            id,
            2.0,
            Transform {
                position: Vec3::new(5.0, 0.0, 0.0),
                ..start
            },
        )
        .unwrap();
        let b = render_frame(&p, 2.0, 128, 128).unwrap();
        assert_ne!(a.as_raw(), b.as_raw());
    }
    #[test]
    fn triangle_pick_hits_real_geometry() {
        let mut p = Project::default();
        p.camera.eye = Vec3::new(0.0, 0.0, 5.0);
        p.camera.target = Vec3::ZERO;
        let id = p.create("Box", Geometry::Cube).unwrap();
        assert_eq!(pick(&p, &p.camera, 1.0, [0.0, 0.0], 0.0), Some(id));
        assert_eq!(pick(&p, &p.camera, 1.0, [0.9, 0.9], 0.0), None);
    }
    #[test]
    fn frame_memory_limit() {
        assert!(render_frame(&Project::default(), 0.0, 1920, 1920).is_err());
    }
    #[test]
    fn near_plane_clipping_remains_finite() {
        let p = clipped([
            Vec4::new(-0.1, -0.1, -0.1, 1.0),
            Vec4::new(0.5, -0.1, 0.5, 1.0),
            Vec4::new(0.0, 0.5, 0.5, 1.0),
        ]);
        assert!(p.len() >= 3);
        assert!(p.iter().all(|v| v.is_finite() && v.z >= -1e-6));
    }
}

//! Rust-only cinematic rasterization: shadow map, practical lights, surface detail and fog.
use glam::{Mat4, Vec3, Vec4};
use studio_core::{Environment, Material, Project, Result, Surface};

#[derive(Clone, Copy)]
struct Point {
    clip: Vec4,
    world: Vec3,
}
impl Point {
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            clip: self.clip.lerp(other.clip, t),
            world: self.world.lerp(other.world, t),
        }
    }
}

fn clip(points: [Point; 3]) -> Vec<Point> {
    let mut output = points.to_vec();
    for plane in 0..6 {
        let input = std::mem::take(&mut output);
        let Some(mut previous) = input.last().copied() else {
            break;
        };
        let mut previous_distance = super::distance(previous.clip, plane);
        for current in input {
            let d = super::distance(current.clip, plane);
            if (d >= 0.0) != (previous_distance >= 0.0) {
                output.push(previous.lerp(current, previous_distance / (previous_distance - d)));
            }
            if d >= 0.0 {
                output.push(current);
            }
            previous = current;
            previous_distance = d;
        }
    }
    output
}

fn raster(points: [Point; 3], width: u32, height: u32, mut pixel: impl FnMut(usize, f32, Vec3)) {
    let polygon = clip(points);
    for i in 1..polygon.len().saturating_sub(1) {
        let tri = [polygon[0], polygon[i], polygon[i + 1]];
        let screen = tri.map(|p| {
            let v = p.clip.truncate() / p.clip.w;
            Vec3::new(
                (v.x + 1.0) * 0.5 * width as f32,
                (1.0 - v.y) * 0.5 * height as f32,
                v.z,
            )
        });
        let [a, b, c] = screen;
        let area = super::edge(a, b, c);
        if area.abs() < 1e-7 {
            continue;
        }
        let min = screen
            .into_iter()
            .fold(Vec3::splat(f32::INFINITY), Vec3::min);
        let max = screen
            .into_iter()
            .fold(Vec3::splat(f32::NEG_INFINITY), Vec3::max);
        let x0 = min.x.floor().max(0.0) as u32;
        let x1 = max.x.ceil().min((width - 1) as f32).max(0.0) as u32;
        let y0 = min.y.floor().max(0.0) as u32;
        let y1 = max.y.ceil().min((height - 1) as f32).max(0.0) as u32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                let bary = Vec3::new(
                    super::edge(b, c, p),
                    super::edge(c, a, p),
                    super::edge(a, b, p),
                ) / area;
                if bary.min_element() < -1e-6 {
                    continue;
                }
                let z = bary.dot(Vec3::new(a.z, b.z, c.z));
                if !(0.0..=1.0).contains(&z) {
                    continue;
                }
                let w = bary / Vec3::new(tri[0].clip.w, tri[1].clip.w, tri[2].clip.w);
                let world = (tri[0].world * w.x + tri[1].world * w.y + tri[2].world * w.z)
                    / (w.x + w.y + w.z);
                pixel((y * width + x) as usize, z, world);
            }
        }
    }
}

struct Triangle {
    points: [Vec3; 3],
    normal: Vec3,
    material: Material,
}
struct Shadow {
    matrix: Mat4,
    depth: Vec<f32>,
    size: u32,
}
impl Shadow {
    fn new(triangles: &[Triangle], project: &Project, time: f32) -> Self {
        let camera = project.render_camera(time);
        let target = Vec3::new(camera.target.x, 1.0, camera.target.z);
        let light = project.light_direction.normalize();
        let up = if light.dot(Vec3::Z).abs() > 0.99 {
            Vec3::Y
        } else {
            Vec3::Z
        };
        let matrix = Mat4::orthographic_rh(-24.0, 24.0, -24.0, 24.0, 0.1, 150.0)
            * Mat4::look_at_rh(target + light * 60.0, target, up);
        let size = 768;
        let mut depth = vec![f32::INFINITY; (size * size) as usize];
        for tri in triangles {
            raster(
                tri.points.map(|world| Point {
                    clip: matrix * world.extend(1.0),
                    world,
                }),
                size,
                size,
                |i, z, _| {
                    depth[i] = depth[i].min(z);
                },
            );
        }
        Self {
            matrix,
            depth,
            size,
        }
    }
    fn visibility(&self, world: Vec3, normal: Vec3, light: Vec3) -> f32 {
        let p = self.matrix.project_point3(world);
        let x = ((p.x + 1.0) * 0.5 * self.size as f32) as i32;
        let y = ((1.0 - p.y) * 0.5 * self.size as f32) as i32;
        let bias = 0.0025 + 0.002 * (1.0 - normal.dot(light).max(0.0));
        let mut visible = 0.0;
        for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (x, y) = (x + dx, y + dy);
            if x < 0
                || y < 0
                || x >= self.size as i32
                || y >= self.size as i32
                || p.z - bias <= self.depth[(y * self.size as i32 + x) as usize]
            {
                visible += 0.25;
            }
        }
        visible
    }
}

fn surface(material: &Material, p: Vec3, normal: Vec3) -> f32 {
    match material.surface {
        Surface::Plain | Surface::Metal => 1.0,
        Surface::Brick => {
            let u = if normal.x.abs() > normal.z.abs() {
                p.z
            } else {
                p.x
            };
            let row = (p.y / 0.23).floor();
            let x = (u / 0.52 + row * 0.5).rem_euclid(1.0);
            let y = (p.y / 0.23).rem_euclid(1.0);
            if x < 0.045 || y < 0.08 {
                0.52
            } else {
                0.91 + 0.09 * (row * 17.1 + (u / 0.52).floor() * 3.7).sin()
            }
        }
        Surface::Stone => {
            let (u, v) = if normal.y.abs() > 0.6 {
                (p.x, p.z)
            } else {
                (p.x + p.z, p.y)
            };
            let row = (v / 0.65).floor();
            if (u / 0.9 + row * 0.5).rem_euclid(1.0) < 0.025 || (v / 0.65).rem_euclid(1.0) < 0.035 {
                0.55
            } else {
                0.94 + 0.06 * (u * 32.0 + v * 19.0).sin()
            }
        }
        Surface::Wood => {
            0.88 + 0.12
                * (p.y * 11.0 + (p.x + p.z) * 53.0 + ((p.x + p.z) * 8.0).sin())
                    .sin()
                    .abs()
        }
    }
}

fn lighting(p: Vec3, normal: Vec3, camera: Vec3, env: &Environment) -> Vec3 {
    let mut color = Vec3::from_array(env.ambient) * (0.65 + 0.35 * normal.y.max(0.0));
    for lamp in &env.lights {
        let delta = lamp.position - p;
        let d2 = delta.length_squared();
        if d2 > lamp.radius * lamp.radius {
            continue;
        }
        let direction = delta / d2.max(0.001).sqrt();
        let falloff =
            (1.0 - d2 / (lamp.radius * lamp.radius)).max(0.0).powi(2) * lamp.intensity / (1.0 + d2);
        let diffuse = normal.dot(direction).max(0.0);
        let halfway = (direction + (camera - p).normalize_or_zero()).normalize_or_zero();
        let specular = normal.dot(halfway).max(0.0).powi(32) * 0.12;
        color += Vec3::from_array(lamp.color) * falloff * (diffuse + specular);
    }
    color
}

pub fn render(project: &Project, time: f32, width: u32, height: u32) -> Result<image::RgbImage> {
    // Public entry point retains exactly the same validation and memory limits.
    project.validate()?;
    if width == 0
        || height == 0
        || width > 1920
        || height > 1920
        || u64::from(width) * u64::from(height) > 2_073_600
        || !time.is_finite()
        || time < 0.0
        || time > project.duration
    {
        return Err(studio_core::invalid(
            "cinematic frame exceeds time or memory budget",
        ));
    }
    let env = project
        .environment
        .as_ref()
        .ok_or_else(|| studio_core::invalid("missing environment"))?;
    let camera = project.render_camera(time);
    let matrix = camera.matrix(width as f32 / height as f32);
    let light = project.light_direction.normalize();
    let triangles: Vec<_> = project
        .objects
        .values()
        .flat_map(|object| {
            let matrix = project.world_matrix(object.id, time);
            let material = &object.material;
            object.geometry.mesh().into_iter().flat_map(move |mesh| {
                mesh.triangles.into_iter().map(move |tri| {
                    let points = tri.map(|i| matrix.transform_point3(mesh.vertices[i as usize]));
                    Triangle {
                        normal: (points[1] - points[0])
                            .cross(points[2] - points[0])
                            .normalize_or_zero(),
                        points,
                        material: material.clone(),
                    }
                })
            })
        })
        .collect();
    let shadow = Shadow::new(&triangles, project, time);
    let sky = Vec3::from_array(env.sky);
    let mut color = vec![sky; (width * height) as usize];
    let mut depth = vec![f32::INFINITY; color.len()];
    for tri in &triangles {
        let center = (tri.points[0] + tri.points[1] + tri.points[2]) / 3.0;
        let fill = lighting(center, tri.normal, camera.eye, env);
        let moon = Vec3::from_array(env.moon) * tri.normal.dot(light).max(0.0);
        let base = Vec3::from_array(tri.material.color);
        raster(
            tri.points.map(|world| Point {
                clip: matrix * world.extend(1.0),
                world,
            }),
            width,
            height,
            |i, z, p| {
                if z >= depth[i] {
                    return;
                }
                depth[i] = z;
                let visibility = shadow.visibility(p, tri.normal, light);
                let shade = surface(&tri.material, p, tri.normal);
                let fill = if tri.normal.y > 0.8 {
                    lighting(p, tri.normal, camera.eye, env)
                } else {
                    fill
                };
                let lit = base
                    * ((fill + moon * visibility) * shade
                        + Vec3::splat(tri.material.emission * 3.0));
                let fog = 1.0 - (-camera.eye.distance(p) * env.fog_density).exp();
                color[i] = lit.lerp(sky * 1.8, fog.min(0.92));
            },
        );
    }
    // Low-resolution separable bloom keeps frame memory bounded at full HD.
    let bw = width.div_ceil(8) as usize;
    let bh = height.div_ceil(8) as usize;
    let mut bloom = vec![Vec3::ZERO; bw * bh];
    for y in 0..height as usize {
        for x in 0..width as usize {
            bloom[(y / 8) * bw + x / 8] +=
                (color[y * width as usize + x] - Vec3::splat(0.9)).max(Vec3::ZERO) / 64.0;
        }
    }
    for horizontal in [true, false, true, false] {
        let source = bloom.clone();
        for y in 0..bh {
            for x in 0..bw {
                let mut sum = Vec3::ZERO;
                for offset in -3..=3 {
                    let xx = if horizontal {
                        (x as i32 + offset).clamp(0, bw as i32 - 1) as usize
                    } else {
                        x
                    };
                    let yy = if horizontal {
                        y
                    } else {
                        (y as i32 + offset).clamp(0, bh as i32 - 1) as usize
                    };
                    sum += source[yy * bw + xx] / 7.0;
                }
                bloom[y * bw + x] = sum;
            }
        }
    }
    let mut image = image::RgbImage::new(width, height);
    for (i, pixel) in image.pixels_mut().enumerate() {
        let x = i % width as usize;
        let y = i / width as usize;
        let c = color[i] + bloom[(y / 8) * bw + x / 8] * 0.32;
        let nx = (x as f32 / width as f32 - 0.5) * 2.0;
        let ny = (y as f32 / height as f32 - 0.5) * 2.0;
        let vignette = (1.0 - 0.12 * (nx * nx + ny * ny)).max(0.65);
        // Smooth highlight shoulder, then the same explicit sRGB transfer as the editor.
        let mapped = c / (c + Vec3::splat(0.8)) * vignette;
        *pixel = image::Rgb(mapped.to_array().map(super::linear_to_srgb));
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Geometry, PointLight};
    #[test]
    fn practical_light_changes_real_pixels_and_rejects_nonfinite_power() {
        let mut project = Project {
            environment: Some(Environment::default()),
            ..Default::default()
        };
        let id = project.create("Subject", Geometry::Cube).unwrap();
        project.objects.get_mut(&id).unwrap().transform.scale = Vec3::splat(3.0);
        let dark = super::super::render_frame(&project, 0.0, 64, 64).unwrap();
        project
            .environment
            .as_mut()
            .unwrap()
            .lights
            .push(PointLight {
                position: Vec3::new(2.0, 3.0, 3.0),
                color: [1.0, 0.4, 0.1],
                intensity: 30.0,
                radius: 12.0,
            });
        let warm = super::super::render_frame(&project, 0.0, 64, 64).unwrap();
        assert_ne!(dark.as_raw(), warm.as_raw());
        project.environment.as_mut().unwrap().lights[0].intensity = f32::NAN;
        assert!(project.validate().is_err());
    }
    #[test]
    fn shadow_map_occludes_ground_but_does_not_self_shadow_flat_faces() {
        let project = Project {
            light_direction: Vec3::Y,
            ..Default::default()
        };
        let points = [
            Vec3::new(-2.0, 1.0, -2.0),
            Vec3::new(2.0, 1.0, -2.0),
            Vec3::new(0.0, 1.0, 2.0),
        ];
        let triangle = Triangle {
            points,
            normal: Vec3::Y,
            material: Material::default(),
        };
        let shadow = Shadow::new(&[triangle], &project, 0.0);
        assert!(shadow.visibility(Vec3::ZERO, Vec3::Y, Vec3::Y) < 0.1);
        assert!(shadow.visibility(Vec3::Y, Vec3::Y, Vec3::Y) > 0.9);
        assert!(shadow.visibility(Vec3::X * 5.0, Vec3::Y, Vec3::Y) > 0.9);
    }
}

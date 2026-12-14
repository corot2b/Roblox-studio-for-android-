use crate::{Result, invalid};
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn validate(&self) -> Result<()> {
        if self.vertices.len() > 20_000 || self.triangles.len() > 40_000 {
            return Err(invalid("mesh exceeds geometry budget"));
        }
        if self.vertices.is_empty() || self.triangles.is_empty() {
            return Err(invalid("mesh is empty"));
        }
        for v in &self.vertices {
            if !v.is_finite() || v.abs().max_element() > 10_000.0 {
                return Err(invalid("non-finite or out-of-range vertex"));
            }
        }
        for t in &self.triangles {
            if t.iter().any(|&i| i as usize >= self.vertices.len()) {
                return Err(invalid("triangle index outside vertex array"));
            }
            let [a, b, c] = t.map(|i| self.vertices[i as usize]);
            if (b - a).cross(c - a).length_squared() < 1e-14 {
                return Err(invalid("degenerate triangle"));
            }
        }
        Ok(())
    }
    pub fn cube() -> Self {
        Self {
            vertices: vec![
                Vec3::new(-0.5, -0.5, -0.5),
                Vec3::new(0.5, -0.5, -0.5),
                Vec3::new(0.5, 0.5, -0.5),
                Vec3::new(-0.5, 0.5, -0.5),
                Vec3::new(-0.5, -0.5, 0.5),
                Vec3::new(0.5, -0.5, 0.5),
                Vec3::new(0.5, 0.5, 0.5),
                Vec3::new(-0.5, 0.5, 0.5),
            ],
            triangles: vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 4, 7],
                [0, 7, 3],
                [1, 2, 6],
                [1, 6, 5],
                [3, 7, 6],
                [3, 6, 2],
                [0, 1, 5],
                [0, 5, 4],
            ],
        }
    }
    pub fn sphere(segments: u32) -> Self {
        let n = segments.clamp(4, 48);
        let mut vertices = vec![Vec3::Y * 0.5];
        for row in 1..n {
            let theta = std::f32::consts::PI * row as f32 / n as f32;
            for col in 0..n * 2 {
                let phi = std::f32::consts::TAU * col as f32 / (n * 2) as f32;
                vertices.push(
                    Vec3::new(
                        theta.sin() * phi.cos(),
                        theta.cos(),
                        theta.sin() * phi.sin(),
                    ) * 0.5,
                );
            }
        }
        let bottom = vertices.len() as u32;
        vertices.push(-Vec3::Y * 0.5);
        let mut triangles = Vec::new();
        let width = n * 2;
        for col in 0..width {
            let next = (col + 1) % width;
            triangles.push([0, 1 + next, 1 + col]);
            for row in 0..n - 2 {
                let a = 1 + row * width + col;
                let b = 1 + row * width + next;
                triangles.push([a, b, a + width]);
                triangles.push([b, b + width, a + width]);
            }
            triangles.push([
                bottom,
                1 + (n - 2) * width + col,
                1 + (n - 2) * width + next,
            ]);
        }
        Self {
            vertices,
            triangles,
        }
    }
    /// Extrude one triangular face, retaining a closed wall around its three edges.
    pub fn extrude(&mut self, face: usize, distance: f32) -> Result<()> {
        if !distance.is_finite() || distance.abs() < 0.001 || distance.abs() > 100.0 {
            return Err(invalid("extrusion distance must be 0.001–100 units"));
        }
        let tri = *self
            .triangles
            .get(face)
            .ok_or_else(|| invalid("face not found"))?;
        let [a, b, c] = tri.map(|i| self.vertices[i as usize]);
        let normal = (b - a).cross(c - a).normalize();
        let mut next = self.clone();
        let start = next.vertices.len() as u32;
        next.vertices
            .extend([a, b, c].map(|v| v + normal * distance));
        next.triangles[face] = [start, start + 1, start + 2];
        for i in 0..3 {
            let j = (i + 1) % 3;
            next.triangles.extend([
                [tri[i], tri[j], start + j as u32],
                [tri[i], start + j as u32, start + i as u32],
            ]);
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
}

pub fn terrain(size: u32, seed: u32, height: f32) -> Result<Mesh> {
    if !(2..=64).contains(&size) || !height.is_finite() || !(0.0..=30.0).contains(&height) {
        return Err(invalid("terrain size 2–64, height 0–30"));
    }
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for z in 0..=size {
        for x in 0..=size {
            let xf = x as f32;
            let zf = z as f32;
            let phase = (seed % 997) as f32;
            let y = ((xf * 0.23 + phase).sin() * (zf * 0.19 + phase).cos()
                + 0.3 * (xf * 0.61 + zf * 0.37).sin())
                * height;
            vertices.push(Vec3::new(xf - size as f32 / 2.0, y, zf - size as f32 / 2.0));
        }
    }
    for z in 0..size {
        for x in 0..size {
            let a = z * (size + 1) + x;
            let b = a + size + 1;
            triangles.extend([[a, b, a + 1], [a + 1, b, b + 1]]);
        }
    }
    let mesh = Mesh {
        vertices,
        triangles,
    };
    mesh.validate()?;
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primitives_and_extrusion_are_valid() {
        let mut m = Mesh::cube();
        m.validate().unwrap();
        m.extrude(0, 0.5).unwrap();
        assert_eq!(m.triangles.len(), 18);
        Mesh::sphere(12).validate().unwrap();
    }
    #[test]
    fn rejects_nonfinite_and_bad_indices() {
        let mut m = Mesh::cube();
        m.vertices[0].x = f32::NAN;
        assert!(m.validate().is_err());
        m.vertices[0] = Vec3::ZERO;
        m.triangles[0][0] = 999;
        assert!(m.validate().is_err());
    }
    #[test]
    fn seeded_terrain_is_reproducible() {
        assert_eq!(terrain(16, 7, 3.0).unwrap(), terrain(16, 7, 3.0).unwrap());
        assert_ne!(terrain(16, 7, 3.0).unwrap(), terrain(16, 8, 3.0).unwrap());
    }
}

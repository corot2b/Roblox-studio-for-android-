//! A complete editable production scene rendered by the studio's own Rust engine.
use glam::{Quat, Vec3};
use std::{fs, path::PathBuf};
use studio_core::{Environment, Geometry, PointLight, Project, Surface, Transform, geometry::Mesh};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
const BLUE: [f32; 3] = [0.025, 0.24, 0.68];
const SKIN: [f32; 3] = [0.68, 0.39, 0.20];
const BLACK: [f32; 3] = [0.012, 0.018, 0.026];
const GOLD: [f32; 3] = [0.36, 0.21, 0.07];

fn bevel() -> Mesh {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let values = [-0.5, -0.4, 0.4, 0.5];
    for (axis, sign) in [
        (0, -1.0),
        (0, 1.0),
        (1, -1.0),
        (1, 1.0),
        (2, -1.0),
        (2, 1.0),
    ] {
        let start = vertices.len() as u32;
        for &a in &values {
            for &b in &values {
                let p = match axis {
                    0 => v(sign * 0.5, a, b),
                    1 => v(a, sign * 0.5, b),
                    _ => v(a, b, sign * 0.5),
                };
                let inner = p.clamp(Vec3::splat(-0.4), Vec3::splat(0.4));
                vertices.push(inner + (p - inner).normalize() * 0.1);
            }
        }
        for a in 0..3 {
            for b in 0..3 {
                let i = start + a * 4 + b;
                let mut face = [[i, i + 4, i + 1], [i + 1, i + 4, i + 5]];
                let outward = if axis == 1 { -sign } else { sign };
                if outward < 0.0 {
                    for tri in &mut face {
                        tri.swap(1, 2);
                    }
                }
                triangles.extend(face);
            }
        }
    }
    Mesh {
        vertices,
        triangles,
    }
}

struct Set {
    p: Project,
    rounded: Mesh,
}
impl Set {
    fn new() -> Self {
        Self {
            p: Project {
                name: "The Last Light".into(),
                duration: 60.0,
                fps: 30,
                environment: Some(Environment::default()),
                ..Default::default()
            },
            rounded: bevel(),
        }
    }
    fn part(&mut self, name: &str, pos: Vec3, size: Vec3, color: [f32; 3], rounded: bool) -> u32 {
        let geo = if rounded {
            Geometry::Mesh {
                mesh: self.rounded.clone(),
            }
        } else {
            Geometry::Cube
        };
        let id = self.p.create(name, geo).unwrap();
        let o = self.p.objects.get_mut(&id).unwrap();
        o.transform = Transform {
            position: pos,
            scale: size,
            ..Default::default()
        };
        o.material.color = color;
        id
    }
    fn cube(&mut self, name: &str, pos: Vec3, size: Vec3, color: [f32; 3]) -> u32 {
        self.part(name, pos, size, color, false)
    }
    fn round(&mut self, name: &str, pos: Vec3, size: Vec3, color: [f32; 3]) -> u32 {
        self.part(name, pos, size, color, true)
    }
    fn surface(&mut self, id: u32, surface: Surface) {
        self.p.objects.get_mut(&id).unwrap().material.surface = surface;
    }
    fn emission(&mut self, id: u32, e: f32) {
        self.p.objects.get_mut(&id).unwrap().material.emission = e;
    }
    fn rotate(&mut self, id: u32, rotation: Quat) {
        self.p.objects.get_mut(&id).unwrap().transform.rotation = rotation;
    }
    fn parent(&mut self, id: u32, parent: u32) {
        self.p.objects.get_mut(&id).unwrap().parent = Some(parent);
    }
    fn sphere(&mut self, name: &str, pos: Vec3, size: Vec3, color: [f32; 3]) -> u32 {
        let id = self.p.create(name, Geometry::Sphere).unwrap();
        let o = self.p.objects.get_mut(&id).unwrap();
        o.transform.position = pos;
        o.transform.scale = size;
        o.material.color = color;
        id
    }
    fn beam(&mut self, name: &str, a: Vec3, b: Vec3, width: f32, color: [f32; 3]) -> u32 {
        let id = self.round(name, (a + b) * 0.5, v(width, a.distance(b), width), color);
        self.rotate(id, Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()));
        id
    }
    fn group(&mut self, name: &str, pos: Vec3) -> u32 {
        let id = self.p.create(name, Geometry::Group).unwrap();
        self.p.objects.get_mut(&id).unwrap().transform.position = pos;
        id
    }
    fn lamp(&mut self, x: f32, z: f32, on: bool) {
        let dark = [0.032, 0.046, 0.052];
        self.round(
            "cast iron lamp foot",
            v(x, 0.23, z),
            v(0.6, 0.45, 0.6),
            dark,
        );
        self.round("fluted lamp pole", v(x, 2.15, z), v(0.16, 3.9, 0.16), dark);
        for h in [0.5, 3.7, 4.1] {
            self.round("brass lamp collar", v(x, h, z), v(0.24, 0.12, 0.24), GOLD);
        }
        self.round("lantern base", v(x, 4.17, z), v(0.68, 0.13, 0.68), dark);
        let pane = self.round(
            "warm lantern glass",
            v(x, 4.51, z),
            v(0.48, 0.6, 0.48),
            if on {
                [1.0, 0.66, 0.22]
            } else {
                [0.065, 0.10, 0.13]
            },
        );
        if on {
            self.emission(pane, 1.0);
        }
        for dx in [-0.27, 0.27] {
            for dz in [-0.27, 0.27] {
                self.beam(
                    "lantern mullion",
                    v(x + dx, 4.2, z + dz),
                    v(x + dx, 4.85, z + dz),
                    0.045,
                    GOLD,
                );
            }
        }
        self.round(
            "lantern copper cap",
            v(x, 4.88, z),
            v(0.78, 0.18, 0.78),
            GOLD,
        );
        self.sphere("lamp finial", v(x, 5.07, z), v(0.18, 0.27, 0.18), GOLD);
        if on {
            self.p
                .environment
                .as_mut()
                .unwrap()
                .lights
                .push(PointLight {
                    position: v(x, 4.4, z),
                    color: [1.0, 0.56, 0.21],
                    intensity: 22.0,
                    radius: 9.0,
                });
        }
    }
    fn house(&mut self, x: f32, z: f32, index: usize) {
        let color = [
            [0.24, 0.12, 0.09],
            [0.18, 0.25, 0.26],
            [0.34, 0.24, 0.13],
            [0.20, 0.17, 0.29],
        ][index % 4];
        let id = self.cube(
            "masonry shop and home",
            v(x, 2.7, z),
            v(5.0, 5.4, 5.8),
            color,
        );
        self.surface(id, Surface::Brick);
        let inward = if x > 0.0 { -1.0 } else { 1.0 };
        let front = x + inward * 2.54;
        self.cube(
            "stone foundation",
            v(x, 0.35, z),
            v(5.12, 0.6, 5.95),
            [0.24, 0.27, 0.28],
        );
        self.cube(
            "cream cornice",
            v(x, 5.32, z),
            v(5.25, 0.22, 6.0),
            [0.55, 0.48, 0.35],
        );
        let gable = Mesh {
            vertices: vec![
                v(-2.5, 0.0, -2.9),
                v(2.5, 0.0, -2.9),
                v(0.0, 1.3, -2.9),
                v(-2.5, 0.0, 2.9),
                v(2.5, 0.0, 2.9),
                v(0.0, 1.3, 2.9),
            ],
            triangles: vec![
                [0, 2, 1],
                [3, 4, 5],
                [0, 1, 4],
                [0, 4, 3],
                [0, 3, 5],
                [0, 5, 2],
                [1, 2, 5],
                [1, 5, 4],
            ],
        };
        let id = self
            .p
            .create("closed masonry gable", Geometry::Mesh { mesh: gable })
            .unwrap();
        let object = self.p.objects.get_mut(&id).unwrap();
        object.transform.position = v(x, 5.4, z);
        object.material.color = color;
        object.material.surface = Surface::Brick;
        let sign = self.cube(
            "shop signboard",
            v(front + inward * 0.12, 2.49, z - 0.95),
            v(0.13, 0.34, 2.62),
            [0.025, 0.08, 0.07],
        );
        self.surface(sign, Surface::Wood);
        self.letters(
            if index % 2 == 0 { "CAFE" } else { "INN" },
            v(front + inward * 0.205, 2.60, z - 1.95),
            inward,
        );
        for dz in [-1.7, 0.0, 1.7] {
            self.cube(
                "upper window stone frame",
                v(front, 3.9, z + dz),
                v(0.12, 1.35, 1.05),
                [0.50, 0.43, 0.32],
            );
            let glass = self.cube(
                "inhabited warm upstairs window",
                v(front + inward * 0.07, 3.9, z + dz),
                v(0.04, 1.10, 0.84),
                [0.9, 0.51, 0.18],
            );
            self.emission(glass, 0.42);
            self.cube(
                "window crossbar",
                v(front + inward * 0.10, 3.9, z + dz),
                v(0.06, 0.06, 0.9),
                [0.13, 0.10, 0.08],
            );
            self.cube(
                "window central mullion",
                v(front + inward * 0.1, 3.9, z + dz),
                v(0.06, 1.12, 0.045),
                [0.13, 0.10, 0.08],
            );
            self.cube(
                "window sill",
                v(front + inward * 0.14, 3.28, z + dz),
                v(0.3, 0.12, 1.22),
                [0.52, 0.43, 0.30],
            );
        }
        let door = self.cube(
            "paneled oak door",
            v(front + inward * 0.05, 1.35, z + 1.7),
            v(0.12, 2.4, 0.95),
            [0.16, 0.09, 0.045],
        );
        self.surface(door, Surface::Wood);
        self.sphere(
            "brass door handle",
            v(front + inward * 0.16, 1.25, z + 1.40),
            v(0.10, 0.10, 0.10),
            GOLD,
        );
        for dz in [-1.75, -0.25] {
            self.cube(
                "shopfront frame",
                v(front, 1.6, z + dz),
                v(0.18, 1.85, 1.25),
                [0.11, 0.17, 0.15],
            );
            let glass = self.cube(
                "shop display window",
                v(front + inward * 0.11, 1.6, z + dz),
                v(0.045, 1.58, 1.06),
                [0.69, 0.39, 0.12],
            );
            self.emission(glass, 0.23);
            for shelf in [1.17, 1.64] {
                self.cube(
                    "display shelf",
                    v(front + inward * 0.15, shelf, z + dz),
                    v(0.06, 0.06, 1.04),
                    [0.15, 0.11, 0.06],
                );
                for j in 0..3 {
                    self.round(
                        "shop display jars",
                        v(
                            front + inward * 0.17,
                            shelf + 0.13,
                            z + dz + (j as f32 - 1.0) * 0.28,
                        ),
                        v(0.07, 0.21, 0.14),
                        [0.40, 0.23 + 0.1 * j as f32, 0.10],
                    );
                }
            }
        }
        for stripe in 0..10 {
            let awning = self.cube(
                "striped canvas awning",
                v(
                    front + inward * 0.58,
                    2.85,
                    z - 0.9 + stripe as f32 * 0.31 - 1.4,
                ),
                v(1.1, 0.12, 0.30),
                if stripe % 2 == 0 {
                    [0.38, 0.12, 0.09]
                } else {
                    [0.75, 0.63, 0.40]
                },
            );
            self.rotate(awning, Quat::from_rotation_z(inward * 0.16));
        }
        for side in [-1.0, 1.0] {
            let roof = self.cube(
                "slate gable roof",
                v(x + side * 1.4, 6.05, z),
                v(3.2, 0.18, 6.2),
                [0.07, 0.10, 0.13],
            );
            self.rotate(roof, Quat::from_rotation_z(-side * 0.48));
            for row in 0..5 {
                self.beam(
                    "roof slate seam",
                    v(
                        x + side * (0.12 + row as f32 * 0.57),
                        6.72 - row as f32 * 0.30,
                        z - 3.1,
                    ),
                    v(
                        x + side * (0.12 + row as f32 * 0.57),
                        6.72 - row as f32 * 0.30,
                        z + 3.1,
                    ),
                    0.035,
                    [0.11, 0.14, 0.17],
                );
            }
        }
        let chimney = self.cube(
            "brick chimney",
            v(x + 1.3, 6.6, z - 1.9),
            v(0.65, 1.8, 0.75),
            [0.22, 0.12, 0.09],
        );
        self.surface(chimney, Surface::Brick);
        self.cube(
            "chimney cap",
            v(x + 1.3, 7.54, z - 1.9),
            v(0.84, 0.15, 0.94),
            [0.25, 0.25, 0.23],
        );
    }
    fn letters(&mut self, word: &str, origin: Vec3, inward: f32) {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for (letter, ch) in word.chars().enumerate() {
            let glyph = match ch {
                'C' => [0b111, 0b100, 0b100, 0b100, 0b111],
                'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
                'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
                'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
                'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
                _ => [0b101, 0b111, 0b111, 0b101, 0b101],
            };
            for (row, bits) in glyph.into_iter().enumerate() {
                for column in 0..3 {
                    if bits & (1 << (2 - column)) == 0 {
                        continue;
                    }
                    let mesh = Mesh::cube();
                    let base = vertices.len() as u32;
                    let offset = v(
                        0.0,
                        -(row as f32) * 0.045,
                        (letter * 4 + column) as f32 * 0.115 * inward,
                    );
                    vertices.extend(
                        mesh.vertices
                            .into_iter()
                            .map(|p| origin + offset + p * v(0.018, 0.035, 0.085)),
                    );
                    triangles.extend(mesh.triangles.into_iter().map(|t| t.map(|i| i + base)));
                }
            }
        }
        let id = self
            .p
            .create(
                "dimensional shop lettering",
                Geometry::Mesh {
                    mesh: Mesh {
                        vertices,
                        triangles,
                    },
                },
            )
            .unwrap();
        self.p.objects.get_mut(&id).unwrap().material.color = [0.92, 0.65, 0.26];
        self.emission(id, 0.12);
    }
    fn town(&mut self, shot: usize, progress: f32) {
        let ground = self.cube(
            "wet cobbled street",
            v(0.0, -0.17, -5.0),
            v(38.0, 0.28, 65.0),
            [0.075, 0.10, 0.13],
        );
        self.surface(ground, Surface::Stone);
        for side in [-1.0, 1.0] {
            let pavement = self.cube(
                "raised stone sidewalk",
                v(side * 4.45, 0.015, -5.0),
                v(3.0, 0.15, 58.0),
                [0.23, 0.27, 0.29],
            );
            self.surface(pavement, Surface::Stone);
            self.cube(
                "curb",
                v(side * 3.0, 0.08, -5.0),
                v(0.2, 0.25, 58.0),
                [0.35, 0.37, 0.35],
            );
            for (index, z) in [-18.0, -10.5, -3.0, 4.5, 12.0].into_iter().enumerate() {
                self.house(side * 8.1, z, index);
            }
            for z in [-17.0, -6.0, 6.0, 17.0] {
                let on = shot >= 6
                    || (side > 0.0 && z == -6.0)
                    || (shot == 5 && progress > 0.35 + (z + 17.0) / 90.0)
                    || (shot == 0 && z >= 6.0 && progress < if side > 0.0 { 0.45 } else { 0.75 });
                self.lamp(side * 3.7, z, on);
            }
            // Bench with visible slats, iron legs and a bin outside the shop.
            for row in 0..4 {
                let id = self.cube(
                    "bench wood seat slat",
                    v(side * 4.5, 0.62, 2.0 + row as f32 * 0.13),
                    v(1.6, 0.10, 0.105),
                    [0.24, 0.13, 0.055],
                );
                self.surface(id, Surface::Wood);
            }
            for h in [0.93, 1.16] {
                self.cube(
                    "bench backrest",
                    v(side * 4.5, h, 2.52),
                    v(1.6, 0.18, 0.09),
                    [0.24, 0.13, 0.055],
                );
            }
            for dx in [-0.65, 0.65] {
                self.beam(
                    "bench leg",
                    v(side * 4.5 + dx, 0.12, 2.1),
                    v(side * 4.5 + dx, 0.65, 2.3),
                    0.10,
                    BLACK,
                );
            }
            self.round(
                "street litter bin",
                v(side * 4.8, 0.52, -1.0),
                v(0.62, 0.85, 0.62),
                [0.035, 0.085, 0.065],
            );
            for z in [-14.0, 10.0] {
                let x = side * 5.25;
                self.beam(
                    "tree trunk",
                    v(x, 0.1, z),
                    v(x + 0.12, 3.8, z),
                    0.32,
                    [0.12, 0.07, 0.035],
                );
                for (dx, dy, dz) in [(-0.7, 3.7, 0.1), (0.5, 4.2, 0.0), (0.1, 3.9, 0.6)] {
                    self.sphere(
                        "layered town tree foliage",
                        v(x + dx, dy, z + dz),
                        v(2.1, 2.0, 2.1),
                        [0.065, 0.15, 0.10],
                    );
                }
            }
        }
        for z in [-20.0, -12.0, -4.0, 4.0, 12.0] {
            self.cube(
                "road center dash",
                v(0.0, -0.018, z),
                v(0.11, 0.012, 2.0),
                [0.56, 0.47, 0.27],
            );
        }
        let hall = self.cube(
            "town hall at end of connected street",
            v(0.0, 3.2, -29.0),
            v(12.5, 6.4, 5.0),
            [0.20, 0.20, 0.22],
        );
        self.surface(hall, Surface::Brick);
        self.cube(
            "town hall cornice",
            v(0.0, 6.4, -29.0),
            v(12.9, 0.25, 5.4),
            [0.43, 0.39, 0.32],
        );
        let tower = self.cube(
            "clock tower",
            v(0.0, 7.5, -29.0),
            v(3.6, 4.0, 4.0),
            [0.22, 0.21, 0.20],
        );
        self.surface(tower, Surface::Brick);
        self.round(
            "clock tower roof",
            v(0.0, 9.65, -29.0),
            v(4.0, 0.38, 4.4),
            [0.055, 0.08, 0.105],
        );
        self.sphere(
            "clock ivory dial",
            v(0.0, 8.0, -26.95),
            v(1.65, 1.65, 0.09),
            [0.76, 0.71, 0.55],
        );
        self.beam(
            "clock minute hand",
            v(0.0, 8.0, -26.88),
            v(0.0, 8.60, -26.88),
            0.045,
            BLACK,
        );
        self.beam(
            "clock hour hand",
            v(0.0, 8.0, -26.87),
            v(0.43, 8.17, -26.87),
            0.065,
            BLACK,
        );
        for dx in [-4.4, -2.3, 2.3, 4.4] {
            for y in [1.6, 4.5] {
                self.cube(
                    "town hall window frame",
                    v(dx, y, -26.45),
                    v(1.1, 1.6, 0.16),
                    [0.39, 0.38, 0.33],
                );
                let pane = self.cube(
                    "town hall lit window",
                    v(dx, y, -26.34),
                    v(0.85, 1.33, 0.06),
                    [0.75, 0.43, 0.16],
                );
                self.emission(pane, 0.3);
            }
        }
        let door = self.cube(
            "town hall oak double door",
            v(0.0, 1.65, -26.42),
            v(2.0, 3.15, 0.18),
            [0.12, 0.075, 0.04],
        );
        self.surface(door, Surface::Wood);
        // Curated props rather than empty foreground.
        for z in [-8.0, -7.35, -6.7] {
            self.cube(
                "cafe crate",
                v(-4.8, 0.36, z),
                v(0.65, 0.65, 0.55),
                [0.28, 0.16, 0.07],
            );
        }
        let moon = self.sphere(
            "moon through the haze",
            v(-14.0, 24.0, -43.0),
            Vec3::splat(3.0),
            [0.51, 0.66, 0.86],
        );
        self.emission(moon, 0.7);
    }
    fn actor(&mut self, name: &str, pos: Vec3, old: bool, expression: usize, walk: f32) -> u32 {
        let root = self.group(name, pos);
        let first = self.p.next_id;
        let coat = if old { [0.12, 0.19, 0.12] } else { BLUE };
        let pants = if old {
            [0.09, 0.10, 0.075]
        } else {
            [0.025, 0.045, 0.075]
        };
        self.round("hoodie torso", v(0.0, 1.48, 0.0), v(1.05, 1.03, 0.61), coat);
        self.round(
            "hood folded behind neck",
            v(0.0, 1.99, -0.12),
            v(0.80, 0.24, 0.66),
            coat,
        );
        self.round(
            "hoodie kangaroo pocket",
            v(0.0, 1.24, 0.32),
            v(0.65, 0.28, 0.055),
            coat.map(|c| c * 0.8),
        );
        for dx in [-0.17, 0.17] {
            self.beam(
                "hoodie drawstring",
                v(dx, 1.98, 0.33),
                v(dx * 0.8, 1.6, 0.36),
                0.025,
                [0.65, 0.72, 0.77],
            );
        }
        let skin = if old { [0.54, 0.35, 0.23] } else { SKIN };
        self.round(
            "rounded block head",
            v(0.0, 2.42, 0.01),
            v(0.86, 0.87, 0.76),
            skin,
        );
        for side in [-1.0, 1.0] {
            self.round("ear", v(side * 0.44, 2.37, 0.02), v(0.14, 0.24, 0.17), skin);
            let arm = self.group("shoulder joint", v(side * 0.71, 1.90, 0.0));
            self.parent(arm, root);
            self.rotate(
                arm,
                Quat::from_rotation_x(if old { -0.75 } else { walk * side * 0.45 }),
            );
            let sleeve = self.round("sleeve", v(0.0, -0.32, 0.0), v(0.37, 0.73, 0.46), coat);
            self.parent(sleeve, arm);
            let cuff = self.round(
                "ribbed cuff",
                v(0.0, -0.70, 0.0),
                v(0.38, 0.13, 0.47),
                coat.map(|c| c * 0.73),
            );
            self.parent(cuff, arm);
            let hand = self.round("block hand", v(0.0, -0.84, 0.0), v(0.34, 0.28, 0.38), skin);
            self.parent(hand, arm);
            let leg = self.group("hip joint", v(side * 0.27, 1.02, 0.0));
            self.parent(leg, root);
            self.rotate(leg, Quat::from_rotation_x(-walk * side * 0.36));
            let trouser = self.round(
                "trouser leg",
                v(0.0, -0.42, 0.0),
                v(0.43, 0.83, 0.47),
                pants,
            );
            self.parent(trouser, leg);
            let shoe = self.round(
                "shoe",
                v(0.0, -0.86, 0.095),
                v(0.46, 0.27, 0.67),
                if old {
                    [0.075, 0.045, 0.025]
                } else {
                    [0.58, 0.64, 0.69]
                },
            );
            self.parent(shoe, leg);
            let sole = self.round(
                "shoe sole",
                v(0.0, -0.97, 0.105),
                v(0.48, 0.08, 0.68),
                [0.14, 0.17, 0.18],
            );
            self.parent(sole, leg);
            if !old {
                for z in [0.10, 0.18, 0.26] {
                    let lace = self.cube(
                        "shoe lace",
                        v(0.0, -0.735, z),
                        v(0.24, 0.018, 0.025),
                        [0.72, 0.77, 0.78],
                    );
                    self.parent(lace, leg);
                }
            }
            let eye_size = if expression == 2 { 0.10 } else { 0.075 };
            self.round(
                "eye",
                v(side * 0.18, 2.43, 0.398),
                v(eye_size, 0.14, 0.025),
                BLACK,
            );
            self.round(
                "eye catchlight",
                v(side * 0.18 - 0.012, 2.465, 0.415),
                v(0.022, 0.035, 0.008),
                [0.85, 0.90, 0.90],
            );
            let brow = self.round(
                "expressive brow",
                v(side * 0.18, 2.61, 0.402),
                v(0.18, 0.036, 0.035),
                BLACK,
            );
            self.rotate(
                brow,
                Quat::from_rotation_z(if expression == 0 {
                    side * 0.20
                } else if expression == 2 {
                    side * 0.42
                } else {
                    -side * 0.08
                }),
            );
        }
        // Static narration mouth: worried, relieved smile or round shock.
        if expression == 2 {
            self.round(
                "shocked mouth",
                v(0.0, 2.19, 0.408),
                v(0.105, 0.13, 0.025),
                BLACK,
            );
        } else {
            for i in 0..5 {
                let x = (i as f32 - 2.0) * 0.044;
                let y = 2.19
                    + if expression == 1 {
                        8.0 * x * x
                    } else {
                        -8.0 * x * x
                    };
                self.round("mouth curve", v(x, y, 0.409), v(0.05, 0.027, 0.025), BLACK);
            }
        }
        if old {
            self.round(
                "gray beard",
                v(0.0, 2.04, 0.26),
                v(0.65, 0.14, 0.46),
                [0.38, 0.40, 0.38],
            );
            self.round(
                "ranger cap crown",
                v(0.0, 2.86, -0.01),
                v(0.91, 0.24, 0.79),
                [0.10, 0.16, 0.10],
            );
            self.round(
                "ranger cap brim",
                v(0.0, 2.78, 0.35),
                v(0.97, 0.08, 0.65),
                [0.075, 0.115, 0.07],
            );
            for i in 0..3 {
                self.round(
                    "brass coat buttons",
                    v(0.0, 1.26 + i as f32 * 0.22, 0.327),
                    v(0.06, 0.06, 0.025),
                    GOLD,
                );
            }
        } else {
            self.round(
                "dark layered hair crown",
                v(0.0, 2.83, -0.04),
                v(0.93, 0.25, 0.78),
                BLACK,
            );
            for i in 0..9 {
                let x = (i as f32 - 4.0) * 0.1;
                let lock = self.round(
                    "separate swept hair lock",
                    v(x, 2.86 + (i as f32 * 1.7).sin() * 0.065, 0.24),
                    v(0.15, 0.23, 0.45),
                    [0.018 + 0.003 * (i % 3) as f32, 0.025, 0.036],
                );
                self.rotate(lock, Quat::from_rotation_z(-0.38 + (i as f32 * 0.13)));
            }
            for side in [-1.0, 1.0] {
                self.round(
                    "hair sideburn",
                    v(side * 0.415, 2.65, -0.015),
                    v(0.1, 0.36, 0.56),
                    BLACK,
                );
            }
            self.round(
                "canvas backpack",
                v(0.0, 1.51, -0.48),
                v(0.82, 0.82, 0.38),
                [0.025, 0.07, 0.13],
            );
            for dx in [-0.36, 0.36] {
                self.beam(
                    "backpack strap",
                    v(dx, 1.95, 0.31),
                    v(dx, 1.07, 0.30),
                    0.065,
                    [0.035, 0.085, 0.14],
                );
            }
        }
        let last = self.p.next_id;
        for id in first..last {
            if self.p.objects[&id].parent.is_none() {
                self.parent(id, root);
            }
        }
        root
    }
    fn bird(&mut self, pos: Vec3) {
        self.sphere(
            "tiny robin body",
            pos,
            v(0.28, 0.30, 0.35),
            [0.26, 0.105, 0.035],
        );
        self.sphere(
            "robin red breast",
            pos + v(0.0, -0.015, 0.12),
            v(0.22, 0.23, 0.14),
            [0.58, 0.14, 0.045],
        );
        self.sphere(
            "robin head",
            pos + v(0.0, 0.16, 0.07),
            v(0.22, 0.22, 0.23),
            [0.17, 0.12, 0.055],
        );
        self.round(
            "robin beak",
            pos + v(0.0, 0.16, 0.22),
            v(0.06, 0.055, 0.12),
            GOLD,
        );
        for side in [-1.0, 1.0] {
            self.sphere(
                "robin eye",
                pos + v(side * 0.09, 0.19, 0.12),
                Vec3::splat(0.032),
                BLACK,
            );
        }
    }
}

fn scene(shot: usize, progress: f32, elapsed: f32) -> Project {
    let mut set = Set::new();
    set.town(shot, progress);
    if shot == 7 {
        let env = set.p.environment.as_mut().unwrap();
        env.sky = [0.14, 0.12, 0.10];
        env.ambient = [0.24, 0.24, 0.21];
        env.moon = [0.68, 0.54, 0.32];
        set.p.light_direction = v(0.4, 1.0, -0.2).normalize();
    }
    let walk = if shot == 2 || shot == 3 {
        (elapsed * std::f32::consts::TAU / 0.65).sin()
    } else {
        0.0
    };
    let kai = if shot < 2 {
        v(0.6, 0.11, 0.0)
    } else if shot == 2 {
        v(0.6, 0.11, -progress * 2.5)
    } else if shot == 3 {
        v(0.6, 0.11, -2.5 - progress * 2.0)
    } else {
        v(0.3, 0.11, -4.5)
    };
    let root = set.actor(
        "Kai - gamer_kai blue hoodie",
        kai,
        false,
        if shot >= 5 && shot != 6 {
            1
        } else if shot == 6 {
            2
        } else {
            0
        },
        walk,
    );
    if shot == 2 || shot == 3 {
        set.rotate(root, Quat::from_rotation_y(std::f32::consts::PI));
    }
    let float = 0.35 + 0.035 * (elapsed * 1.8).sin();
    if shot >= 4 {
        let lamplighter = set.actor("Lamplighter - ranger", v(2.25, float, -6.0), true, 1, 0.0);
        set.bird(if shot == 7 {
            v(3.7, 5.36, -6.0)
        } else {
            v(1.54, 1.58 + float, -5.40)
        });
        if shot == 5 {
            let shoulder = set
                .p
                .objects
                .values()
                .find(|o| {
                    o.parent == Some(lamplighter)
                        && o.name == "shoulder joint"
                        && o.transform.position.x > 0.0
                })
                .unwrap()
                .id;
            let reach = Quat::from_rotation_arc(-Vec3::Y, v(0.74, -0.06, 0.10).normalize());
            let anticipation = (progress / 0.24).clamp(0.0, 1.0);
            let anticipation = anticipation * anticipation * (3.0 - 2.0 * anticipation);
            let rotation = Quat::from_rotation_x(-0.75).slerp(reach, anticipation);
            set.rotate(shoulder, rotation);
            let hand = set
                .p
                .world_matrix(shoulder, 0.0)
                .transform_point3(v(0.0, -0.84, 0.0));
            let wrench_tip = v(3.7, 1.95, -5.90);
            set.beam(
                "repair wrench handle",
                hand,
                hand.lerp(wrench_tip, anticipation.max(0.15)),
                0.075,
                [0.44, 0.48, 0.50],
            );
            set.round(
                "lamp maintenance access plate",
                v(3.7, 1.95, -5.90),
                v(0.24, 0.42, 0.04),
                GOLD,
            );
        }
    }
    let ease = progress * progress * (3.0 - 2.0 * progress);
    let (eye, target, fov) = match shot {
        0 => (
            v(1.5 - ease * 0.6, 13.5 - ease * 1.5, 21.0 - ease * 3.0),
            v(0.0, 2.0, -6.0),
            48.0,
        ),
        1 => (
            kai + v(2.0 - ease * 0.6, 2.7, 5.5 - ease * 0.5),
            kai + v(0.0, 2.1, 0.0),
            40.0,
        ),
        2 => (kai + v(3.8, 2.2, 5.5), kai + v(0.0, 1.6, -0.3), 46.0),
        3 => (kai + v(-1.5, 3.0, 6.0 - ease), v(1.7, 2.2, -6.0), 46.0),
        4 => (v(0.4 + ease * 0.3, 3.3, 3.4), v(1.6, 2.0, -5.6), 43.0),
        5 => (v(3.2, 2.9, -0.6 - ease * 0.3), v(2.65, 2.05, -5.7), 46.0),
        6 => (v(3.6, 0.9, -3.0), v(2.25, 0.65, -6.0), 35.0),
        _ => (
            v(1.5, 6.0 + ease * 3.0, 9.0 + ease * 4.0),
            v(1.0, 2.1, -5.0),
            46.0,
        ),
    };
    set.p.camera.eye = eye;
    set.p.camera.target = target;
    set.p.camera.fov = fov;
    if elapsed.rem_euclid(4.1) > 3.95 {
        for object in set.p.objects.values_mut().filter(|o| o.name == "eye") {
            object.transform.scale.y = 0.02;
        }
    }
    // Soft camera-side fill keeps eyes readable while preserving a motivated warm key.
    set.p.environment.as_mut().unwrap().lights.push(PointLight {
        position: eye + v(-2.0, 1.0, 0.0),
        color: [0.37, 0.52, 0.85],
        intensity: 8.0,
        radius: 14.0,
    });
    set.p
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let timing_path = args
        .get(1)
        .ok_or("usage: last_light timing.json output [stills|frames] [worker] [workers]")?;
    let output = PathBuf::from(args.get(2).ok_or("missing output")?);
    let mode = args.get(3).map(String::as_str).unwrap_or("stills");
    let worker: usize = args.get(4).map(|s| s.parse()).transpose()?.unwrap_or(0);
    let workers: usize = args.get(5).map(|s| s.parse()).transpose()?.unwrap_or(1);
    if workers == 0 || workers > 16 || worker >= workers {
        return Err("invalid worker range".into());
    }
    let timing: serde_json::Value = serde_json::from_slice(&fs::read(timing_path)?)?;
    let lines = timing["lines"].as_array().ok_or("timing lines missing")?;
    if lines.len() != 8 {
        return Err("production requires eight current-project narration lines".into());
    }
    fs::create_dir_all(output.join("frames"))?;
    fs::create_dir_all(output.join("stills"))?;
    fs::create_dir_all(output.join("projects"))?;
    if mode == "stills" {
        for (shot, line) in lines.iter().enumerate() {
            let elapsed = (line["cut"].as_f64().ok_or("cut missing")?
                - line["start"].as_f64().ok_or("start missing")?) as f32
                * 0.5;
            let p = scene(shot, 0.5, elapsed);
            p.validate()?;
            println!("shot {}: {} objects", shot + 1, p.objects.len());
            fs::write(
                output.join(format!("projects/shot-{:02}.json", shot + 1)),
                serde_json::to_vec_pretty(&p)?,
            )?;
            studio_render::render_frame(&p, 0.0, 1080, 1920)?
                .save(output.join(format!("stills/shot-{:02}.png", shot + 1)))?;
        }
        return Ok(());
    }
    if mode != "frames" {
        return Err("mode must be stills or frames".into());
    }
    let total = (timing["duration"].as_f64().ok_or("duration missing")? * 30.0).round() as usize;
    if total > 3600 {
        return Err("production exceeds 120 second frame budget".into());
    }
    let limit: usize = args.get(6).map(|s| s.parse()).transpose()?.unwrap_or(total);
    if limit == 0 || limit > total {
        return Err("frame limit must be inside production duration".into());
    }
    // Fail closed on changed production inputs rather than mixing stale frames.
    let manifest = serde_json::to_vec(&(
        fs::read(timing_path)?,
        include_str!("last_light.rs"),
        include_str!("../src/cinematic.rs"),
    ))?;
    let checkpoint = output.join("timing-checkpoint.json");
    if checkpoint.exists() && fs::read(&checkpoint)? != manifest {
        return Err("changed narration: use a fresh output directory".into());
    }
    if !checkpoint.exists() {
        let temporary = output.join(format!("checkpoint-{}.tmp", std::process::id()));
        fs::write(&temporary, &manifest)?;
        fs::rename(temporary, &checkpoint)?;
    }
    for frame in (worker..limit).step_by(workers) {
        let path = output.join(format!("frames/{frame:06}.png"));
        if let Ok(image) = image::open(&path) {
            if image.width() == 1080 && image.height() == 1920 {
                continue;
            }
        }
        let time = frame as f64 / 30.0;
        let shot = lines
            .iter()
            .position(|line| time < line["cut"].as_f64().unwrap())
            .unwrap_or(7);
        let start = lines[shot]["start"].as_f64().unwrap();
        let end = lines[shot]["cut"].as_f64().unwrap();
        let p = scene(
            shot,
            ((time - start) / (end - start)) as f32,
            (time - start) as f32,
        );
        let image = studio_render::render_frame(&p, 0.0, 1080, 1920)?;
        let temp = output.join(format!("frames/{frame:06}.tmp.png"));
        image.save(&temp)?;
        fs::rename(temp, path)?;
        if frame % 30 == worker {
            println!("worker {worker}: frame {frame}/{total}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_directed_scene_obeys_engine_limits() {
        let mesh = bevel();
        mesh.validate().unwrap();
        for tri in &mesh.triangles {
            let [a, b, c] = tri.map(|i| mesh.vertices[i as usize]);
            assert!(
                (b - a).cross(c - a).dot((a + b + c) / 3.0) > 0.0,
                "beveled surface must face outward"
            );
        }
        for shot in 0..8 {
            for progress in [0.0, 0.24, 0.5, 1.0] {
                let p = scene(shot, progress, 2.0);
                p.validate().unwrap();
            }
        }
    }
}

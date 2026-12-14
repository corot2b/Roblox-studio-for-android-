//! Deterministic building blocks agents can compose; no pretend prompt understanding.
use crate::{Geometry, Project, Result, Transform, invalid};
use glam::{Quat, Vec3};

pub fn character(
    project: &mut Project,
    name: &str,
    position: Vec3,
    color: [f32; 3],
) -> Result<u32> {
    let mut next = project.clone();
    let root = next.create(name, Geometry::Group)?;
    next.objects.get_mut(&root).unwrap().transform.position = position;
    for (name, pos, scale, skin) in [
        ("Torso", [0.0, 2.2, 0.0], [1.4, 1.6, 0.7], false),
        ("Head", [0.0, 3.5, 0.0], [1.0, 1.0, 1.0], true),
        ("Left arm", [-1.1, 2.2, 0.0], [0.65, 1.6, 0.65], true),
        ("Right arm", [1.1, 2.2, 0.0], [0.65, 1.6, 0.65], true),
        ("Left leg", [-0.38, 0.75, 0.0], [0.65, 1.5, 0.65], false),
        ("Right leg", [0.38, 0.75, 0.0], [0.65, 1.5, 0.65], false),
    ] {
        let id = next.create(name, Geometry::Cube)?;
        let o = next.objects.get_mut(&id).unwrap();
        o.parent = Some(root);
        o.transform.position = Vec3::from_array(pos);
        o.transform.scale = Vec3::from_array(scale);
        o.material.color = if skin { [0.83, 0.65, 0.43] } else { color };
    }
    next.validate()?;
    *project = next;
    Ok(root)
}

pub fn animate_character(
    project: &mut Project,
    root: u32,
    seconds: f32,
    distance: f32,
) -> Result<()> {
    if !seconds.is_finite()
        || seconds < 0.2
        || seconds > project.duration
        || !distance.is_finite()
        || distance.abs() > 100.0
    {
        return Err(invalid("walk duration/distance outside limits"));
    }
    let children: Vec<_> = project
        .objects
        .values()
        .filter(|o| o.parent == Some(root))
        .cloned()
        .collect();
    if !children.iter().any(|o| o.name == "Left leg") {
        return Err(invalid("select a generated character root"));
    }
    let mut next = project.clone();
    let start = next
        .objects
        .get(&root)
        .ok_or(crate::Error::Missing(root))?
        .transform;
    next.keyframe(root, 0.0, start)?;
    let mut end = start;
    end.position.z -= distance;
    next.keyframe(root, seconds, end)?;
    for limb in children {
        if limb.name.contains("arm") || limb.name.contains("leg") {
            let sign = if limb.name == "Left leg" || limb.name == "Right arm" {
                1.0
            } else {
                -1.0
            };
            let count = (seconds * 4.0).ceil() as u32;
            for i in 0..=count {
                let mut t = limb.transform;
                t.rotation = Quat::from_rotation_x(if i == 0 || i == count {
                    0.0
                } else {
                    if i % 2 == 0 {
                        0.55
                    } else {
                        -0.55
                    }
                    *sign
                });
                next.keyframe(limb.id, seconds * i as f32 / count as f32, t)?;
            }
        }
    }
    next.validate()?;
    *project = next;
    Ok(())
}

pub fn town(project: &mut Project, count: u32, seed: u32) -> Result<Vec<u32>> {
    if count == 0 || count > 40 {
        return Err(invalid("building count 1–40"));
    }
    let mut next = project.clone();
    let mut ids = vec![];
    let mut state = seed;
    for i in 0..count {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let height = 3.0 + (state % 700) as f32 / 100.0;
        let id = next.create(&format!("Building {}", i + 1), Geometry::Cube)?;
        let o = next.objects.get_mut(&id).unwrap();
        o.transform = Transform {
            position: Vec3::new(
                (i / 2) as f32 * 7.0,
                height / 2.0,
                if i % 2 == 0 { -7.0 } else { 7.0 },
            ),
            scale: Vec3::new(5.0, height, 5.0),
            ..Default::default()
        };
        o.material.color = [0.23 + (state % 30) as f32 / 100.0, 0.26, 0.29];
        ids.push(id);
    }
    next.validate()?;
    *project = next;
    Ok(ids)
}

/// Fixed-step gravity against a ground plane, deliberately not advertised as a general rigid-body solver.
pub fn step_gravity(
    project: &mut Project,
    velocities: &mut std::collections::BTreeMap<u32, Vec3>,
    dt: f32,
) -> Result<()> {
    if !dt.is_finite() || !(0.0..=1.0 / 30.0).contains(&dt) {
        return Err(invalid("physics step must be at most 1/30 second"));
    }
    for object in project
        .objects
        .values_mut()
        .filter(|o| o.dynamic && o.parent.is_none())
    {
        let velocity = velocities.entry(object.id).or_insert(Vec3::ZERO);
        velocity.y -= 9.81 * dt;
        object.transform.position += *velocity * dt;
        let floor = object.transform.scale.y / 2.0;
        if object.transform.position.y < floor {
            object.transform.position.y = floor;
            velocity.y = 0.0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn character_moves_and_retains_identity() {
        let mut p = Project::default();
        let root = character(&mut p, "Actor", Vec3::ZERO, [0.2, 0.4, 0.7]).unwrap();
        animate_character(&mut p, root, 4.0, 8.0).unwrap();
        assert_eq!(p.objects.len(), 7);
        assert_eq!(p.sample(root, 2.0).position.z, -4.0);
        p.validate().unwrap();
    }
    #[test]
    fn gravity_settles_on_ground() {
        let mut p = Project::default();
        let id = p.create("Body", Geometry::Cube).unwrap();
        let o = p.objects.get_mut(&id).unwrap();
        o.dynamic = true;
        o.transform.position.y = 10.0;
        let mut velocities = Default::default();
        for _ in 0..600 {
            step_gravity(&mut p, &mut velocities, 1.0 / 60.0).unwrap();
        }
        assert_eq!(p.objects[&id].transform.position.y, 0.5);
    }
}

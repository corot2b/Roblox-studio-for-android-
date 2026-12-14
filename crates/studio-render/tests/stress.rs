//! Opt-in workload tests. CI unit tests do not imply these workloads were measured.
use glam::Vec3;
use studio_core::{Geometry, Project};
use studio_render::render_frame;

#[test]
#[ignore = "run explicitly in the hardening workflow"]
fn near_budget_geometry_and_repeated_frames() {
    let mut project = Project::default();
    for i in 0..180 {
        let id = project.create("Sphere", Geometry::Sphere).unwrap();
        let o = project.objects.get_mut(&id).unwrap();
        o.transform.position = Vec3::new(
            (i % 18) as f32 - 9.0,
            ((i / 18) % 5) as f32,
            i as f32 / 90.0,
        );
    }
    project.validate().unwrap();
    let start = std::time::Instant::now();
    let mut first = None;
    for _ in 0..120 {
        let frame = render_frame(&project, 0.0, 128, 128).unwrap();
        if let Some(ref pixels) = first {
            assert_eq!(frame.as_raw(), pixels);
        } else {
            first = Some(frame.into_raw());
        }
    }
    println!(
        "workload=95040 triangles; rendered=120; elapsed_seconds={:.3}",
        start.elapsed().as_secs_f64()
    );
}

#[test]
#[ignore = "run explicitly in the hardening workflow"]
fn serialized_scene_budget_remains_bounded() {
    let mut project = Project::default();
    for _ in 0..2000 {
        project.create("Box", Geometry::Cube).unwrap();
    }
    let bytes = serde_json::to_vec(&project).unwrap();
    for _ in 0..100 {
        let p = studio_core::parse_project(&bytes).unwrap();
        assert_eq!(p.objects.len(), 2000);
    }
    println!(
        "workload=2000 objects; round_trips=100; serialized_bytes={}",
        bytes.len()
    );
}

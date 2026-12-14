use crate::storage::{atomic_write, read_json, safe_id, write_json};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use studio_core::Project;
use studio_render::RenderSettings;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Queued,
    Running,
    Paused,
    Cancelled,
    Failed,
    Complete,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub project_id: String,
    pub settings: RenderSettings,
    pub status: Status,
    pub completed: u32,
    pub error: Option<String>,
    pub video: bool,
}
pub struct Queue {
    pub root: PathBuf,
    pub jobs: Mutex<BTreeMap<String, Job>>,
}
impl Queue {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let mut jobs = BTreeMap::new();
        for entry in std::fs::read_dir(&root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path().join("job.json");
            if !path.exists() {
                continue;
            }
            let mut job: Job = read_json(&path, 16_384)?;
            safe_id(&job.id)?;
            safe_id(&job.project_id)?;
            if job.status == Status::Running {
                job.status = Status::Queued;
                write_json(&path, &job)?;
            }
            jobs.insert(job.id.clone(), job);
        }
        Ok(Self {
            root,
            jobs: Mutex::new(jobs),
        })
    }
    pub fn enqueue(
        &self,
        project_id: &str,
        project: &Project,
        settings: RenderSettings,
    ) -> Result<Job, String> {
        settings.validate(project).map_err(|e| e.to_string())?;
        project.validate().map_err(|e| e.to_string())?;
        let mut jobs = self.jobs.lock().map_err(|_| "job lock poisoned")?;
        if jobs.len() >= 32 {
            return Err(
                "32 retained jobs reached; archive completed job directories administratively"
                    .into(),
            );
        }
        if fs2::available_space(&self.root).map_err(|e| e.to_string())? < 512 * 1024 * 1024 {
            return Err("less than 512 MiB free disk space".into());
        }
        let job = Job {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.into(),
            settings,
            status: Status::Queued,
            completed: 0,
            error: None,
            video: false,
        };
        let dir = self.root.join(&job.id);
        write_json(&dir.join("scene.json"), project)?;
        write_json(&dir.join("job.json"), &job)?;
        jobs.insert(job.id.clone(), job.clone());
        Ok(job)
    }
    pub fn get(&self, id: &str, project: &str) -> Result<Job, String> {
        let jobs = self.jobs.lock().map_err(|_| "job lock poisoned")?;
        jobs.get(id)
            .filter(|j| j.project_id == project)
            .cloned()
            .ok_or_else(|| "render job not found in this project".into())
    }
    pub fn control(&self, id: &str, project: &str, action: &str) -> Result<Job, String> {
        let mut jobs = self.jobs.lock().map_err(|_| "job lock poisoned")?;
        let job = jobs
            .get_mut(id)
            .filter(|j| j.project_id == project)
            .ok_or("render job not found")?;
        let mut next = job.clone();
        next.status = match action {
            "pause_render" if matches!(job.status, Status::Queued | Status::Running) => {
                Status::Paused
            }
            "cancel_render" if job.status != Status::Complete => Status::Cancelled,
            "resume_render"
                if matches!(
                    job.status,
                    Status::Paused | Status::Failed | Status::Cancelled
                ) =>
            {
                Status::Queued
            }
            _ => return Err("invalid job state transition".into()),
        };
        next.error = None;
        write_json(&self.root.join(id).join("job.json"), &next)?;
        *job = next;
        Ok(job.clone())
    }
    fn update(&self, id: &str, change: impl FnOnce(&mut Job)) -> Result<(), String> {
        let mut jobs = self.jobs.lock().map_err(|_| "job lock poisoned")?;
        let job = jobs.get_mut(id).ok_or("job disappeared")?;
        let mut next = job.clone();
        change(&mut next);
        write_json(&self.root.join(id).join("job.json"), &next)?;
        *job = next;
        Ok(())
    }
}

/// A fresh child per frame bounds lifetime of allocations and contains native crashes.
pub async fn run(queue: Arc<Queue>, shutdown: CancellationToken) {
    let mut interval = tokio::time::interval(Duration::from_millis(250));
    loop {
        tokio::select! {biased;_=shutdown.cancelled()=>break,_=interval.tick()=>{}}
        let job = queue
            .jobs
            .lock()
            .ok()
            .and_then(|jobs| jobs.values().find(|j| j.status == Status::Queued).cloned());
        let Some(job) = job else {
            continue;
        };
        let result = process(&queue, &job, &shutdown).await;
        if let Err(error) = result {
            eprintln!("render {} failed: {error}", job.id);
            if let Err(e) = queue.update(&job.id, |j| {
                if j.status == Status::Running || j.status == Status::Queued {
                    j.status = Status::Failed;
                    j.error = Some(error);
                }
            }) {
                eprintln!("checkpoint failure: {e}");
            }
        }
    }
}

async fn process(
    queue: &Arc<Queue>,
    job: &Job,
    shutdown: &CancellationToken,
) -> Result<(), String> {
    queue.update(&job.id, |j| j.status = Status::Running)?;
    let dir = queue.root.join(&job.id);
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    for frame in job.settings.start_frame..=job.settings.end_frame {
        if shutdown.is_cancelled() {
            queue.update(&job.id, |j| j.status = Status::Queued)?;
            return Ok(());
        }
        if queue.get(&job.id, &job.project_id)?.status != Status::Running {
            return Ok(());
        }
        let output = dir.join(format!("frame-{frame:06}.png"));
        // Decode, not merely exists(): an interrupted or corrupted frame is rerendered.
        let valid = std::fs::metadata(&output).is_ok_and(|m| m.len() <= 32 * 1024 * 1024)
            && image::open(&output).is_ok_and(|img| {
                img.width() == job.settings.width && img.height() == job.settings.height
            });
        if !valid {
            if fs2::available_space(&dir).map_err(|e| e.to_string())? < 128 * 1024 * 1024 {
                return Err("disk space below 128 MiB reserve".into());
            }
            let mut command = Command::new(&executable);
            command.args([
                "--render-frame",
                dir.to_str().ok_or("non UTF-8 data path")?,
                &frame.to_string(),
            ]);
            execute_child(command, queue, job, shutdown, Duration::from_secs(60)).await?;
            if queue.get(&job.id, &job.project_id)?.status != Status::Running
                || shutdown.is_cancelled()
            {
                return Ok(());
            }
            if !output.exists() {
                return Err("frame worker exited without output".into());
            }
        }
        queue.update(&job.id, |j| {
            j.completed = frame - job.settings.start_frame + 1
        })?;
    }
    if queue.get(&job.id, &job.project_id)?.status != Status::Running {
        return Ok(());
    }
    let mut command = Command::new("ffmpeg");
    command.current_dir(&dir).args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-framerate",
        &job.settings.fps.to_string(),
        "-start_number",
        &job.settings.start_frame.to_string(),
        "-i",
        "frame-%06d.png",
        "-frames:v",
        &(job.settings.end_frame - job.settings.start_frame + 1).to_string(),
        "-c:v",
        "libx264",
        "-threads",
        "2",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        "output.partial.mp4",
    ]);
    match execute_child(command, queue, job, shutdown, Duration::from_secs(120)).await {
        Ok(()) => {
            if queue.get(&job.id, &job.project_id)?.status != Status::Running
                || shutdown.is_cancelled()
            {
                return Ok(());
            }
            std::fs::rename(dir.join("output.partial.mp4"), dir.join("output.mp4"))
                .map_err(|e| e.to_string())?;
            queue.update(&job.id, |j| {
                j.status = Status::Complete;
                j.video = true;
            })?;
        }
        Err(e) => {
            return Err(format!(
                "Frames saved; video encoder failed: {e}. Install FFmpeg with libx264, then resume."
            ));
        }
    }
    Ok(())
}

async fn execute_child(
    mut command: Command,
    queue: &Queue,
    job: &Job,
    shutdown: &CancellationToken,
    timeout: Duration,
) -> Result<(), String> {
    let log = std::fs::File::create(queue.root.join(&job.id).join("worker.log"))
        .map_err(|e| e.to_string())?;
    command
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(log);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        tokio::select! {
            biased;
            _=shutdown.cancelled()=>{child.kill().await.map_err(|e|e.to_string())?;child.wait().await.map_err(|e|e.to_string())?;queue.update(&job.id,|j|j.status=Status::Queued)?;return Ok(());},
            status=child.wait()=>{return if status.map_err(|e|e.to_string())?.success(){Ok(())}else{Err("worker exited unsuccessfully; inspect worker.log".into())};},
            _=tokio::time::sleep_until(deadline)=>{child.kill().await.map_err(|e|e.to_string())?;child.wait().await.map_err(|e|e.to_string())?;return Err("worker watchdog deadline exceeded".into());},
            _=tokio::time::sleep(Duration::from_millis(100))=>{if queue.get(&job.id,&job.project_id)?.status!=Status::Running {child.kill().await.map_err(|e|e.to_string())?;child.wait().await.map_err(|e|e.to_string())?;return Ok(());}}
        }
    }
}

pub fn frame_worker(dir: &Path, frame: u32) -> Result<(), String> {
    let project: Project = read_json(&dir.join("scene.json"), 8 * 1024 * 1024)?;
    let job: Job = read_json(&dir.join("job.json"), 16_384)?;
    job.settings.validate(&project).map_err(|e| e.to_string())?;
    if frame < job.settings.start_frame || frame > job.settings.end_frame {
        return Err("frame outside job".into());
    }
    let image = studio_render::render_frame(
        &project,
        frame as f32 / job.settings.fps as f32,
        job.settings.width,
        job.settings.height,
    )
    .map_err(|e| e.to_string())?;
    let mut buffer = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut buffer, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    atomic_write(&dir.join(format!("frame-{frame:06}.png")), buffer.get_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn running_checkpoint_recovers_but_paused_stays_paused() {
        let temp = tempfile::tempdir().unwrap();
        let queue = Queue::open(temp.path().into()).unwrap();
        let p = Project::default();
        let job = queue
            .enqueue("main", &p, RenderSettings::default())
            .unwrap();
        queue
            .update(&job.id, |j| j.status = Status::Running)
            .unwrap();
        drop(queue);
        let queue = Queue::open(temp.path().into()).unwrap();
        assert_eq!(queue.get(&job.id, "main").unwrap().status, Status::Queued);
        queue.control(&job.id, "main", "pause_render").unwrap();
        drop(queue);
        assert_eq!(
            Queue::open(temp.path().into())
                .unwrap()
                .get(&job.id, "main")
                .unwrap()
                .status,
            Status::Paused
        );
    }
}

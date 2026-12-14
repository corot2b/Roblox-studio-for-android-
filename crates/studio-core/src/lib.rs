#![forbid(unsafe_code)]

pub mod geometry;
pub mod scene;
pub mod workflow;
pub use scene::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Invalid project: {0}")]
    Invalid(String),
    #[error("Object {0} does not exist")]
    Missing(u32),
    #[error("Project JSON: {0}")]
    Json(#[from] serde_json::Error),
}
pub type Result<T> = std::result::Result<T, Error>;
pub fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

pub fn parse_project(bytes: &[u8]) -> Result<Project> {
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(invalid("file exceeds 8 MiB"));
    }
    let project: Project = serde_json::from_slice(bytes)?;
    project.validate()?;
    Ok(project)
}

/// Bounded snapshots. A failed transaction never changes the live document.
pub struct History {
    undo: Vec<Project>,
    redo: Vec<Project>,
}
impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}
impl History {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
    pub fn commit(&mut self, project: &mut Project, mut next: Project) -> Result<()> {
        next.validate()?;
        next.revision = project
            .revision
            .checked_add(1)
            .ok_or_else(|| invalid("revision counter exhausted"))?;
        self.undo.push(project.clone());
        // Bound history by both count and serialized memory, not only action count.
        while self.undo.len() > 30
            || self
                .undo
                .iter()
                .map(Project::estimated_bytes)
                .sum::<usize>()
                > 32 * 1024 * 1024
        {
            self.undo.remove(0);
        }
        self.redo.clear();
        *project = next;
        Ok(())
    }
    pub fn undo(&mut self, project: &mut Project) {
        if let Some(mut previous) = self.undo.pop() {
            previous.revision = project.revision + 1;
            self.redo.push(std::mem::replace(project, previous));
        }
    }
    pub fn redo(&mut self, project: &mut Project) {
        if let Some(mut next) = self.redo.pop() {
            next.revision = project.revision + 1;
            self.undo.push(std::mem::replace(project, next));
        }
    }
}

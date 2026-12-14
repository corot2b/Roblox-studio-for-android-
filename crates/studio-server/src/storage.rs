use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use studio_core::Project;

pub fn safe_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        Err("ID must contain 1–64 ASCII letters, digits, hyphens or underscores".into())
    } else {
        Ok(())
    }
}

/// Persist in the destination filesystem, fsync, rename, then fsync the directory.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("missing parent")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = parent.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        File::open(parent)?.sync_all()
    })()
    .map_err(|e: std::io::Error| e.to_string());
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    atomic_write(
        path,
        &serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
    )
}
pub fn read_json<T: for<'a> Deserialize<'a>>(path: &Path, limit: u64) -> Result<T, String> {
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    if metadata.len() > limit {
        return Err("stored file exceeds size limit".into());
    }
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub struct Store {
    pub root: PathBuf,
}
impl Store {
    pub fn project_path(&self, id: &str) -> Result<PathBuf, String> {
        safe_id(id)?;
        Ok(self.root.join("projects").join(id).join("project.json"))
    }
    pub fn load(&self, id: &str) -> Result<Project, String> {
        let path = self.project_path(id)?;
        let p: Project = read_json(&path, 8 * 1024 * 1024)?;
        p.validate().map_err(|e| e.to_string())?;
        Ok(p)
    }
    pub fn save(&self, id: &str, project: &Project) -> Result<(), String> {
        project.validate().map_err(|e| e.to_string())?;
        let path = self.project_path(id)?;
        if path.exists() {
            let old = self.load(id)?;
            let history = path.parent().unwrap().join("history");
            write_json(&history.join(format!("{:020}.json", old.revision)), &old)?;
            let mut versions: Vec<_> = fs::read_dir(&history)
                .map_err(|e| e.to_string())?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "json"))
                .collect();
            versions.sort();
            let count = versions.len();
            for file in versions.into_iter().take(count.saturating_sub(20)) {
                fs::remove_file(file).map_err(|e| e.to_string())?;
            }
        }
        write_json(&path, project)
    }
    pub fn versions(&self, id: &str) -> Result<Vec<u64>, String> {
        let dir = self.project_path(id)?.parent().unwrap().join("history");
        if !dir.exists() {
            return Ok(vec![]);
        }
        let mut versions = Vec::new();
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if let Some(revision) = entry
                .path()
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse().ok())
            {
                versions.push(revision);
            }
        }
        versions.sort();
        Ok(versions)
    }
    pub fn audit(
        &self,
        principal: &str,
        project: &str,
        tool: &str,
        ok: bool,
    ) -> Result<(), String> {
        let path = self.root.join("audit.jsonl");
        if fs::metadata(&path)
            .map(|m| m.len() > 8 * 1024 * 1024)
            .unwrap_or(false)
        {
            fs::rename(&path, self.root.join("audit.previous.jsonl")).map_err(|e| e.to_string())?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        let record = serde_json::json!({"unix_seconds":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),"principal":principal,"project":project,"tool":tool,"ok":ok});
        writeln!(file, "{record}").map_err(|e| e.to_string())?;
        file.sync_data().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_restore_and_atomic_storage() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store {
            root: temp.path().into(),
        };
        let mut p = Project::default();
        store.save("test", &p).unwrap();
        p.revision = 1;
        p.name = "Changed".into();
        store.save("test", &p).unwrap();
        assert_eq!(store.load("test").unwrap().name, "Changed");
        assert_eq!(store.versions("test").unwrap(), vec![0]);
        assert!(store.load("../../etc").is_err());
    }
}

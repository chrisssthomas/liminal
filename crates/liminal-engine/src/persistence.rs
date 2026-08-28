use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use liminal_core::Project;

use crate::EngineError;

pub(crate) fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

pub fn save_project(path: &Path, project: &Project) -> Result<(), EngineError> {
    project.validate()?;
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(project)?;
    let temporary = sidecar_path(path, ".tmp");
    let backup = sidecar_path(path, ".bak");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(&json)?;
    file.sync_all()?;
    drop(file);

    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        fs::rename(path, &backup)?;
        if let Err(error) = fs::rename(&temporary, path) {
            let _ = fs::rename(&backup, path);
            return Err(EngineError::Io(error));
        }
        fs::remove_file(backup)?;
    } else {
        fs::rename(temporary, path)?;
    }
    Ok(())
}

fn decode_project(path: &Path) -> Result<Project, EngineError> {
    let project: Project = serde_json::from_slice(&fs::read(path)?)?;
    project.validate()?;
    Ok(project)
}

pub fn load_project(path: &Path) -> Result<Project, EngineError> {
    match decode_project(path) {
        Ok(project) => Ok(project),
        Err(primary_error) => {
            let backup = sidecar_path(path, ".bak");
            if backup.exists() {
                decode_project(&backup)
            } else {
                Err(primary_error)
            }
        }
    }
}

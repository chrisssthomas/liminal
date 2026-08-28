use super::*;

pub(super) fn history_status_value(history: &EditHistory) -> HistoryStatus {
    HistoryStatus {
        can_undo: !history.undo.is_empty(),
        can_redo: !history.redo.is_empty(),
    }
}

pub(super) fn persist_if_configured(state: &AppState, project: &Project) -> Result<(), String> {
    let path = state
        .project_path
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    match path {
        Some(path) => save_project(&path, project).map_err(|error| error.to_string()),
        None => Ok(()),
    }
}

pub(super) fn apply_link_configuration(state: &AppState, project: &Project) -> Result<(), String> {
    state.link.set_start_stop_sync(project.link.start_stop_sync);
    state.link.set_enabled(project.link.enabled);
    if project.link.enabled {
        state
            .link
            .propose_tempo(project.tempo_bpm)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(super) fn commit_project(state: &AppState, candidate: Project) -> Result<(), String> {
    candidate.validate().map_err(|error| error.to_string())?;
    apply_link_configuration(state, &candidate)?;
    let mut project = state.project.lock().map_err(|error| error.to_string())?;
    let mut history = state.history.lock().map_err(|error| error.to_string())?;
    history.undo.push(project.clone());
    if history.undo.len() > HISTORY_LIMIT {
        history.undo.remove(0);
    }
    history.redo.clear();
    *project = candidate;
    let snapshot = project.clone();
    drop(history);
    drop(project);
    persist_if_configured(state, &snapshot)
}

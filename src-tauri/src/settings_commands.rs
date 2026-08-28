use super::*;
use crate::native_task::{MIDI_OPERATION_TIMEOUT, bounded_native_call};

#[tauri::command]
pub(super) fn project_summary(state: tauri::State<AppState>) -> Result<UiProject, String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn set_track_channel(
    state: tauri::State<AppState>,
    track_id: u64,
    channel: Option<u8>,
) -> Result<(), String> {
    if channel.is_some_and(|value| value > 15) {
        return Err("MIDI channel must be between 1 and 16".into());
    }
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let track = candidate
        .tracks
        .iter_mut()
        .find(|track| track.id == TrackId(track_id))
        .ok_or_else(|| format!("track {track_id} does not exist"))?;
    track.route.channel_override = channel;
    commit_project(&state, candidate)
}

#[tauri::command]
pub(super) fn set_tempo(state: tauri::State<AppState>, tempo_bpm: f64) -> Result<(), String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    candidate.tempo_bpm = tempo_bpm;
    commit_project(&state, candidate)?;
    if let Some(session) = state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .as_ref()
    {
        session
            .set_tempo(tempo_bpm)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(super) fn set_link_settings(
    state: tauri::State<AppState>,
    enabled: bool,
    start_stop_sync: bool,
    quantum: u8,
) -> Result<UiProject, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    candidate.link = LinkSettings {
        enabled,
        start_stop_sync,
        quantum,
    };
    if enabled {
        candidate.midi_clock_slave.enabled = false;
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn link_status(state: tauri::State<AppState>) -> Result<LinkSnapshot, String> {
    let quantum = {
        let project = state.project.lock().map_err(|error| error.to_string())?;
        f64::from(project.link.quantum)
    };
    state
        .link
        .snapshot(quantum)
        .map_err(|error| error.to_string())
}
#[tauri::command]
pub(super) fn set_performance_replay(
    state: tauri::State<AppState>,
    enabled: bool,
) -> Result<UiProject, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before changing take replay".into());
    }
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    if enabled && candidate.performance_origin.is_none() {
        return Err("capture a performance before enabling replay".into());
    }
    candidate.performance_replay_enabled = enabled;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn clear_performance(state: tauri::State<AppState>) -> Result<UiProject, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before clearing the performance take".into());
    }
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    candidate.performance.clear();
    candidate.performance_origin = None;
    candidate.performance_replay_enabled = false;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}
#[tauri::command]
pub(super) fn freeze_performance_take(
    state: tauri::State<AppState>,
    bars: i64,
) -> Result<UiProject, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before freezing the performance take".into());
    }
    if bars <= 0 {
        return Err("performance take length must be at least one bar".into());
    }
    let candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    if candidate.performance_origin.is_none() {
        return Err("capture a performance before freezing the take".into());
    }
    let end = MusicalTime::new(bars.saturating_mul(4), 1).map_err(|error| error.to_string())?;
    let frozen =
        freeze_take(&candidate, MusicalTime::ZERO, end).map_err(|error| error.to_string())?;
    commit_project(&state, frozen)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}
#[tauri::command]
pub(super) async fn set_midi_clock_slave(
    state: tauri::State<'_, AppState>,
    enabled: bool,
    input_port: Option<String>,
) -> Result<UiProject, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before changing the external clock source".into());
    }
    let input_port = input_port.filter(|port| !port.is_empty());
    let input_runtime = if enabled {
        let port = input_port
            .as_deref()
            .ok_or_else(|| "select a MIDI Clock input first".to_owned())?;
        let port = port.to_owned();
        let clock = Arc::clone(&state.clock);
        let project = Arc::clone(&state.project);
        let project_path = Arc::clone(&state.project_path);
        let playback = Arc::clone(&state.playback);
        let runtime = Arc::clone(&state.controller_runtime);
        Some(
            bounded_native_call(
                "external MIDI Clock input connection",
                MIDI_OPERATION_TIMEOUT,
                move || {
                    controller_commands::connect_input_runtime_owned(
                        &port,
                        clock,
                        project,
                        project_path,
                        playback,
                        runtime,
                    )
                },
            )
            .await?,
        )
    } else {
        None
    };
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    candidate.midi_clock_slave.enabled = enabled;
    candidate.midi_clock_slave.input_port = input_port;
    if enabled {
        candidate.link.enabled = false;
        candidate.send_midi_clock = false;
    }
    commit_project(&state, candidate)?;
    if let Some((monitor, worker)) = input_runtime {
        controller_commands::install_input_runtime(&state, monitor, worker)?;
    }
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn midi_clock_status(state: tauri::State<AppState>) -> MidiClockSnapshot {
    state.clock.snapshot()
}
#[tauri::command]
pub(super) fn set_midi_clock_destination(
    state: tauri::State<AppState>,
    destination: Option<String>,
) -> Result<UiProject, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    candidate.midi_clock_destination = destination.filter(|value| !value.is_empty());
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}
#[tauri::command]
pub(super) fn set_send_midi_clock(
    state: tauri::State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    candidate.send_midi_clock = enabled;
    if enabled {
        candidate.midi_clock_slave.enabled = false;
    }
    commit_project(&state, candidate)
}

#[tauri::command]
pub(super) fn save_project_file(state: tauri::State<AppState>, path: String) -> Result<(), String> {
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let path = PathBuf::from(path);
    save_project(&path, &project).map_err(|error| error.to_string())?;
    *state
        .project_path
        .lock()
        .map_err(|error| error.to_string())? = Some(path);
    Ok(())
}

#[tauri::command]
pub(super) async fn load_project_file(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<UiProject, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before loading a project".into());
    }
    let project = load_project(Path::new(&path)).map_err(|error| error.to_string())?;
    let clock_runtime = if project.midi_clock_slave.enabled {
        let port = project
            .midi_clock_slave
            .input_port
            .as_deref()
            .ok_or_else(|| "saved external Clock input is missing".to_owned())?;
        let port = port.to_owned();
        let clock = Arc::clone(&state.clock);
        let project_state = Arc::clone(&state.project);
        let project_path = Arc::clone(&state.project_path);
        let playback = Arc::clone(&state.playback);
        let runtime = Arc::clone(&state.controller_runtime);
        Some(
            bounded_native_call(
                "saved external MIDI Clock input connection",
                MIDI_OPERATION_TIMEOUT,
                move || {
                    controller_commands::connect_input_runtime_owned(
                        &port,
                        clock,
                        project_state,
                        project_path,
                        playback,
                        runtime,
                    )
                },
            )
            .await
            .map_err(|error| format!("saved external Clock input could not reconnect: {error}"))?,
        )
    } else {
        None
    };
    apply_link_configuration(&state, &project)?;
    let summary = ui_project(&project);
    *state.transport.lock().map_err(|error| error.to_string())? = Transport::from_project(&project);
    *state.project.lock().map_err(|error| error.to_string())? = project;
    *state.history.lock().map_err(|error| error.to_string())? = EditHistory::default();
    if let Some((monitor, worker)) = clock_runtime {
        controller_commands::install_input_runtime(&state, monitor, worker)?;
    }
    *state
        .project_path
        .lock()
        .map_err(|error| error.to_string())? = Some(PathBuf::from(path));
    Ok(summary)
}

#[tauri::command]
pub(super) fn export_midi_file(
    state: tauri::State<AppState>,
    path: String,
    bars: i64,
) -> Result<(), String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    export_project(Path::new(&path), &project, bars, DEFAULT_PPQN)
        .map_err(|error| error.to_string())
}

use super::*;
use std::time::Duration;

const MIDI_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(3);

async fn bounded_midi_call<T, E, F>(label: &'static str, operation: F) -> Result<T, String>
where
    T: Send + 'static,
    E: std::fmt::Display + Send + 'static,
    F: FnOnce() -> Result<T, E> + Send + 'static,
{
    bounded_midi_call_with_timeout(label, MIDI_DISCOVERY_TIMEOUT, operation).await
}

async fn bounded_midi_call_with_timeout<T, E, F>(
    label: &'static str,
    timeout: Duration,
    operation: F,
) -> Result<T, String>
where
    T: Send + 'static,
    E: std::fmt::Display + Send + 'static,
    F: FnOnce() -> Result<T, E> + Send + 'static,
{
    let task = tauri::async_runtime::spawn_blocking(operation);
    match tokio::time::timeout(timeout, task).await {
        Ok(Ok(result)) => result.map_err(|error| error.to_string()),
        Ok(Err(error)) => Err(format!("{label} worker failed: {error}")),
        Err(_) => Err(format!(
            "{label} timed out after {} seconds; the application remains available",
            timeout.as_secs_f32()
        )),
    }
}

#[tauri::command]
pub(super) async fn midi_outputs() -> Result<Vec<PortInfo>, String> {
    bounded_midi_call("MIDI output discovery", list_outputs).await
}

#[tauri::command]
pub(super) fn managed_virtual_midi_status() -> ManagedVirtualPortStatus {
    managed_virtual_port_status()
}

#[tauri::command]
pub(super) async fn refresh_managed_virtual_midi_status() -> Result<ManagedVirtualPortStatus, String>
{
    bounded_midi_call("Windows MIDI Services endpoint initialization", || {
        Ok::<_, std::convert::Infallible>(refresh_managed_virtual_port_status())
    })
    .await
}

#[tauri::command]
pub(super) async fn midi_inputs() -> Result<Vec<PortInfo>, String> {
    bounded_midi_call("MIDI input discovery", list_inputs).await
}

#[cfg(test)]
mod discovery_tests {
    use super::*;

    #[test]
    fn blocking_midi_driver_cannot_hold_the_command_open_indefinitely() {
        let result = tauri::async_runtime::block_on(bounded_midi_call_with_timeout(
            "test MIDI discovery",
            Duration::from_millis(10),
            || {
                std::thread::sleep(Duration::from_millis(100));
                Ok::<_, std::convert::Infallible>(())
            },
        ));
        assert!(result.unwrap_err().contains("timed out"));
    }
}

#[tauri::command]
pub(super) fn select_midi_output(
    state: tauri::State<AppState>,
    track_id: u64,
    port_id: String,
) -> Result<(), String> {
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
    track.route.destination = port_id;
    commit_project(&state, candidate)
}

#[tauri::command]
pub(super) fn connect_midi_input(
    state: tauri::State<AppState>,
    port_id: String,
) -> Result<(), String> {
    let (monitor, worker) = controller_commands::connect_input_runtime(&state, &port_id)?;
    controller_commands::install_input_runtime(&state, monitor, worker)
}

#[tauri::command]
pub(super) fn disconnect_midi_input(state: tauri::State<AppState>) -> Result<(), String> {
    if state
        .recording
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop MIDI input recording before disconnecting the input".into());
    }
    if state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .midi_clock_slave
        .enabled
    {
        return Err("disable external MIDI Clock before disconnecting its input".into());
    }
    *state
        .controller_worker
        .lock()
        .map_err(|error| error.to_string())? = None;
    *state
        .input_monitor
        .lock()
        .map_err(|error| error.to_string())? = None;
    Ok(())
}
#[tauri::command]
pub(super) fn poll_midi_input(state: tauri::State<AppState>) -> Result<InputSnapshot, String> {
    let monitor_guard = state
        .input_monitor
        .lock()
        .map_err(|error| error.to_string())?;
    let Some(monitor) = monitor_guard.as_ref() else {
        return Ok(InputSnapshot {
            connection: None,
            events: Vec::new(),
            dropped_messages: 0,
            controller_mapping_learned: false,
        });
    };
    let events = monitor.drain(256).map_err(|error| error.to_string())?;
    let dropped_messages = monitor.dropped_messages();
    let connection = monitor.connection_status();
    drop(monitor_guard);
    if let Some(recording) = state
        .recording
        .lock()
        .map_err(|error| error.to_string())?
        .as_mut()
    {
        for event in &events {
            recording.consume(event);
        }
    }
    let controller_mapping_learned = controller_commands::apply_pending_learn(&state, &events)?;
    Ok(InputSnapshot {
        connection: Some(connection),
        events,
        dropped_messages,
        controller_mapping_learned,
    })
}

#[tauri::command]
pub(super) fn start_recording(state: tauri::State<AppState>, track_id: u64) -> Result<(), String> {
    let monitor_guard = state
        .input_monitor
        .lock()
        .map_err(|error| error.to_string())?;
    let Some(monitor) = monitor_guard.as_ref() else {
        return Err("connect a MIDI input before recording".into());
    };
    let _ = monitor.drain(2048).map_err(|error| error.to_string())?;
    drop(monitor_guard);

    let project = state.project.lock().map_err(|error| error.to_string())?;
    if !project
        .tracks
        .iter()
        .any(|track| track.id == TrackId(track_id))
    {
        return Err(format!("track {track_id} does not exist"));
    }
    drop(project);

    let mut recording = state.recording.lock().map_err(|error| error.to_string())?;
    if recording.is_some() {
        return Err("MIDI recording is already active".into());
    }
    *recording = Some(RecordingCapture::new(TrackId(track_id)));
    Ok(())
}

#[tauri::command]
pub(super) fn stop_recording(state: tauri::State<AppState>) -> Result<RecordingReport, String> {
    let capture = state
        .recording
        .lock()
        .map_err(|error| error.to_string())?
        .take()
        .ok_or_else(|| "MIDI recording is not active".to_owned())?
        .finish();
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let report = apply_recording(&mut candidate, capture)?;
    if report.notes_recorded > 0 || report.expressions_recorded > 0 {
        commit_project(&state, candidate)?;
    }
    Ok(report)
}

#[tauri::command]
pub(super) fn tracker_notes(
    state: tauri::State<AppState>,
    track_id: Option<u64>,
) -> Result<Vec<UiNote>, String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let mut notes = Vec::new();
    for track in &project.tracks {
        if track_id.is_some_and(|id| track.id != TrackId(id)) {
            continue;
        }
        let Some(pattern) = track
            .patterns
            .iter()
            .find(|pattern| pattern.id == track.active_pattern)
        else {
            continue;
        };
        for event in &pattern.events {
            if let Event::Note(note) = event {
                notes.push(UiNote::from(note));
            }
        }
    }
    Ok(notes)
}

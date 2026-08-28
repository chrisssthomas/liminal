use super::*;

#[tauri::command]
pub(super) fn start_transport(state: tauri::State<AppState>) -> Result<(), String> {
    let mut playback = state.playback.lock().map_err(|error| error.to_string())?;
    if playback.is_some() {
        return Err("transport is already playing".into());
    }
    let mut project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let captured_performance_origin =
        !project.performance_replay_enabled && project.performance_origin.is_none();
    if captured_performance_origin {
        project.performance_origin = Some(project.capture_performance_origin());
    }
    let active_tracks: Vec<_> = project.tracks.iter().filter(|track| !track.muted).collect();
    if active_tracks.is_empty() {
        return Err("no active track is available".into());
    }
    if active_tracks
        .iter()
        .any(|track| !track.route.destination.starts_with("output:"))
    {
        return Err("route every active track to a MIDI output before starting playback".into());
    }

    let mut published_link_start = false;
    let delay_micros = if project.link.enabled {
        let quantum = f64::from(project.link.quantum);
        let plan = if project.link.start_stop_sync {
            published_link_start = true;
            state
                .link
                .request_start(quantum)
                .map_err(|error| error.to_string())?
        } else {
            state
                .link
                .plan_quantized_start(quantum)
                .map_err(|error| error.to_string())?
        };
        project.tempo_bpm = plan.tempo_bpm;
        plan.delay_micros
    } else {
        0
    };

    let session = if project.midi_clock_slave.enabled {
        PlaybackSession::start_routed_external_clock(project.clone())
    } else {
        PlaybackSession::start_routed_delayed(project.clone(), delay_micros)
    }
    .map_err(|error| {
        if published_link_start {
            let _ = state.link.request_stop();
        }
        error.to_string()
    })?;
    if project.midi_clock_slave.enabled {
        let clock = state.clock.snapshot();
        if clock.running {
            session
                .external_transport(
                    clock
                        .last_transport
                        .unwrap_or(liminal_midi::MidiClockTransport::Continue),
                    clock.tempo_bpm,
                    clock.song_position_sixteenths,
                )
                .map_err(|error| error.to_string())?;
        }
    }
    *state.project.lock().map_err(|error| error.to_string())? = project;
    *playback = Some(session);
    state
        .transport
        .lock()
        .map_err(|error| error.to_string())?
        .start();
    if captured_performance_origin {
        let snapshot = state
            .project
            .lock()
            .map_err(|error| error.to_string())?
            .clone();
        persist_if_configured(&state, &snapshot)?;
    }
    Ok(())
}

#[tauri::command]
pub(super) fn stop_transport(state: tauri::State<AppState>) -> Result<PlaybackReport, String> {
    let stop_link = {
        let project = state.project.lock().map_err(|error| error.to_string())?;
        project.link.enabled && project.link.start_stop_sync
    };
    if stop_link {
        state
            .link
            .request_stop()
            .map_err(|error| error.to_string())?;
    }
    let session = state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .take();
    let report = session.map(PlaybackSession::stop).unwrap_or_default();
    state
        .transport
        .lock()
        .map_err(|error| error.to_string())?
        .stop();
    if !report.scene_launches.is_empty()
        || !report.macro_movements.is_empty()
        || !report.track_mutes.is_empty()
    {
        let mut project = state.project.lock().map_err(|error| error.to_string())?;
        for launch in &report.scene_launches {
            project
                .activate_scene_at(launch.scene_id, launch.time)
                .map_err(|error| error.to_string())?;
            project.performance.push(PerformanceEvent {
                time: launch.time,
                action: PerformanceAction::SceneLaunch {
                    scene_id: launch.scene_id,
                    quantization: launch.quantization,
                },
            });
        }
        for movement in &report.macro_movements {
            project.performance.push(PerformanceEvent {
                time: movement.time,
                action: PerformanceAction::MacroMovement {
                    lane_id: movement.lane_id,
                    probability_milli: movement.probability_milli,
                },
            });
        }
        for mute in &report.track_mutes {
            project.performance.push(PerformanceEvent {
                time: mute.time,
                action: PerformanceAction::TrackMute {
                    track_id: mute.track_id,
                    muted: mute.muted,
                },
            });
        }
        project.performance.sort_by_key(|event| event.time);
        let snapshot = project.clone();
        drop(project);
        persist_if_configured(&state, &snapshot)?;
    }
    Ok(report)
}

#[tauri::command]
pub(super) fn transport_state(state: tauri::State<AppState>) -> &'static str {
    match state
        .transport
        .lock()
        .expect("transport mutex poisoned")
        .state
    {
        TransportState::Stopped => "stopped",
        TransportState::Playing => "playing",
    }
}

#[tauri::command]
pub(super) fn playback_status(state: tauri::State<AppState>) -> Result<PlaybackLiveStatus, String> {
    let playback = state.playback.lock().map_err(|error| error.to_string())?;
    playback
        .as_ref()
        .map_or_else(
            || Ok(PlaybackLiveStatus::default()),
            |session| session.live_status(),
        )
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(super) fn panic_midi(state: tauri::State<AppState>) -> Result<PanicReport, String> {
    let playback = state.playback.lock().map_err(|error| error.to_string())?;
    if let Some(session) = playback.as_ref() {
        return session.panic().map_err(|error| error.to_string());
    }
    drop(playback);
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    panic_project(&project).map_err(|error| error.to_string())
}

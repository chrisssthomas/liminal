use super::*;
use crate::native_task::{MIDI_OPERATION_TIMEOUT, bounded_native_call};
use std::convert::Infallible;
use std::sync::atomic::{AtomicU8, Ordering as AtomicOrdering};

const TRANSPORT_IDLE: u8 = 0;
const TRANSPORT_STARTING: u8 = 1;
const TRANSPORT_STOPPING: u8 = 2;

struct TransportTransitionGuard {
    state: Arc<AtomicU8>,
}

impl TransportTransitionGuard {
    fn begin(state: &AppState, transition: u8) -> Result<Self, String> {
        state
            .transport_transition
            .compare_exchange(
                TRANSPORT_IDLE,
                transition,
                AtomicOrdering::AcqRel,
                AtomicOrdering::Acquire,
            )
            .map_err(|active| match active {
                TRANSPORT_STARTING => "transport is already starting".to_owned(),
                TRANSPORT_STOPPING => "transport is already stopping".to_owned(),
                _ => "transport is busy".to_owned(),
            })?;
        Ok(Self {
            state: Arc::clone(&state.transport_transition),
        })
    }
}

impl Drop for TransportTransitionGuard {
    fn drop(&mut self) {
        self.state.store(TRANSPORT_IDLE, AtomicOrdering::Release);
    }
}

#[tauri::command]
pub(super) async fn start_transport(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let _transition = TransportTransitionGuard::begin(&state, TRANSPORT_STARTING)?;
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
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

    let playback_project = project.clone();
    let external_clock = project
        .midi_clock_slave
        .enabled
        .then(|| state.clock.snapshot());
    let session = bounded_native_call(
        "MIDI transport startup",
        MIDI_OPERATION_TIMEOUT,
        move || {
            let session = if playback_project.midi_clock_slave.enabled {
                PlaybackSession::start_routed_external_clock(playback_project)
            } else {
                PlaybackSession::start_routed_delayed(playback_project, delay_micros)
            }?;
            if let Some(clock) = external_clock
                && clock.running
            {
                session.external_transport(
                    clock
                        .last_transport
                        .unwrap_or(liminal_midi::MidiClockTransport::Continue),
                    clock.tempo_bpm,
                    clock.song_position_sixteenths,
                )?;
            }
            Ok::<_, liminal_midi::MidiError>(session)
        },
    )
    .await;
    let session = match session {
        Ok(session) => session,
        Err(error) => {
            if published_link_start {
                let _ = state.link.request_stop();
            }
            return Err(error);
        }
    };

    let snapshot_to_persist = {
        let mut current = state.project.lock().map_err(|error| error.to_string())?;
        if project.link.enabled {
            current.tempo_bpm = project.tempo_bpm;
        }
        if captured_performance_origin && current.performance_origin.is_none() {
            current.performance_origin = project.performance_origin;
            Some(current.clone())
        } else {
            None
        }
    };
    if let Some(snapshot) = snapshot_to_persist
        && let Err(error) = persist_if_configured(&state, &snapshot)
    {
        if published_link_start {
            let _ = state.link.request_stop();
        }
        drop(session);
        return Err(error);
    }
    *state.playback.lock().map_err(|error| error.to_string())? = Some(session);
    state
        .transport
        .lock()
        .map_err(|error| error.to_string())?
        .start();
    Ok(())
}

#[tauri::command]
pub(super) async fn stop_transport(
    state: tauri::State<'_, AppState>,
) -> Result<PlaybackReport, String> {
    let _transition = TransportTransitionGuard::begin(&state, TRANSPORT_STOPPING)?;
    let stop_link = {
        let project = state.project.lock().map_err(|error| error.to_string())?;
        project.link.enabled && project.link.start_stop_sync
    };
    let link_error = stop_link
        .then(|| state.link.request_stop().map_err(|error| error.to_string()))
        .transpose()
        .err();
    let session = state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .take();
    state
        .transport
        .lock()
        .map_err(|error| error.to_string())?
        .stop();
    let report = if let Some(session) = session {
        bounded_native_call(
            "MIDI transport shutdown",
            MIDI_OPERATION_TIMEOUT,
            move || Ok::<_, Infallible>(session.stop()),
        )
        .await?
    } else {
        PlaybackReport::default()
    };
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
    if let Some(error) = link_error {
        return Err(format!("MIDI stopped, but Link stop failed: {error}"));
    }
    Ok(report)
}

#[tauri::command]
pub(super) fn transport_state(state: tauri::State<AppState>) -> &'static str {
    match state.transport_transition.load(AtomicOrdering::Acquire) {
        TRANSPORT_STARTING => return "starting",
        TRANSPORT_STOPPING => return "stopping",
        _ => {}
    }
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
pub(super) async fn panic_midi(state: tauri::State<'_, AppState>) -> Result<PanicReport, String> {
    let playback = Arc::clone(&state.playback);
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    bounded_native_call("MIDI panic", MIDI_OPERATION_TIMEOUT, move || {
        let playback = playback.lock().map_err(|error| {
            liminal_midi::MidiError::Render(format!("playback lock failed: {error}"))
        })?;
        if let Some(session) = playback.as_ref() {
            session.panic()
        } else {
            panic_project(&project)
        }
    })
    .await
}

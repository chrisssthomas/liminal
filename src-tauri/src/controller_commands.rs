use std::sync::atomic::AtomicU64;
use std::time::Instant;

use liminal_control::{
    ControllerMapper, ResolvedControllerAction, apply_resolved_action, learn_source,
    resolve_controller_action,
};
use liminal_core::{
    ControllerMapping, ControllerMappingId, ControllerMappingMode, ControllerTarget,
    MidiControlSource,
};
use liminal_midi::{InputEventTap, MidiClockState};

use super::*;

const CONTROLLER_PERSIST_DELAY: Duration = Duration::from_millis(250);

pub(super) struct ControllerLearnRequest {
    name: String,
    target: ControllerTarget,
    mode: ControllerMappingMode,
}

#[derive(Default)]
pub(super) struct ControllerRuntimeState {
    messages_seen: AtomicU64,
    actions_applied: AtomicU64,
    tap_dropped: AtomicU64,
    last_action: Mutex<Option<String>>,
    last_error: Mutex<Option<String>>,
}

#[derive(Serialize)]
pub(super) struct UiControllerRuntimeStatus {
    learn_armed: bool,
    messages_seen: u64,
    actions_applied: u64,
    tap_dropped: u64,
    last_action: Option<String>,
    last_error: Option<String>,
}

pub(super) struct ControllerInputWorker {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl ControllerInputWorker {
    fn start(
        tap: InputEventTap,
        project: Arc<Mutex<Project>>,
        project_path: Arc<Mutex<Option<PathBuf>>>,
        playback: Arc<Mutex<Option<PlaybackSession>>>,
        runtime: Arc<ControllerRuntimeState>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("liminal-controller-input".into())
            .spawn(move || {
                let mut mapper = ControllerMapper::default();
                let mut pending_save: Option<(Project, Instant)> = None;
                while !worker_stop.load(Ordering::Acquire) {
                    runtime
                        .tap_dropped
                        .store(tap.dropped_messages(), Ordering::Relaxed);
                    match tap.recv_timeout(Duration::from_millis(20)) {
                        Ok(Some(event)) => {
                            runtime.messages_seen.fetch_add(1, Ordering::Relaxed);
                            let mappings = match project.lock() {
                                Ok(project) => project.controller_mappings.clone(),
                                Err(error) => {
                                    record_error(&runtime, error.to_string());
                                    break;
                                }
                            };
                            for action in mapper.process(&mappings, &event.bytes) {
                                match apply_live_action(&project, &playback, &action) {
                                    Ok((description, snapshot)) => {
                                        runtime.actions_applied.fetch_add(1, Ordering::Relaxed);
                                        if let Ok(mut last) = runtime.last_action.lock() {
                                            *last = Some(description);
                                        }
                                        if let Ok(mut error) = runtime.last_error.lock() {
                                            *error = None;
                                        }
                                        if let Some(snapshot) = snapshot {
                                            pending_save = Some((snapshot, Instant::now()));
                                        }
                                    }
                                    Err(error) => record_error(&runtime, error),
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(error) => {
                            record_error(&runtime, error.to_string());
                            break;
                        }
                    }
                    if pending_save
                        .as_ref()
                        .is_some_and(|(_, changed)| changed.elapsed() >= CONTROLLER_PERSIST_DELAY)
                        && let Some((snapshot, _)) = pending_save.take()
                        && let Err(error) = persist_controller_snapshot(&project_path, &snapshot)
                    {
                        record_error(&runtime, error);
                    }
                }
                if let Some((snapshot, _)) = pending_save
                    && let Err(error) = persist_controller_snapshot(&project_path, &snapshot)
                {
                    record_error(&runtime, error);
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for ControllerInputWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(super) fn connect_input_runtime_owned(
    port_id: &str,
    clock: Arc<MidiClockState>,
    project: Arc<Mutex<Project>>,
    project_path: Arc<Mutex<Option<PathBuf>>>,
    playback: Arc<Mutex<Option<PlaybackSession>>>,
    runtime: Arc<ControllerRuntimeState>,
) -> Result<(InputMonitor, ControllerInputWorker), String> {
    let (monitor, tap) = InputMonitor::connect_with_clock_state_and_tap(port_id, Some(clock))
        .map_err(|error| error.to_string())?;
    let worker = ControllerInputWorker::start(tap, project, project_path, playback, runtime)?;
    Ok((monitor, worker))
}

pub(super) fn install_input_runtime(
    state: &AppState,
    monitor: InputMonitor,
    worker: ControllerInputWorker,
) -> Result<(), String> {
    *state
        .controller_worker
        .lock()
        .map_err(|error| error.to_string())? = Some(worker);
    *state
        .input_monitor
        .lock()
        .map_err(|error| error.to_string())? = Some(monitor);
    Ok(())
}

fn apply_live_action(
    project: &Mutex<Project>,
    playback: &Mutex<Option<PlaybackSession>>,
    action: &liminal_control::ControllerAction,
) -> Result<(String, Option<Project>), String> {
    let resolved = {
        let project = project.lock().map_err(|error| error.to_string())?;
        resolve_controller_action(&project, action).map_err(|error| error.to_string())?
    };
    let playing = {
        let playback = playback.lock().map_err(|error| error.to_string())?;
        if let Some(session) = playback.as_ref() {
            match resolved {
                ResolvedControllerAction::SetProbability {
                    lane_id,
                    probability_milli,
                } => session
                    .set_probability(lane_id, probability_milli)
                    .map_err(|error| error.to_string())?,
                ResolvedControllerAction::LaunchScene {
                    scene_id,
                    quantization,
                } => session
                    .launch_scene(scene_id, quantization)
                    .map_err(|error| error.to_string())?,
                ResolvedControllerAction::SetTrackMute { track_id, muted } => session
                    .set_track_mute(track_id, muted)
                    .map_err(|error| error.to_string())?,
            }
            true
        } else {
            false
        }
    };
    let mut project = project.lock().map_err(|error| error.to_string())?;
    apply_resolved_action(&mut project, &resolved).map_err(|error| error.to_string())?;
    let description = describe_action(&resolved);
    let snapshot = (!playing).then(|| project.clone());
    Ok((description, snapshot))
}

fn describe_action(action: &ResolvedControllerAction) -> String {
    match *action {
        ResolvedControllerAction::SetProbability {
            lane_id,
            probability_milli,
        } => format!("lane {} probability {}", lane_id.0, probability_milli),
        ResolvedControllerAction::LaunchScene {
            scene_id,
            quantization,
        } => format!("scene {} launch {:?}", scene_id.0, quantization),
        ResolvedControllerAction::SetTrackMute { track_id, muted } => format!(
            "track {} {}",
            track_id.0,
            if muted { "muted" } else { "unmuted" }
        ),
    }
}

fn persist_controller_snapshot(
    project_path: &Mutex<Option<PathBuf>>,
    project: &Project,
) -> Result<(), String> {
    let path = project_path
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    if let Some(path) = path {
        save_project(&path, project).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn record_error(runtime: &ControllerRuntimeState, error: String) {
    if let Ok(mut last_error) = runtime.last_error.lock() {
        *last_error = Some(error);
    }
}

fn parse_quantization(value: &str) -> Result<LaunchQuantization, String> {
    match value {
        "immediate" => Ok(LaunchQuantization::Immediate),
        "step" => Ok(LaunchQuantization::Step),
        "beat" => Ok(LaunchQuantization::Beat),
        "bar" => Ok(LaunchQuantization::Bar),
        "2_bars" => Ok(LaunchQuantization::Bars(2)),
        "4_bars" => Ok(LaunchQuantization::Bars(4)),
        "common_pattern" => Ok(LaunchQuantization::CommonPatternBoundary),
        _ => Err(format!("unknown launch quantization: {value}")),
    }
}

#[tauri::command]
pub(super) fn arm_controller_learn(
    state: tauri::State<AppState>,
    name: String,
    target_kind: String,
    target_id: u64,
    minimum: u16,
    maximum: u16,
    quantization: String,
) -> Result<(), String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let (target, mode) = match target_kind.as_str() {
        "probability" => {
            let lane_id = ProceduralLaneId(target_id);
            if !project
                .procedural_lanes
                .iter()
                .any(|lane| lane.id == lane_id)
            {
                return Err(format!("procedural lane {target_id} does not exist"));
            }
            if minimum > maximum || maximum > 1_000 {
                return Err("probability mapping range must be within 0..1000".into());
            }
            (
                ControllerTarget::ProceduralProbability { lane_id },
                ControllerMappingMode::Absolute { minimum, maximum },
            )
        }
        "scene" => {
            let scene_id = SceneId(target_id);
            if !project.scenes.iter().any(|scene| scene.id == scene_id) {
                return Err(format!("scene {target_id} does not exist"));
            }
            (
                ControllerTarget::SceneLaunch {
                    scene_id,
                    quantization: parse_quantization(&quantization)?,
                },
                ControllerMappingMode::Trigger { threshold: 1 },
            )
        }
        "track_mute" => {
            let track_id = TrackId(target_id);
            if !project.tracks.iter().any(|track| track.id == track_id) {
                return Err(format!("track {target_id} does not exist"));
            }
            (
                ControllerTarget::TrackMute { track_id },
                ControllerMappingMode::Toggle { threshold: 1 },
            )
        }
        _ => return Err(format!("unknown controller target: {target_kind}")),
    };
    drop(project);
    *state
        .controller_learn
        .lock()
        .map_err(|error| error.to_string())? = Some(ControllerLearnRequest {
        name: name.trim().to_owned(),
        target,
        mode,
    });
    Ok(())
}

#[tauri::command]
pub(super) fn cancel_controller_learn(state: tauri::State<AppState>) -> Result<(), String> {
    *state
        .controller_learn
        .lock()
        .map_err(|error| error.to_string())? = None;
    Ok(())
}

pub(super) fn apply_pending_learn(state: &AppState, events: &[InputEvent]) -> Result<bool, String> {
    let Some(source) = events.iter().find_map(|event| learn_source(&event.bytes)) else {
        return Ok(false);
    };
    let Some(request) = state
        .controller_learn
        .lock()
        .map_err(|error| error.to_string())?
        .take()
    else {
        return Ok(false);
    };
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let next_id = candidate
        .controller_mappings
        .iter()
        .map(|mapping| mapping.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "controller mapping ID space is exhausted".to_owned())?;
    let name = if request.name.is_empty() {
        format!("Mapping {next_id}")
    } else {
        request.name
    };
    candidate.controller_mappings.push(ControllerMapping {
        id: ControllerMappingId(next_id),
        name,
        source,
        target: request.target,
        mode: request.mode,
        enabled: true,
    });
    commit_project(state, candidate)?;
    Ok(true)
}

#[tauri::command]
pub(super) fn set_controller_mapping_enabled(
    state: tauri::State<AppState>,
    mapping_id: u64,
    enabled: bool,
) -> Result<UiProject, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let mapping = candidate
        .controller_mappings
        .iter_mut()
        .find(|mapping| mapping.id == ControllerMappingId(mapping_id))
        .ok_or_else(|| format!("controller mapping {mapping_id} does not exist"))?;
    mapping.enabled = enabled;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn set_controller_mapping_omni(
    state: tauri::State<AppState>,
    mapping_id: u64,
    omni: bool,
) -> Result<UiProject, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let mapping = candidate
        .controller_mappings
        .iter_mut()
        .find(|mapping| mapping.id == ControllerMappingId(mapping_id))
        .ok_or_else(|| format!("controller mapping {mapping_id} does not exist"))?;
    match &mut mapping.source {
        MidiControlSource::ControlChange { channel, .. }
        | MidiControlSource::Note { channel, .. } => {
            if omni {
                *channel = None;
            } else if channel.is_none() {
                return Err("learn the mapping again to restore a specific MIDI channel".into());
            }
        }
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn remove_controller_mapping(
    state: tauri::State<AppState>,
    mapping_id: u64,
) -> Result<UiProject, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let before = candidate.controller_mappings.len();
    candidate
        .controller_mappings
        .retain(|mapping| mapping.id != ControllerMappingId(mapping_id));
    if candidate.controller_mappings.len() == before {
        return Err(format!("controller mapping {mapping_id} does not exist"));
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn controller_runtime_status(
    state: tauri::State<AppState>,
) -> Result<UiControllerRuntimeStatus, String> {
    Ok(UiControllerRuntimeStatus {
        learn_armed: state
            .controller_learn
            .lock()
            .map_err(|error| error.to_string())?
            .is_some(),
        messages_seen: state
            .controller_runtime
            .messages_seen
            .load(Ordering::Relaxed),
        actions_applied: state
            .controller_runtime
            .actions_applied
            .load(Ordering::Relaxed),
        tap_dropped: state.controller_runtime.tap_dropped.load(Ordering::Relaxed),
        last_action: state
            .controller_runtime
            .last_action
            .lock()
            .map_err(|error| error.to_string())?
            .clone(),
        last_error: state
            .controller_runtime
            .last_error
            .lock()
            .map_err(|error| error.to_string())?
            .clone(),
    })
}

use crate::controller_commands;
use crate::recording::RecordingCapture;
use liminal_core::Project;
use liminal_engine::Transport;
use liminal_link::LinkController;
use liminal_midi::{
    InputConnectionStatus, InputEvent, InputMonitor, MidiClockState, PlaybackSession,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub(super) const HISTORY_LIMIT: usize = 128;

#[derive(Default)]
pub(super) struct EditHistory {
    pub(super) undo: Vec<Project>,
    pub(super) redo: Vec<Project>,
}

#[derive(Serialize)]
pub(super) struct HistoryStatus {
    pub(super) can_undo: bool,
    pub(super) can_redo: bool,
}

pub(super) struct LinkTempoMonitor {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) worker: Option<JoinHandle<()>>,
}

impl LinkTempoMonitor {
    pub(super) fn start(
        project: Arc<Mutex<Project>>,
        playback: Arc<Mutex<Option<PlaybackSession>>>,
        link: Arc<LinkController>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("liminal-link-tempo".into())
            .spawn(move || {
                while !worker_stop.load(Ordering::Acquire) {
                    let enabled = project
                        .lock()
                        .map(|project| project.link.enabled)
                        .unwrap_or(false);
                    if enabled {
                        let _ = follow_link_tempo_once(&project, &playback, &link);
                    }
                    thread::sleep(if enabled {
                        Duration::from_millis(20)
                    } else {
                        Duration::from_millis(250)
                    });
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for LinkTempoMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(super) fn follow_link_tempo_once(
    project: &Mutex<Project>,
    playback: &Mutex<Option<PlaybackSession>>,
    link: &LinkController,
) -> Result<(), String> {
    let (enabled, quantum, current_tempo) = {
        let project = project.lock().map_err(|error| error.to_string())?;
        (
            project.link.enabled,
            f64::from(project.link.quantum),
            project.tempo_bpm,
        )
    };
    if !enabled {
        return Ok(());
    }
    let snapshot = link.snapshot(quantum).map_err(|error| error.to_string())?;
    if (snapshot.tempo_bpm - current_tempo).abs() <= 0.000_1 {
        return Ok(());
    }
    if let Some(session) = playback.lock().map_err(|error| error.to_string())?.as_ref() {
        session
            .set_tempo(snapshot.tempo_bpm)
            .map_err(|error| error.to_string())?;
    }
    let mut project = project.lock().map_err(|error| error.to_string())?;
    if project.link.enabled {
        project.tempo_bpm = snapshot.tempo_bpm;
    }
    Ok(())
}

pub(super) struct ExternalClockMonitor {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) worker: Option<JoinHandle<()>>,
}

impl ExternalClockMonitor {
    pub(super) fn start(
        project: Arc<Mutex<Project>>,
        playback: Arc<Mutex<Option<PlaybackSession>>>,
        clock: Arc<MidiClockState>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("liminal-external-clock".into())
            .spawn(move || {
                let mut last_transport_generation = 0;
                while !worker_stop.load(Ordering::Acquire) {
                    let snapshot = clock.snapshot();
                    let (enabled, current_tempo) = match project.lock() {
                        Ok(project) => (project.midi_clock_slave.enabled, project.tempo_bpm),
                        Err(_) => break,
                    };
                    if !enabled {
                        last_transport_generation = snapshot.transport_generation;
                        thread::sleep(Duration::from_millis(250));
                        continue;
                    }

                    if snapshot.synchronized
                        && let Some(tempo_bpm) = snapshot.tempo_bpm
                        && (tempo_bpm - current_tempo).abs() > 0.01
                    {
                        if let Ok(playback) = playback.lock()
                            && let Some(session) = playback.as_ref()
                        {
                            match session.set_tempo(tempo_bpm) {
                                Ok(()) => clock.clear_bridge_error(),
                                Err(error) => clock.record_bridge_error(format!(
                                    "failed to apply external Clock tempo: {error}"
                                )),
                            }
                        }
                        if let Ok(mut project) = project.lock()
                            && project.midi_clock_slave.enabled
                        {
                            project.tempo_bpm = tempo_bpm;
                        }
                    }

                    if snapshot.transport_generation != last_transport_generation {
                        last_transport_generation = snapshot.transport_generation;
                        if let Some(transport) = snapshot.last_transport
                            && let Ok(playback) = playback.lock()
                            && let Some(session) = playback.as_ref()
                        {
                            match session.external_transport(
                                transport,
                                snapshot.tempo_bpm,
                                snapshot.song_position_sixteenths,
                            ) {
                                Ok(()) => clock.clear_bridge_error(),
                                Err(error) => clock.record_bridge_error(format!(
                                    "failed to apply external Clock transport: {error}"
                                )),
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for ExternalClockMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
pub(super) struct AppState {
    pub(super) project: Arc<Mutex<Project>>,
    pub(super) project_path: Arc<Mutex<Option<PathBuf>>>,
    pub(super) history: Arc<Mutex<EditHistory>>,
    pub(super) transport: Mutex<Transport>,
    pub(super) playback: Arc<Mutex<Option<PlaybackSession>>>,
    pub(super) transport_transition: Arc<std::sync::atomic::AtomicU8>,
    pub(super) input_monitor: Mutex<Option<InputMonitor>>,
    pub(super) recording: Mutex<Option<RecordingCapture>>,
    pub(super) controller_worker: Mutex<Option<controller_commands::ControllerInputWorker>>,
    pub(super) controller_runtime: Arc<controller_commands::ControllerRuntimeState>,
    pub(super) controller_learn: Mutex<Option<controller_commands::ControllerLearnRequest>>,
    pub(super) link: Arc<LinkController>,
    pub(super) clock: Arc<MidiClockState>,
    pub(super) _link_tempo_monitor: LinkTempoMonitor,
    pub(super) _external_clock_monitor: ExternalClockMonitor,
}

#[derive(Serialize)]
pub(super) struct InputSnapshot {
    pub(super) connection: Option<InputConnectionStatus>,
    pub(super) events: Vec<InputEvent>,
    pub(super) dropped_messages: u64,
    pub(super) controller_mapping_learned: bool,
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use liminal_core::{
    LaunchQuantization, PerformanceAction, ProceduralLaneId, Project, SceneId, TrackId,
};
use liminal_engine::{
    RenderedEvent, TuningRenderState, render_with_tuning_state, scene_launch_boundary,
};
use liminal_time::MusicalTime;

use crate::clock::MidiClockTransport;
use crate::diagnostics::{
    MacroMovementReport, PanicReport, PendingSceneStatus, PlaybackDiagnostic, PlaybackLiveStatus,
    PlaybackReport, SceneLaunchReport, TrackMuteReport, summarize_timing,
};
use crate::routing::{
    ActiveNoteTracker, MidiRouter, NativeMidiRouter, SingleSinkRouter, event_message,
};
use crate::{MidiError, MidiSink, NativeMidiSink};

mod recovery;

use recovery::{append_unique_errors, push_unique_error, recover_reconnected_routes};

const DIAGNOSTIC_CAPACITY: usize = 4096;
const COMMAND_QUEUE_CAPACITY: usize = 64;

#[derive(Debug)]
enum PlaybackCommand {
    LaunchScene {
        scene_id: SceneId,
        quantization: LaunchQuantization,
    },
    SetProbability {
        lane_id: ProceduralLaneId,
        probability_milli: u16,
    },
    SetTrackMute {
        track_id: TrackId,
        muted: bool,
    },
    SetTempo {
        tempo_bpm: f64,
    },
    ExternalTransport {
        transport: MidiClockTransport,
        tempo_bpm: Option<f64>,
        song_position_sixteenths: u16,
    },
    Panic {
        response: SyncSender<PanicReport>,
    },
}

#[derive(Debug)]
struct PendingSceneLaunch {
    scene_id: SceneId,
    target: MusicalTime,
    quantization: LaunchQuantization,
}

fn publish_live_status(
    live_status: &Mutex<PlaybackLiveStatus>,
    position: MusicalTime,
    pending: &[PendingSceneLaunch],
    project: &Project,
    routes: Vec<crate::RouteStatus>,
) {
    let pending_scene = pending
        .iter()
        .min_by_key(|launch| launch.target)
        .map(|launch| PendingSceneStatus {
            scene_id: launch.scene_id,
            target: launch.target,
            quantization: launch.quantization,
            evolution_policy: project
                .scenes
                .iter()
                .find(|scene| scene.id == launch.scene_id)
                .map_or_else(Default::default, |scene| scene.evolution_policy),
        });
    if let Ok(mut status) = live_status.try_lock() {
        status.position = position;
        status.active_scene = project.active_scene;
        status.pending_scene = pending_scene;
        status.routes = routes;
    }
}
pub struct PlaybackSession {
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    commands: SyncSender<PlaybackCommand>,
    live_status: Arc<Mutex<PlaybackLiveStatus>>,
    worker: Option<JoinHandle<PlaybackReport>>,
}

impl PlaybackSession {
    pub fn start(project: Project, output_port_id: &str) -> Result<Self, MidiError> {
        Self::start_delayed(project, output_port_id, 0)
    }

    pub fn start_delayed(
        project: Project,
        output_port_id: &str,
        delay_micros: u64,
    ) -> Result<Self, MidiError> {
        let sink = NativeMidiSink::connect(output_port_id)?;
        Self::start_with_sink_delayed(project, Box::new(sink), delay_micros)
    }

    pub fn start_routed(project: Project) -> Result<Self, MidiError> {
        Self::start_routed_delayed(project, 0)
    }

    pub fn start_routed_delayed(project: Project, delay_micros: u64) -> Result<Self, MidiError> {
        let router = NativeMidiRouter::connect(&project)?;
        Self::start_with_router_delayed(project, Box::new(router), delay_micros, false)
    }

    pub fn start_routed_external_clock(project: Project) -> Result<Self, MidiError> {
        let router = NativeMidiRouter::connect(&project)?;
        Self::start_with_router_delayed(project, Box::new(router), 0, true)
    }
    pub fn start_with_sink(project: Project, sink: Box<dyn MidiSink>) -> Result<Self, MidiError> {
        Self::start_with_sink_delayed(project, sink, 0)
    }

    pub fn start_with_sink_delayed(
        project: Project,
        sink: Box<dyn MidiSink>,
        delay_micros: u64,
    ) -> Result<Self, MidiError> {
        Self::start_with_router_delayed(
            project,
            Box::new(SingleSinkRouter { sink }),
            delay_micros,
            false,
        )
    }

    pub(crate) fn start_with_router_delayed(
        project: Project,
        router: Box<dyn MidiRouter>,
        delay_micros: u64,
        initially_paused: bool,
    ) -> Result<Self, MidiError> {
        project
            .validate()
            .map_err(|error| MidiError::Render(error.to_string()))?;
        let stop = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(initially_paused));
        let live_status = Arc::new(Mutex::new(PlaybackLiveStatus::default()));
        let worker_stop = Arc::clone(&stop);
        let worker_paused = Arc::clone(&paused);
        let worker_live_status = Arc::clone(&live_status);
        let (commands, command_receiver) = mpsc::sync_channel(COMMAND_QUEUE_CAPACITY);
        let startup_delay = Duration::from_micros(delay_micros).max(Duration::from_millis(10));
        let worker = thread::Builder::new()
            .name("liminal-midi-scheduler".into())
            .spawn(move || {
                playback_worker(
                    project,
                    router,
                    worker_stop,
                    worker_paused,
                    worker_live_status,
                    command_receiver,
                    startup_delay,
                )
            })
            .map_err(|error| MidiError::ThreadStart(error.to_string()))?;
        Ok(Self {
            stop,
            paused,
            commands,
            live_status,
            worker: Some(worker),
        })
    }

    pub fn launch_scene(
        &self,
        scene_id: SceneId,
        quantization: LaunchQuantization,
    ) -> Result<(), MidiError> {
        self.commands
            .try_send(PlaybackCommand::LaunchScene {
                scene_id,
                quantization,
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => MidiError::CommandQueueFull,
                TrySendError::Disconnected(_) => MidiError::CommandQueueDisconnected,
            })
    }

    pub fn set_probability(
        &self,
        lane_id: ProceduralLaneId,
        probability_milli: u16,
    ) -> Result<(), MidiError> {
        if probability_milli > 1_000 {
            return Err(MidiError::Render(
                "probability must be between 0 and 1000".into(),
            ));
        }
        self.commands
            .try_send(PlaybackCommand::SetProbability {
                lane_id,
                probability_milli,
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => MidiError::CommandQueueFull,
                TrySendError::Disconnected(_) => MidiError::CommandQueueDisconnected,
            })
    }

    pub fn set_track_mute(&self, track_id: TrackId, muted: bool) -> Result<(), MidiError> {
        self.commands
            .try_send(PlaybackCommand::SetTrackMute { track_id, muted })
            .map_err(|error| match error {
                TrySendError::Full(_) => MidiError::CommandQueueFull,
                TrySendError::Disconnected(_) => MidiError::CommandQueueDisconnected,
            })
    }

    pub fn set_tempo(&self, tempo_bpm: f64) -> Result<(), MidiError> {
        if !tempo_bpm.is_finite() || tempo_bpm <= 0.0 {
            return Err(MidiError::Render(
                "tempo must be finite and positive".into(),
            ));
        }
        self.commands
            .try_send(PlaybackCommand::SetTempo { tempo_bpm })
            .map_err(|error| match error {
                TrySendError::Full(_) => MidiError::CommandQueueFull,
                TrySendError::Disconnected(_) => MidiError::CommandQueueDisconnected,
            })
    }

    pub fn external_transport(
        &self,
        transport: MidiClockTransport,
        tempo_bpm: Option<f64>,
        song_position_sixteenths: u16,
    ) -> Result<(), MidiError> {
        if tempo_bpm.is_some_and(|tempo| !tempo.is_finite() || tempo <= 0.0) {
            return Err(MidiError::Render(
                "external tempo must be finite and positive".into(),
            ));
        }
        if transport == MidiClockTransport::Stop {
            self.paused.store(true, Ordering::Release);
        }
        let result = self
            .commands
            .try_send(PlaybackCommand::ExternalTransport {
                transport,
                tempo_bpm,
                song_position_sixteenths,
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => MidiError::CommandQueueFull,
                TrySendError::Disconnected(_) => MidiError::CommandQueueDisconnected,
            });
        if result.is_ok() && transport != MidiClockTransport::Stop {
            self.paused.store(false, Ordering::Release);
        }
        result
    }

    pub fn live_status(&self) -> Result<PlaybackLiveStatus, MidiError> {
        self.live_status
            .lock()
            .map(|status| status.clone())
            .map_err(|error| MidiError::Render(error.to_string()))
    }

    pub fn panic(&self) -> Result<PanicReport, MidiError> {
        let (response, receiver) = mpsc::sync_channel(1);
        self.commands
            .try_send(PlaybackCommand::Panic { response })
            .map_err(|error| match error {
                TrySendError::Full(_) => MidiError::CommandQueueFull,
                TrySendError::Disconnected(_) => MidiError::CommandQueueDisconnected,
            })?;
        receiver
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| MidiError::CommandResponseTimeout)
    }
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }
    pub fn stop(mut self) -> PlaybackReport {
        self.stop.store(true, Ordering::Release);
        self.join_worker()
    }

    fn join_worker(&mut self) -> PlaybackReport {
        let Some(worker) = self.worker.take() else {
            return PlaybackReport::default();
        };
        worker.join().unwrap_or_else(|_| PlaybackReport {
            failures: vec![MidiError::ThreadPanicked],
            ..PlaybackReport::default()
        })
    }
}

impl Drop for PlaybackSession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.join_worker();
    }
}

fn playback_worker(
    mut project: Project,
    mut router: Box<dyn MidiRouter>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    live_status: Arc<Mutex<PlaybackLiveStatus>>,
    commands: Receiver<PlaybackCommand>,
    startup_delay: Duration,
) -> PlaybackReport {
    let mut report = PlaybackReport::default();
    let mut tracker = ActiveNoteTracker::default();
    let mut tuning_state = TuningRenderState::default();
    let source_project = project.clone();
    let mut replay_events = if project.performance_replay_enabled {
        if let Err(error) = project.restore_performance_origin() {
            report.failures.push(MidiError::Render(error.to_string()));
            return report;
        }
        project.performance.clone()
    } else {
        Vec::new()
    };
    replay_events.sort_by_key(|event| event.time);
    let mut replay_cursor = 0_usize;
    let mut epoch = Instant::now() + startup_delay;
    let mut window_epoch = epoch;
    let mut timeline_micros = 0_i64;
    let window_size = MusicalTime::new(1, 4).expect("valid scheduler window");
    let mut window_start = project.loop_start;
    let mut pending = Vec::<PendingSceneLaunch>::new();
    let send_clock = project.send_midi_clock;
    let mut clock_tick = match clock_tick_at_or_after(project.loop_start) {
        Ok(tick) => tick,
        Err(error) => {
            report.failures.push(error);
            return report;
        }
    };
    let mut clock_started = false;
    if send_clock {
        wait_until(epoch, &stop, &paused);
        if !stop.load(Ordering::Acquire) && !paused.load(Ordering::Acquire) {
            match router.send_clock(&[0xFA]) {
                Ok(()) => {
                    clock_started = true;
                    report.clock_messages_sent = 1;
                    report.messages_sent = 1;
                }
                Err(error) => {
                    push_unique_error(&mut report.failures, error);
                }
            }
        }
    }

    'playback: while !stop.load(Ordering::Acquire) {
        recover_reconnected_routes(
            router.as_mut(),
            &mut tracker,
            &mut tuning_state,
            window_start,
            paused.load(Ordering::Acquire),
            send_clock,
            &mut clock_started,
            &mut report,
        );
        publish_live_status(
            &live_status,
            window_start,
            &pending,
            &project,
            router.route_statuses(),
        );
        if paused.load(Ordering::Acquire) {
            append_unique_errors(
                &mut report.recovery_failures,
                tracker.recover(router.as_mut()),
            );
            tuning_state.clear();
            match commands.recv_timeout(Duration::from_millis(20)) {
                Ok(PlaybackCommand::Panic { response }) => {
                    let panic = perform_panic(router.as_mut(), &mut tracker, &mut tuning_state);
                    record_panic(&mut report, &panic);
                    let _ = response.try_send(panic);
                }
                Ok(PlaybackCommand::SetTempo { tempo_bpm }) => {
                    project.tempo_bpm = tempo_bpm;
                }
                Ok(PlaybackCommand::ExternalTransport {
                    transport,
                    tempo_bpm,
                    song_position_sixteenths,
                }) => {
                    if transport == MidiClockTransport::Stop {
                        report.external_stops = report.external_stops.saturating_add(1);
                    } else {
                        reset_for_external_transport(
                            &source_project,
                            &mut project,
                            &mut replay_events,
                            &mut replay_cursor,
                            &mut pending,
                            &mut window_start,
                            &mut epoch,
                            &mut window_epoch,
                            &mut timeline_micros,
                            transport,
                            tempo_bpm,
                            song_position_sixteenths,
                            &mut report,
                        );
                    }
                }
                Ok(PlaybackCommand::SetProbability {
                    lane_id,
                    probability_milli,
                }) => {
                    if let Err(error) = apply_probability(&mut project, lane_id, probability_milli)
                    {
                        report.failures.push(error);
                    }
                }
                Ok(PlaybackCommand::SetTrackMute { track_id, muted }) => {
                    if muted {
                        append_unique_errors(
                            &mut report.recovery_failures,
                            tracker.recover(router.as_mut()),
                        );
                        tuning_state.clear();
                    }
                    match apply_track_mute(&mut project, track_id, muted) {
                        Ok(()) => report.track_mutes.push(TrackMuteReport {
                            track_id,
                            time: window_start,
                            muted,
                        }),
                        Err(error) => report.failures.push(error),
                    }
                }
                Ok(PlaybackCommand::LaunchScene {
                    scene_id,
                    quantization,
                }) => match scene_launch_boundary(&project, window_start, quantization) {
                    Ok(target) => pending.push(PendingSceneLaunch {
                        scene_id,
                        target,
                        quantization,
                    }),
                    Err(error) => report.failures.push(MidiError::Render(error.to_string())),
                },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }
        loop {
            match commands.try_recv() {
                Ok(PlaybackCommand::Panic { response }) => {
                    let panic = perform_panic(router.as_mut(), &mut tracker, &mut tuning_state);
                    record_panic(&mut report, &panic);
                    let _ = response.try_send(panic);
                }
                Ok(PlaybackCommand::LaunchScene {
                    scene_id,
                    quantization,
                }) => match scene_launch_boundary(&project, window_start, quantization) {
                    Ok(target) => pending.push(PendingSceneLaunch {
                        scene_id,
                        target,
                        quantization,
                    }),
                    Err(error) => report.failures.push(MidiError::Render(error.to_string())),
                },
                Ok(PlaybackCommand::SetProbability {
                    lane_id,
                    probability_milli,
                }) => match apply_probability(&mut project, lane_id, probability_milli) {
                    Ok(()) => report.macro_movements.push(MacroMovementReport {
                        lane_id,
                        time: window_start,
                        probability_milli,
                    }),
                    Err(error) => report.failures.push(error),
                },
                Ok(PlaybackCommand::SetTrackMute { track_id, muted }) => {
                    if muted {
                        append_unique_errors(
                            &mut report.recovery_failures,
                            tracker.recover(router.as_mut()),
                        );
                        tuning_state.clear();
                    }
                    match apply_track_mute(&mut project, track_id, muted) {
                        Ok(()) => report.track_mutes.push(TrackMuteReport {
                            track_id,
                            time: window_start,
                            muted,
                        }),
                        Err(error) => report.failures.push(error),
                    }
                }
                Ok(PlaybackCommand::SetTempo { tempo_bpm }) => {
                    project.tempo_bpm = tempo_bpm;
                }
                Ok(PlaybackCommand::ExternalTransport {
                    transport,
                    tempo_bpm,
                    song_position_sixteenths,
                }) => {
                    if transport == MidiClockTransport::Stop {
                        report.external_stops = report.external_stops.saturating_add(1);
                    } else {
                        append_unique_errors(
                            &mut report.recovery_failures,
                            tracker.recover(router.as_mut()),
                        );
                        tuning_state.clear();
                        reset_for_external_transport(
                            &source_project,
                            &mut project,
                            &mut replay_events,
                            &mut replay_cursor,
                            &mut pending,
                            &mut window_start,
                            &mut epoch,
                            &mut window_epoch,
                            &mut timeline_micros,
                            transport,
                            tempo_bpm,
                            song_position_sixteenths,
                            &mut report,
                        );
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        while let Some(event) = replay_events.get(replay_cursor) {
            if event.time > window_start {
                break;
            }
            match event.action {
                PerformanceAction::SceneLaunch { scene_id, .. } => {
                    append_unique_errors(
                        &mut report.recovery_failures,
                        tracker.recover(router.as_mut()),
                    );
                    tuning_state.clear();
                    if let Err(error) = project.activate_scene_at(scene_id, event.time) {
                        report.failures.push(MidiError::Render(error.to_string()));
                        break 'playback;
                    }
                }
                PerformanceAction::MacroMovement {
                    lane_id,
                    probability_milli,
                } => {
                    if let Err(error) = apply_probability(&mut project, lane_id, probability_milli)
                    {
                        report.failures.push(error);
                        break 'playback;
                    }
                }
                PerformanceAction::TrackMute { track_id, muted } => {
                    if muted {
                        append_unique_errors(
                            &mut report.recovery_failures,
                            tracker.recover(router.as_mut()),
                        );
                        tuning_state.clear();
                    }
                    if let Err(error) = apply_track_mute(&mut project, track_id, muted) {
                        report.failures.push(error);
                        break 'playback;
                    }
                }
            }
            replay_cursor += 1;
            report.performance_events_replayed =
                report.performance_events_replayed.saturating_add(1);
        }
        pending.sort_by_key(|launch| launch.target);
        let mut remaining = Vec::with_capacity(pending.len());
        for launch in pending.drain(..) {
            if launch.target <= window_start {
                append_unique_errors(
                    &mut report.recovery_failures,
                    tracker.recover(router.as_mut()),
                );
                tuning_state.clear();
                match project.activate_scene_at(launch.scene_id, launch.target) {
                    Ok(()) => report.scene_launches.push(SceneLaunchReport {
                        scene_id: launch.scene_id,
                        time: window_start,
                        quantization: launch.quantization,
                    }),
                    Err(error) => report.failures.push(MidiError::Render(error.to_string())),
                }
            } else {
                remaining.push(launch);
            }
        }
        pending = remaining;

        let nominal_window_end = match window_start.checked_add(window_size) {
            Ok(value) => value,
            Err(error) => {
                report.failures.push(MidiError::Render(error.to_string()));
                break;
            }
        };
        let window_end = pending
            .iter()
            .filter(|launch| launch.target > window_start && launch.target < nominal_window_end)
            .map(|launch| launch.target)
            .min()
            .unwrap_or(nominal_window_end);
        let window_span = match window_end.checked_sub(window_start) {
            Ok(value) => value,
            Err(error) => {
                report.failures.push(MidiError::Render(error.to_string()));
                break;
            }
        };
        let events =
            match render_with_tuning_state(&project, window_start, window_end, &mut tuning_state) {
                Ok(events) => events,
                Err(error) => {
                    report.failures.push(MidiError::Render(error.to_string()));
                    break;
                }
            };

        let mut scheduled = Vec::<(i64, u8, Option<RenderedEvent>)>::with_capacity(
            events.len() + if send_clock { 7 } else { 0 },
        );
        for event in events {
            let from_epoch = match event.time.checked_sub(window_start) {
                Ok(value) => musical_time_micros(value, project.tempo_bpm)
                    .saturating_add(i64::from(event.timing_offset_micros)),
                Err(error) => {
                    report.failures.push(MidiError::Render(error.to_string()));
                    break 'playback;
                }
            };
            scheduled.push((from_epoch, 1, Some(event)));
        }
        if send_clock {
            loop {
                let clock_time = match MusicalTime::new(clock_tick, 24) {
                    Ok(time) => time,
                    Err(error) => {
                        report.failures.push(MidiError::Render(error.to_string()));
                        break 'playback;
                    }
                };
                if clock_time >= window_end {
                    break;
                }
                if clock_time >= window_start {
                    let relative = match clock_time.checked_sub(window_start) {
                        Ok(value) => value,
                        Err(error) => {
                            report.failures.push(MidiError::Render(error.to_string()));
                            break 'playback;
                        }
                    };
                    scheduled.push((musical_time_micros(relative, project.tempo_bpm), 0, None));
                }
                clock_tick = match clock_tick.checked_add(1) {
                    Some(value) => value,
                    None => {
                        report
                            .failures
                            .push(MidiError::Render("MIDI clock tick overflow".into()));
                        break 'playback;
                    }
                };
            }
        }
        scheduled.sort_by_key(|(micros, priority, _)| (*micros, *priority));

        for (from_epoch, _, event) in scheduled {
            if stop.load(Ordering::Acquire) {
                break 'playback;
            }
            let target = window_epoch + Duration::from_micros(from_epoch.max(0) as u64);
            wait_until(target, &stop, &paused);
            if stop.load(Ordering::Acquire) {
                break 'playback;
            }
            if paused.load(Ordering::Acquire) {
                continue 'playback;
            }
            let Some(event) = event else {
                match router.send_clock(&[0xF8]) {
                    Ok(()) => {
                        report.clock_messages_sent = report.clock_messages_sent.saturating_add(1);
                        report.messages_sent = report.messages_sent.saturating_add(1);
                    }
                    Err(error) => push_unique_error(&mut report.failures, error),
                }
                continue;
            };

            let actual = Instant::now();
            if let Err(error) = tracker.dispatch(router.as_mut(), &event) {
                push_unique_error(&mut report.failures, error);
                continue;
            }
            let scheduled_micros = timeline_micros.saturating_add(from_epoch);
            let actual_micros = duration_micros(actual.saturating_duration_since(epoch));
            let encoded = event_message(&event);
            let diagnostic = PlaybackDiagnostic {
                scheduled_micros,
                actual_micros,
                error_micros: actual_micros.saturating_sub(scheduled_micros),
                message: encoded.bytes,
                message_length: encoded.len,
            };
            if report.diagnostics.len() == DIAGNOSTIC_CAPACITY {
                report.diagnostics.pop_front();
            }
            report.diagnostics.push_back(diagnostic);
            report.messages_sent = report.messages_sent.saturating_add(1);
        }

        let window_duration_micros = musical_time_micros(window_span, project.tempo_bpm).max(1);
        let window_duration = Duration::from_micros(window_duration_micros as u64);
        wait_until(window_epoch + window_duration, &stop, &paused);
        if paused.load(Ordering::Acquire) {
            continue 'playback;
        }
        window_epoch += window_duration;
        timeline_micros = timeline_micros.saturating_add(window_duration_micros);
        window_start = window_end;
    }

    append_unique_errors(
        &mut report.recovery_failures,
        tracker.recover(router.as_mut()),
    );
    tuning_state.clear();
    report.active_notes_remaining = tracker.active.len();
    if clock_started {
        match router.send_clock(&[0xFC]) {
            Ok(()) => {
                report.clock_messages_sent = report.clock_messages_sent.saturating_add(1);
                report.messages_sent = report.messages_sent.saturating_add(1);
            }
            Err(error) => push_unique_error(&mut report.recovery_failures, error),
        }
    }
    report.route_statuses = router.route_statuses();
    report.timing_summary = summarize_timing(&report.diagnostics);
    report
}

fn perform_panic(
    router: &mut dyn MidiRouter,
    tracker: &mut ActiveNoteTracker,
    tuning_state: &mut TuningRenderState,
) -> PanicReport {
    let recovery_failures = tracker.recover(router);
    tuning_state.clear();
    let mut panic = router.panic();
    for error in recovery_failures {
        if !panic.failures.contains(&error) {
            panic.failures.push(error);
        }
    }
    panic.active_notes_remaining = tracker.active.len();
    panic
}

fn record_panic(report: &mut PlaybackReport, panic: &PanicReport) {
    report.panic_requests = report.panic_requests.saturating_add(1);
    report.panic_messages_sent = report
        .panic_messages_sent
        .saturating_add(panic.messages_sent);
    append_unique_errors(&mut report.recovery_failures, panic.failures.clone());
}
#[allow(clippy::too_many_arguments)]
fn reset_for_external_transport(
    source_project: &Project,
    project: &mut Project,
    replay_events: &mut Vec<liminal_core::PerformanceEvent>,
    replay_cursor: &mut usize,
    pending: &mut Vec<PendingSceneLaunch>,
    window_start: &mut MusicalTime,
    epoch: &mut Instant,
    window_epoch: &mut Instant,
    timeline_micros: &mut i64,
    transport: MidiClockTransport,
    tempo_bpm: Option<f64>,
    song_position_sixteenths: u16,
    report: &mut PlaybackReport,
) {
    if transport == MidiClockTransport::Start {
        *project = source_project.clone();
        if project.performance_replay_enabled {
            if let Err(error) = project.restore_performance_origin() {
                report.failures.push(MidiError::Render(error.to_string()));
            }
            *replay_events = project.performance.clone();
            replay_events.sort_by_key(|event| event.time);
        } else {
            replay_events.clear();
        }
        *replay_cursor = 0;
        pending.clear();
        *window_start = project.loop_start;
        report.external_starts = report.external_starts.saturating_add(1);
    } else {
        *window_start =
            MusicalTime::new(i64::from(song_position_sixteenths), 4).unwrap_or(project.loop_start);
        report.external_continues = report.external_continues.saturating_add(1);
    }
    if let Some(tempo_bpm) = tempo_bpm {
        project.tempo_bpm = tempo_bpm;
    }
    *epoch = Instant::now() + Duration::from_millis(2);
    *window_epoch = *epoch;
    *timeline_micros = 0;
}
fn apply_probability(
    project: &mut Project,
    lane_id: ProceduralLaneId,
    probability_milli: u16,
) -> Result<(), MidiError> {
    project
        .set_probability_macro(lane_id, probability_milli)
        .map_err(|error| MidiError::Render(error.to_string()))
}
fn apply_track_mute(
    project: &mut Project,
    track_id: TrackId,
    muted: bool,
) -> Result<(), MidiError> {
    project
        .set_track_mute(track_id, muted)
        .map_err(|error| MidiError::Render(error.to_string()))
}

fn clock_tick_at_or_after(time: MusicalTime) -> Result<i64, MidiError> {
    let numerator = i128::from(time.numerator()) * 24;
    let denominator = i128::from(time.denominator());
    let mut tick = numerator.div_euclid(denominator);
    if numerator.rem_euclid(denominator) != 0 {
        tick = tick
            .checked_add(1)
            .ok_or_else(|| MidiError::Render("MIDI clock tick overflow".into()))?;
    }
    i64::try_from(tick).map_err(|_| MidiError::Render("MIDI clock tick overflow".into()))
}

fn musical_time_micros(time: MusicalTime, tempo_bpm: f64) -> i64 {
    let quarters = time.numerator() as f64 / f64::from(time.denominator());
    let micros = quarters * 60_000_000.0 / tempo_bpm;
    if micros >= i64::MAX as f64 {
        i64::MAX
    } else if micros <= i64::MIN as f64 {
        i64::MIN
    } else {
        micros.round() as i64
    }
}

fn duration_micros(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

fn wait_until(target: Instant, stop: &AtomicBool, paused: &AtomicBool) {
    loop {
        if stop.load(Ordering::Acquire) || paused.load(Ordering::Acquire) {
            return;
        }
        let now = Instant::now();
        if now >= target {
            return;
        }
        let remaining = target.duration_since(now);
        if remaining > Duration::from_millis(2) {
            thread::sleep(remaining - Duration::from_millis(1));
        } else {
            std::hint::spin_loop();
            thread::yield_now();
        }
    }
}

use super::*;
use crate::port::port_id;
use crate::reconnect::MidiSinkConnector;
use crate::routing::event_message;
use crate::routing::{
    ActiveNoteTracker, MidiRouter, NativeMidiRouter, SingleSinkRouter, native_routing_plan,
};
use liminal_core::{
    Event, EventId, LaunchQuantization, LinkSettings, MidiRoute, NoteEvent, PROJECT_SCHEMA_VERSION,
    Pattern, PatternId, PerformanceAction, ProceduralGenerator, ProceduralLane, ProceduralLaneId,
    ProceduralTransform, Project, Provenance, Scene, SceneId, SceneSlot, Track, TrackId,
};
use liminal_engine::{MessageKind, RenderedEvent};
use liminal_time::MusicalTime;
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Default)]
struct RecordingSink {
    messages: Arc<Mutex<Vec<Vec<u8>>>>,
    fail_next: Arc<AtomicBool>,
}

type RoutedMessage = (Option<usize>, Vec<u8>);

#[derive(Clone, Default)]
struct RecordingRouter {
    messages: Arc<Mutex<Vec<RoutedMessage>>>,
}

impl MidiRouter for RecordingRouter {
    fn send_track(&mut self, track_index: usize, message: &[u8]) -> Result<(), MidiError> {
        self.messages
            .lock()
            .unwrap()
            .push((Some(track_index), message.to_vec()));
        Ok(())
    }

    fn send_clock(&mut self, message: &[u8]) -> Result<(), MidiError> {
        self.messages.lock().unwrap().push((None, message.to_vec()));
        Ok(())
    }
}
impl MidiSink for RecordingSink {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError> {
        if self.fail_next.swap(false, Ordering::AcqRel) {
            return Err(MidiError::Send("injected failure".into()));
        }
        self.messages.lock().unwrap().push(message.to_vec());
        Ok(())
    }
}

#[derive(Clone, Default)]
struct ReconnectTestConnector {
    attempts: Arc<Mutex<BTreeMap<String, usize>>>,
    messages: Arc<Mutex<BTreeMap<String, Vec<Vec<u8>>>>>,
}

struct FailAfterOneSink {
    destination: String,
    messages: Arc<Mutex<BTreeMap<String, Vec<Vec<u8>>>>>,
    successful_sends_remaining: usize,
}

impl MidiSink for FailAfterOneSink {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError> {
        if self.successful_sends_remaining == 0 {
            return Err(MidiError::Send(format!(
                "{} was disconnected",
                self.destination
            )));
        }
        self.successful_sends_remaining -= 1;
        self.messages
            .lock()
            .unwrap()
            .entry(self.destination.clone())
            .or_default()
            .push(message.to_vec());
        Ok(())
    }
}

struct NamedRecordingSink {
    destination: String,
    messages: Arc<Mutex<BTreeMap<String, Vec<Vec<u8>>>>>,
}

impl MidiSink for NamedRecordingSink {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError> {
        self.messages
            .lock()
            .unwrap()
            .entry(self.destination.clone())
            .or_default()
            .push(message.to_vec());
        Ok(())
    }
}

impl MidiSinkConnector for ReconnectTestConnector {
    fn connect(&self, destination: &str) -> Result<Box<dyn MidiSink>, MidiError> {
        let attempt = {
            let mut attempts = self.attempts.lock().unwrap();
            let attempt = *attempts.entry(destination.to_owned()).or_default();
            attempts.insert(destination.to_owned(), attempt + 1);
            attempt
        };
        if destination == "output:A:0" && attempt == 0 {
            return Ok(Box::new(FailAfterOneSink {
                destination: destination.to_owned(),
                messages: Arc::clone(&self.messages),
                successful_sends_remaining: 1,
            }));
        }
        if destination == "output:A:0" && attempt == 1 {
            return Err(MidiError::PortUnavailable(destination.to_owned()));
        }
        Ok(Box::new(NamedRecordingSink {
            destination: destination.to_owned(),
            messages: Arc::clone(&self.messages),
        }))
    }
}

fn fixture() -> Project {
    Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "MIDI test".into(),
        root_seed: 1,
        tempo_bpm: 600.0,
        loop_start: MusicalTime::ZERO,
        loop_end: MusicalTime::new(1, 1).unwrap(),
        tuning: liminal_core::TuningDefinition::default(),
        tracks: vec![Track {
            id: TrackId(1),
            name: "Test".into(),
            muted: false,
            tuning_override: None,
            route: MidiRoute {
                destination: "test".into(),
                channel_override: None,
                latency_micros: 0,
                tuning_output: liminal_core::TuningOutputMode::default(),
            },
            active_pattern: PatternId(1),
            patterns: vec![Pattern {
                id: PatternId(1),
                name: "A".into(),
                length: MusicalTime::new(1, 1).unwrap(),
                seed: 1,
                events: vec![Event::Note(NoteEvent {
                    id: EventId(1),
                    start: MusicalTime::ZERO,
                    duration: MusicalTime::new(4, 1).unwrap(),
                    pitch: 60,
                    velocity: 100,
                    release_velocity: None,
                    channel: 0,
                    timing_offset_micros: 0,
                    provenance: Provenance::Authored,
                })],
            }],
        }],
        scenes: Vec::new(),
        active_scene: None,
        performance: Vec::new(),
        performance_origin: None,
        performance_replay_enabled: false,
        procedural_lanes: Vec::new(),
        evolution_lanes: Vec::new(),
        harmony_lanes: Vec::new(),
        motif_lanes: Vec::new(),
        drum_role_lanes: Vec::new(),
        cross_track_relationships: Vec::new(),
        controller_mappings: Vec::new(),
        pattern_transforms: Vec::new(),
        reusable_transform_graphs: Vec::new(),
        send_midi_clock: false,
        midi_clock_destination: None,
        midi_clock_slave: liminal_core::MidiClockSlaveSettings::default(),
        link: LinkSettings::default(),
        tension: Default::default(),
    }
}

#[test]
fn midi_clock_tracker_estimates_tempo_and_transport_from_realtime_bytes() {
    let state = MidiClockState::new();
    state.connection_opened();
    state.consume(&InputEvent {
        timestamp_micros: 0,
        bytes: vec![0xFA],
    });
    for tick in 1..=48_u64 {
        state.consume(&InputEvent {
            timestamp_micros: tick * 20_833,
            bytes: vec![0xF8],
        });
    }

    let snapshot = state.snapshot();

    assert!(snapshot.connected);
    assert!(snapshot.synchronized);
    assert!(snapshot.running);
    assert_eq!(snapshot.last_transport, Some(MidiClockTransport::Start));
    assert_eq!(snapshot.transport_generation, 1);
    assert_eq!(snapshot.ticks_received, 48);
    assert!((snapshot.tempo_bpm.unwrap() - 120.001_92).abs() < 0.01);
    assert_eq!(snapshot.jitter_micros, Some(0));
}

#[test]
fn midi_clock_tracker_handles_song_position_continue_and_stop() {
    let state = MidiClockState::new();
    state.consume(&InputEvent {
        timestamp_micros: 10,
        bytes: vec![0xF2, 0x21, 0x01],
    });
    state.consume(&InputEvent {
        timestamp_micros: 20,
        bytes: vec![0xFB],
    });
    state.consume(&InputEvent {
        timestamp_micros: 30,
        bytes: vec![0xFC],
    });

    let snapshot = state.snapshot();

    assert_eq!(snapshot.song_position_sixteenths, 161);
    assert!(!snapshot.running);
    assert_eq!(snapshot.transport_generation, 2);
    assert_eq!(snapshot.last_transport, Some(MidiClockTransport::Stop));
    assert!(snapshot.tempo_bpm.is_none());
}
#[test]
fn timing_summary_reports_required_absolute_percentiles() {
    let diagnostics: VecDeque<_> = (1_i64..=1_000)
        .map(|error_micros| PlaybackDiagnostic {
            scheduled_micros: 0,
            actual_micros: error_micros,
            error_micros,
            message: [0x90, 60, 100],
            message_length: 3,
        })
        .collect();
    let summary = summarize_timing(&diagnostics);
    assert_eq!(summary.samples, 1_000);
    assert_eq!(summary.median_abs_micros, 500);
    assert_eq!(summary.p95_abs_micros, 950);
    assert_eq!(summary.p99_abs_micros, 990);
    assert_eq!(summary.p999_abs_micros, 999);
    assert_eq!(summary.maximum_abs_micros, 1_000);
}

#[test]
fn scheduler_routes_tracks_independently_and_recovers_each_route() {
    let mut project = fixture();
    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    second.name = "Second".into();
    second.route.destination = "output:B:0".into();
    second.patterns[0].events = vec![Event::Note(NoteEvent {
        id: EventId(2),
        start: MusicalTime::ZERO,
        duration: MusicalTime::new(4, 1).unwrap(),
        pitch: 67,
        velocity: 90,
        release_velocity: None,
        channel: 1,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    })];
    project.tracks.push(second);
    let router = RecordingRouter::default();
    let messages = Arc::clone(&router.messages);
    let session =
        PlaybackSession::start_with_router_delayed(project, Box::new(router), 0, false).unwrap();

    thread::sleep(Duration::from_millis(35));
    let report = session.stop();
    let messages = messages.lock().unwrap();

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.active_notes_remaining, 0);
    assert!(
        messages
            .iter()
            .any(|(route, message)| *route == Some(0) && message == &[0x90, 60, 100])
    );
    assert!(
        messages
            .iter()
            .any(|(route, message)| *route == Some(1) && message == &[0x91, 67, 90])
    );
    assert!(
        messages
            .iter()
            .any(|(route, message)| *route == Some(0) && message == &[0x80, 60, 0])
    );
    assert!(
        messages
            .iter()
            .any(|(route, message)| *route == Some(1) && message == &[0x81, 67, 0])
    );
}
#[test]
fn native_routing_plan_keeps_independent_track_destinations() {
    let mut project = fixture();
    project.tracks[0].route.destination = "output:A:0".into();
    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    second.name = "Second".into();
    second.route.destination = "output:B:0".into();
    second.patterns[0].events = vec![Event::Note(NoteEvent {
        id: EventId(2),
        start: MusicalTime::ZERO,
        duration: MusicalTime::new(1, 4).unwrap(),
        pitch: 67,
        velocity: 90,
        release_velocity: None,
        channel: 1,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    })];
    project.tracks.push(second);

    let plan = native_routing_plan(&project).unwrap();

    assert_eq!(plan.destinations, vec!["output:A:0", "output:B:0"]);
    assert_eq!(plan.track_sinks, vec![Some(0), Some(1)]);
    assert_eq!(plan.clock_sinks, vec![0, 1]);

    project.midi_clock_destination = Some("output:C:0".into());
    let plan = native_routing_plan(&project).unwrap();
    assert_eq!(
        plan.destinations,
        vec!["output:A:0", "output:B:0", "output:C:0"]
    );
    assert_eq!(plan.clock_sinks, vec![2]);
}
#[test]
fn recovery_keeps_failed_note_for_a_later_attempt() {
    let sink = RecordingSink::default();
    let mut router = SingleSinkRouter {
        sink: Box::new(sink.clone()),
    };
    let event = RenderedEvent {
        time: MusicalTime::ZERO,
        timing_offset_micros: 0,
        track_index: 0,
        source_event: liminal_core::EventId(1),
        voice_id: 1,
        kind: MessageKind::NoteOn,
        channel: 2,
        data1: 64,
        data2: 100,
        target_frequency_microhertz: None,
        tuning_error_microcents: None,
    };
    let mut tracker = ActiveNoteTracker::default();
    tracker.dispatch(&mut router, &event).unwrap();
    sink.fail_next.store(true, Ordering::Release);
    assert_eq!(tracker.recover(&mut router).len(), 1);
    assert_eq!(tracker.active.len(), 1);
    assert!(tracker.recover(&mut router).is_empty());
    assert!(tracker.active.is_empty());
}

#[test]
fn every_channel_expression_event_has_exact_live_midi_wire_bytes() {
    let cases = [
        (MessageKind::PolyPressure, 66, 92, vec![0xA4, 66, 92]),
        (MessageKind::ControlChange, 74, 91, vec![0xB4, 74, 91]),
        (MessageKind::ProgramChange, 41, 0, vec![0xC4, 41]),
        (MessageKind::ChannelPressure, 87, 0, vec![0xD4, 87]),
        (
            MessageKind::PitchBend,
            (12_345 & 0x7f) as u8,
            (12_345 >> 7) as u8,
            vec![0xE4, (12_345 & 0x7f) as u8, (12_345 >> 7) as u8],
        ),
    ];

    for (kind, data1, data2, expected) in cases {
        let event = RenderedEvent {
            time: MusicalTime::ZERO,
            timing_offset_micros: -250,
            track_index: 0,
            source_event: liminal_core::EventId(9),
            voice_id: 9,
            kind,
            channel: 4,
            data1,
            data2,
            target_frequency_microhertz: None,
            tuning_error_microcents: None,
        };
        assert_eq!(event_message(&event).as_slice(), expected);
    }
}
#[test]
fn live_scheduler_emits_microtonal_mpe_bends_and_releases_exact_channels() {
    let mut project = fixture();
    project.tracks[0].patterns[0].length = MusicalTime::new(4, 1).unwrap();
    project.tracks[0].patterns[0].events = (0..4)
        .map(|index| {
            Event::Note(NoteEvent {
                id: EventId(100 + index),
                start: MusicalTime::ZERO,
                duration: MusicalTime::new(1, 1).unwrap(),
                pitch: 61 + index as u8,
                velocity: 100,
                release_velocity: None,
                channel: 0,
                timing_offset_micros: 0,
                provenance: Provenance::Authored,
            })
        })
        .collect();
    for (index, microcents) in [150_000_000, 250_000_000, 350_000_000, 450_000_000]
        .into_iter()
        .enumerate()
    {
        project.tuning.scale.pitches[index].microcents = microcents;
    }
    project.tracks[0].route.tuning_output = liminal_core::TuningOutputMode::MpeLower {
        member_channels: 4,
        bend_range_semitones: 2,
    };
    project.validate().unwrap();

    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let session = PlaybackSession::start_with_sink(project, Box::new(sink)).unwrap();
    thread::sleep(Duration::from_millis(140));
    let report = session.stop();
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert!(report.recovery_failures.is_empty());
    assert_eq!(report.active_notes_remaining, 0);

    let messages = messages.lock().unwrap();
    for channel in 1..=4_u8 {
        assert!(
            messages
                .iter()
                .any(|message| { message.as_slice() == [0xE0 | channel, 0, 80] })
        );
        assert!(
            messages
                .iter()
                .any(|message| { message.as_slice() == [0x90 | channel, 60 + channel, 100] })
        );
        assert!(
            messages
                .iter()
                .any(|message| { message.as_slice() == [0x80 | channel, 60 + channel, 0] })
        );
        assert!(
            messages
                .iter()
                .any(|message| { message.as_slice() == [0xE0 | channel, 0, 64] })
        );
    }
}
#[test]
fn stopping_playback_releases_active_notes() {
    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let session = PlaybackSession::start_with_sink(fixture(), Box::new(sink)).unwrap();
    thread::sleep(Duration::from_millis(35));
    let report = session.stop();
    assert!(report.failures.is_empty());
    assert!(report.recovery_failures.is_empty());
    assert_eq!(report.active_notes_remaining, 0);
    let messages = messages.lock().unwrap();
    assert!(messages.iter().any(|message| message == &[0x90, 60, 100]));
    assert!(messages.iter().any(|message| message == &[0x80, 60, 0]));
    assert!(messages.iter().any(|message| message == &[0xB0, 123, 0]));
}

#[test]
fn midi_clock_emits_start_twenty_four_ppqn_ticks_and_stop() {
    let mut project = fixture();
    project.send_midi_clock = true;
    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let session = PlaybackSession::start_with_sink(project, Box::new(sink)).unwrap();
    thread::sleep(Duration::from_millis(40));
    let report = session.stop();
    let messages = messages.lock().unwrap();

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert!(report.clock_messages_sent >= 3);
    assert_eq!(messages.first().map(Vec::as_slice), Some([0xFA].as_slice()));
    assert!(messages.iter().any(|message| message == &[0xF8]));
    assert_eq!(messages.last().map(Vec::as_slice), Some([0xFC].as_slice()));
}

#[test]
fn external_clock_arms_starts_updates_tempo_and_pauses_safely() {
    let router = RecordingRouter::default();
    let messages = Arc::clone(&router.messages);
    let session =
        PlaybackSession::start_with_router_delayed(fixture(), Box::new(router), 0, true).unwrap();
    thread::sleep(Duration::from_millis(25));
    assert!(messages.lock().unwrap().is_empty());
    assert!(session.is_paused());

    session
        .external_transport(MidiClockTransport::Start, Some(600.0), 0)
        .unwrap();
    thread::sleep(Duration::from_millis(35));
    assert!(!session.is_paused());
    assert!(
        messages
            .lock()
            .unwrap()
            .iter()
            .any(|(route, message)| *route == Some(0) && message == &[0x90, 60, 100])
    );

    session
        .external_transport(MidiClockTransport::Stop, Some(600.0), 0)
        .unwrap();
    thread::sleep(Duration::from_millis(25));
    assert!(session.is_paused());
    let after_recovery = messages.lock().unwrap().len();
    thread::sleep(Duration::from_millis(30));
    assert_eq!(messages.lock().unwrap().len(), after_recovery);

    let report = session.stop();
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.external_starts, 1);
    assert_eq!(report.external_stops, 1);
    assert_eq!(report.active_notes_remaining, 0);
}
#[test]
fn delayed_start_waits_for_the_link_boundary() {
    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let session =
        PlaybackSession::start_with_sink_delayed(fixture(), Box::new(sink), 60_000).unwrap();
    thread::sleep(Duration::from_millis(25));
    assert!(messages.lock().unwrap().is_empty());
    thread::sleep(Duration::from_millis(50));
    let report = session.stop();
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert!(
        messages
            .lock()
            .unwrap()
            .iter()
            .any(|message| message == &[0x90, 60, 100])
    );
}

#[test]
fn live_tempo_change_is_validated_and_reaches_the_scheduler() {
    let sink = RecordingSink::default();
    let session = PlaybackSession::start_with_sink(fixture(), Box::new(sink)).unwrap();
    assert!(session.set_tempo(0.0).is_err());
    session.set_tempo(480.0).unwrap();
    thread::sleep(Duration::from_millis(35));
    let report = session.stop();
    assert!(report.failures.is_empty(), "{:?}", report.failures);
}
#[test]
fn live_probability_macro_is_applied_and_timestamped() {
    let mut project = fixture();
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(4),
        name: "Macro lane".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        generator: ProceduralGenerator::Euclidean {
            pulses: 1,
            steps: 4,
            rotation: 0,
            pitch: 42,
            velocity: 80,
            channel: 9,
            gate_milli: 500,
        },
        transforms: vec![ProceduralTransform::SeededProbability {
            probability_milli: 1_000,
            seed_offset: 2,
        }],
        enabled: true,
    });
    let sink = RecordingSink::default();
    let session = PlaybackSession::start_with_sink(project, Box::new(sink)).unwrap();
    thread::sleep(Duration::from_millis(30));
    session.set_probability(ProceduralLaneId(4), 250).unwrap();
    thread::sleep(Duration::from_millis(35));
    let report = session.stop();

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.macro_movements.len(), 1);
    assert_eq!(report.macro_movements[0].lane_id, ProceduralLaneId(4));
    assert_eq!(report.macro_movements[0].probability_milli, 250);
    assert!(report.macro_movements[0].time > MusicalTime::ZERO);
}

#[test]
fn captured_performance_restores_origin_and_replays_scene_actions() {
    let mut project = fixture();
    project.tracks[0].patterns.push(Pattern {
        id: PatternId(2),
        name: "B".into(),
        length: MusicalTime::new(1, 1).unwrap(),
        seed: 2,
        events: vec![Event::Note(NoteEvent {
            id: EventId(2),
            start: MusicalTime::new(1, 4).unwrap(),
            duration: MusicalTime::new(1, 4).unwrap(),
            pitch: 67,
            velocity: 96,
            release_velocity: None,
            channel: 0,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        })],
    });
    project.scenes.push(Scene {
        id: SceneId(2),
        name: "B".into(),
        evolution_policy: Default::default(),
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(2),
        }],
    });
    project.performance_origin = Some(project.capture_performance_origin());
    project.performance.push(liminal_core::PerformanceEvent {
        time: MusicalTime::new(1, 4).unwrap(),
        action: PerformanceAction::SceneLaunch {
            scene_id: SceneId(2),
            quantization: LaunchQuantization::Immediate,
        },
    });
    project.performance_replay_enabled = true;
    project.tracks[0].active_pattern = PatternId(2);

    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let session = PlaybackSession::start_with_sink(project, Box::new(sink)).unwrap();
    thread::sleep(Duration::from_millis(80));
    let report = session.stop();

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.performance_events_replayed, 1);
    let messages = messages.lock().unwrap();
    assert!(messages.iter().any(|message| message == &[0x90, 60, 100]));
    assert!(messages.iter().any(|message| message == &[0x90, 67, 96]));
}
#[test]
fn live_scene_launch_is_quantized_and_changes_the_rendered_pattern() {
    let mut project = fixture();
    project.tracks[0].patterns.push(Pattern {
        id: PatternId(2),
        name: "B".into(),
        length: MusicalTime::new(1, 1).unwrap(),
        seed: 2,
        events: vec![Event::Note(NoteEvent {
            id: EventId(2),
            start: MusicalTime::ZERO,
            duration: MusicalTime::new(1, 4).unwrap(),
            pitch: 67,
            velocity: 96,
            release_velocity: None,
            channel: 0,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        })],
    });
    project.scenes.push(Scene {
        id: SceneId(2),
        name: "B".into(),
        evolution_policy: Default::default(),
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(2),
        }],
    });
    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let session = PlaybackSession::start_with_sink(project, Box::new(sink)).unwrap();
    thread::sleep(Duration::from_millis(30));
    session
        .launch_scene(SceneId(2), LaunchQuantization::Beat)
        .unwrap();
    thread::sleep(Duration::from_millis(115));
    let report = session.stop();

    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.scene_launches.len(), 1);
    assert_eq!(report.scene_launches[0].scene_id, SceneId(2));
    assert_eq!(
        report.scene_launches[0].time,
        MusicalTime::new(1, 1).unwrap()
    );
    assert!(
        messages
            .lock()
            .unwrap()
            .iter()
            .any(|message| message == &[0x90, 67, 96])
    );
}

#[test]
fn common_boundary_launch_publishes_waiting_target_then_actual_active_scene() {
    let mut project = fixture();
    project.tracks[0].patterns.push(Pattern {
        id: PatternId(2),
        name: "Common boundary target".into(),
        length: MusicalTime::new(1, 1).unwrap(),
        seed: 2,
        events: Vec::new(),
    });
    project.scenes.push(Scene {
        id: SceneId(2),
        name: "Reset at common boundary".into(),
        evolution_policy: liminal_core::EvolutionStatePolicy::Reset,
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(2),
        }],
    });
    let session =
        PlaybackSession::start_with_sink(project, Box::new(RecordingSink::default())).unwrap();
    thread::sleep(Duration::from_millis(30));
    session
        .launch_scene(SceneId(2), LaunchQuantization::CommonPatternBoundary)
        .unwrap();
    thread::sleep(Duration::from_millis(50));

    let waiting = session.live_status().unwrap();
    let pending = waiting.pending_scene.expect("scene should be waiting");
    assert_eq!(pending.scene_id, SceneId(2));
    assert_eq!(pending.target, MusicalTime::new(1, 1).unwrap());
    assert_eq!(
        pending.quantization,
        LaunchQuantization::CommonPatternBoundary
    );
    assert_eq!(
        pending.evolution_policy,
        liminal_core::EvolutionStatePolicy::Reset
    );
    assert_ne!(waiting.active_scene, Some(SceneId(2)));

    thread::sleep(Duration::from_millis(70));
    let launched = session.live_status().unwrap();
    assert_eq!(launched.active_scene, Some(SceneId(2)));
    assert!(launched.pending_scene.is_none());
    let report = session.stop();
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(
        report.scene_launches[0].time,
        MusicalTime::new(1, 1).unwrap()
    );
}
#[test]
fn custom_rational_scene_quantum_splits_the_scheduler_window_exactly() {
    let mut project = fixture();
    project.tracks[0].patterns.push(Pattern {
        id: PatternId(2),
        name: "Custom target".into(),
        length: MusicalTime::new(1, 1).unwrap(),
        seed: 2,
        events: Vec::new(),
    });
    project.scenes.push(Scene {
        id: SceneId(2),
        name: "Seven twelfths".into(),
        evolution_policy: Default::default(),
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(2),
        }],
    });
    let session =
        PlaybackSession::start_with_sink(project, Box::new(RecordingSink::default())).unwrap();
    thread::sleep(Duration::from_millis(30));
    session
        .launch_scene(
            SceneId(2),
            LaunchQuantization::Custom(MusicalTime::new(7, 12).unwrap()),
        )
        .unwrap();
    thread::sleep(Duration::from_millis(80));
    let status = session.live_status().unwrap();
    assert_eq!(status.active_scene, Some(SceneId(2)));
    assert!(status.pending_scene.is_none());

    let report = session.stop();
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.scene_launches.len(), 1);
    assert_eq!(
        report.scene_launches[0].time,
        MusicalTime::new(7, 12).unwrap()
    );
}
#[test]
fn stable_port_ids_do_not_depend_on_global_port_index() {
    assert_eq!(
        port_id(PortDirection::Output, "Loop Port", 0),
        "output:Loop Port:0"
    );
    assert_ne!(
        port_id(PortDirection::Output, "Loop Port", 0),
        port_id(PortDirection::Input, "Loop Port", 0)
    );
}

#[test]
fn live_track_mute_is_captured_and_recovers_active_notes() {
    let project = fixture();
    let router = RecordingRouter::default();
    let messages = Arc::clone(&router.messages);
    let session =
        PlaybackSession::start_with_router_delayed(project, Box::new(router), 0, false).unwrap();
    thread::sleep(Duration::from_millis(35));
    session.set_track_mute(TrackId(1), true).unwrap();
    thread::sleep(Duration::from_millis(40));
    let report = session.stop();

    assert_eq!(report.track_mutes.len(), 1);
    assert_eq!(report.track_mutes[0].track_id, TrackId(1));
    assert!(report.track_mutes[0].muted);
    assert_eq!(report.active_notes_remaining, 0);
    let messages = messages.lock().unwrap();
    assert!(
        messages
            .iter()
            .any(|(_, message)| message[0] & 0xf0 == 0x90)
    );
    assert!(
        messages.iter().any(|(_, message)| {
            message[0] & 0xf0 == 0x80 || message.as_slice() == [0xb0, 123, 0]
        })
    );
}
#[test]
fn disconnected_output_retries_off_thread_recovers_notes_and_isolates_other_routes() {
    let mut project = fixture();
    project.tracks[0].route.destination = "output:A:0".into();
    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    second.name = "Healthy route".into();
    second.route.destination = "output:B:0".into();
    second.patterns[0].events.clear();
    project.tracks.push(second);

    let connector = Arc::new(ReconnectTestConnector::default());
    let mut router = NativeMidiRouter::connect_with_connector(
        &project,
        connector.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    let note_on = RenderedEvent {
        time: MusicalTime::ZERO,
        timing_offset_micros: 0,
        track_index: 0,
        source_event: EventId(1),
        voice_id: 1,
        kind: MessageKind::NoteOn,
        channel: 0,
        data1: 60,
        data2: 100,
        target_frequency_microhertz: None,
        tuning_error_microcents: None,
    };
    let mut tracker = ActiveNoteTracker::default();
    tracker.dispatch(&mut router, &note_on).unwrap();

    let mut note_off = note_on.clone();
    note_off.kind = MessageKind::NoteOff;
    note_off.data2 = 0;
    assert!(matches!(
        tracker.dispatch(&mut router, &note_off),
        Err(MidiError::Send(_))
    ));
    assert_eq!(tracker.active.len(), 1);
    assert!(matches!(
        router.send_track(0, &[0xB0, 1, 2]),
        Err(MidiError::RouteDisconnected(destination)) if destination == "output:A:0"
    ));
    router.send_track(1, &[0xB1, 74, 99]).unwrap();

    let reconnected = (0..100)
        .find_map(|_| {
            let routes = router.poll_reconnect();
            if routes.is_empty() {
                thread::sleep(Duration::from_millis(5));
                None
            } else {
                Some(routes)
            }
        })
        .expect("route should reconnect within the bounded test window");
    assert_eq!(reconnected.len(), 1);
    assert_eq!(reconnected[0].destination, "output:A:0");
    assert_eq!(reconnected[0].track_indices, vec![0]);
    assert!(reconnected[0].carries_clock);

    assert!(tracker.recover_tracks(&mut router, &[0]).is_empty());
    assert!(tracker.active.is_empty());
    let statuses = router.route_statuses();
    let recovered = statuses
        .iter()
        .find(|status| status.destination == "output:A:0")
        .unwrap();
    assert_eq!(recovered.state, RouteConnectionState::Connected);
    assert_eq!(recovered.disconnects, 1);
    assert!(recovered.reconnect_attempts >= 2);
    assert_eq!(recovered.recoveries, 1);
    assert_eq!(recovered.dropped_messages, 2);
    assert!(recovered.last_error.is_none());

    let messages = connector.messages.lock().unwrap();
    assert_eq!(
        messages.get("output:A:0").unwrap(),
        &vec![vec![0x90, 60, 100], vec![0x80, 60, 0], vec![0xB0, 123, 0],]
    );
    assert_eq!(
        messages.get("output:B:0").unwrap(),
        &vec![vec![0xB1, 74, 99]]
    );
}
#[test]
fn playback_survives_route_loss_and_reports_scheduler_recovery() {
    let mut project = fixture();
    project.tracks[0].route.destination = "output:A:0".into();

    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    second.name = "Healthy route".into();
    second.route.destination = "output:B:0".into();
    let Event::Note(note) = &mut second.patterns[0].events[0] else {
        unreachable!("fixture contains one note")
    };
    note.id = EventId(2);
    note.pitch = 67;
    project.tracks.push(second);

    let connector = Arc::new(ReconnectTestConnector::default());
    let router = NativeMidiRouter::connect_with_connector(
        &project,
        connector.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    let session =
        PlaybackSession::start_with_router_delayed(project, Box::new(router), 0, false).unwrap();

    thread::sleep(Duration::from_millis(280));
    let live = session.live_status().unwrap();
    let live_a = live
        .routes
        .iter()
        .find(|status| status.destination == "output:A:0")
        .expect("live diagnostics include the recovered route");
    assert_eq!(live_a.state, RouteConnectionState::Connected);
    assert!(live_a.recoveries >= 1);

    let report = session.stop();
    assert!(report.route_recoveries >= 1);
    assert_eq!(report.active_notes_remaining, 0);
    assert!(report.route_statuses.iter().any(|status| {
        status.destination == "output:A:0"
            && status.state == RouteConnectionState::Connected
            && status.recoveries >= 1
    }));

    let messages = connector.messages.lock().unwrap();
    let healthy_messages = messages
        .get("output:B:0")
        .expect("healthy route continues to receive playback");
    assert!(healthy_messages.len() >= 2);
    assert!(
        healthy_messages
            .iter()
            .any(|message| message == &[0x90, 67, 100])
    );
}

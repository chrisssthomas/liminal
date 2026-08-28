use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use liminal_core::{
    Event, EventId, LinkSettings, MidiRoute, NoteEvent, PROJECT_SCHEMA_VERSION, Pattern, PatternId,
    Project, Provenance, Track, TrackId,
};
use liminal_time::MusicalTime;

use crate::routing::{MidiRouter, SingleSinkRouter, native_routing_plan};
use crate::{MidiError, MidiSink, PlaybackSession};

#[derive(Clone, Default)]
struct RecordingSink {
    messages: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl MidiSink for RecordingSink {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError> {
        self.messages.lock().unwrap().push(message.to_vec());
        Ok(())
    }
}

pub(super) fn fixture() -> Project {
    Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "Panic test".into(),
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
fn panic_broadcast_resets_sound_controllers_and_bend_on_every_channel() {
    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let mut router = SingleSinkRouter {
        sink: Box::new(sink),
    };

    let report = router.panic();
    let messages = messages.lock().unwrap();

    assert_eq!(report.routes_attempted, 1);
    assert_eq!(report.routes_reached, 1);
    assert_eq!(report.messages_sent, 80);
    assert!(report.failures.is_empty());
    assert_eq!(messages.len(), 80);
    for channel in 0..16_u8 {
        let offset = usize::from(channel) * 5;
        assert_eq!(messages[offset], [0xB0 | channel, 64, 0]);
        assert_eq!(messages[offset + 1], [0xB0 | channel, 120, 0]);
        assert_eq!(messages[offset + 2], [0xB0 | channel, 121, 0]);
        assert_eq!(messages[offset + 3], [0xB0 | channel, 123, 0]);
        assert_eq!(messages[offset + 4], [0xE0 | channel, 0, 64]);
    }
}

#[test]
fn live_panic_releases_owned_notes_and_transport_can_continue() {
    let sink = RecordingSink::default();
    let messages = Arc::clone(&sink.messages);
    let session = PlaybackSession::start_with_sink(fixture(), Box::new(sink)).unwrap();
    thread::sleep(Duration::from_millis(35));

    let panic = session.panic().unwrap();
    assert_eq!(panic.routes_reached, 1);
    assert_eq!(panic.messages_sent, 80);
    assert_eq!(panic.active_notes_remaining, 0);
    assert!(panic.failures.is_empty());

    let report = session.stop();
    assert_eq!(report.panic_requests, 1);
    assert_eq!(report.panic_messages_sent, 80);
    assert_eq!(report.active_notes_remaining, 0);
    assert!(report.recovery_failures.is_empty());

    let messages = messages.lock().unwrap();
    assert!(messages.iter().any(|message| message == &[0x90, 60, 100]));
    assert!(messages.iter().any(|message| message == &[0x80, 60, 0]));
    assert!(messages.iter().any(|message| message == &[0xBF, 120, 0]));
    assert!(messages.iter().any(|message| message == &[0xEF, 0, 64]));
}

#[test]
fn routing_plan_keeps_muted_native_destinations_available_for_panic() {
    let mut project = fixture();
    project.tracks[0].route.destination = "output:A:0".into();
    let mut muted = project.tracks[0].clone();
    muted.id = TrackId(2);
    muted.muted = true;
    muted.route.destination = "output:B:0".into();
    project.tracks.push(muted);

    let plan = native_routing_plan(&project).unwrap();

    assert_eq!(plan.destinations, ["output:A:0", "output:B:0"]);
    assert_eq!(plan.track_sinks, [Some(0), None]);
}

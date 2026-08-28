use super::*;
use liminal_core::{
    ChannelPressureEvent, ControlChangeEvent, Event, EventId, LaunchQuantization, LinkSettings,
    MidiRoute, NoteEvent, PROJECT_SCHEMA_VERSION, Pattern, PatternId, PerformanceAction,
    PerformanceEvent, PitchBendEvent, PolyPressureEvent, ProgramChangeEvent, Provenance, Scene,
    SceneId, SceneSlot, Track, TrackId,
};

fn fixture() -> Project {
    Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "Export".into(),
        root_seed: 1,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: MusicalTime::new(4, 1).unwrap(),
        tuning: liminal_core::TuningDefinition::default(),
        tracks: vec![Track {
            id: TrackId(1),
            name: "Notes".into(),
            muted: false,
            tuning_override: None,
            route: MidiRoute {
                destination: "mock".into(),
                channel_override: None,
                latency_micros: 0,
                tuning_output: liminal_core::TuningOutputMode::default(),
            },
            active_pattern: PatternId(1),
            patterns: vec![Pattern {
                id: PatternId(1),
                name: "A".into(),
                length: MusicalTime::new(4, 1).unwrap(),
                seed: 1,
                events: vec![Event::Note(NoteEvent {
                    id: EventId(1),
                    start: MusicalTime::new(1, 3).unwrap(),
                    duration: MusicalTime::new(1, 6).unwrap(),
                    pitch: 64,
                    velocity: 101,
                    release_velocity: None,
                    channel: 2,
                    timing_offset_micros: -1_000,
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
fn exported_file_is_parseable_and_preserves_note_messages() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("fixture.mid");
    export_project(&path, &fixture(), 1, DEFAULT_PPQN).unwrap();
    let bytes = std::fs::read(path).unwrap();
    let parsed = Smf::parse(&bytes).unwrap();
    assert_eq!(parsed.header.format, Format::Parallel);
    assert_eq!(parsed.tracks.len(), 2);
    assert!(parsed.tracks[1].iter().any(|event| matches!(
        event.kind,
        TrackEventKind::Midi {
            message: MidiMessage::NoteOn { .. },
            ..
        }
    )));
    assert!(parsed.tracks[1].iter().any(|event| matches!(
        event.kind,
        TrackEventKind::Midi {
            message: MidiMessage::NoteOff { .. },
            ..
        }
    )));
}

#[test]
fn export_preserves_control_change_messages() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("controller.mid");
    let mut project = fixture();
    project.tracks[0].patterns[0]
        .events
        .push(Event::ControlChange(ControlChangeEvent {
            id: EventId(2),
            start: MusicalTime::new(1, 2).unwrap(),
            controller: 74,
            value: 91,
            channel: 4,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        }));

    export_project(&path, &project, 1, DEFAULT_PPQN).unwrap();

    let bytes = std::fs::read(path).unwrap();
    let parsed = Smf::parse(&bytes).unwrap();
    assert!(parsed.tracks[1].iter().any(|event| {
        matches!(
            event.kind,
            TrackEventKind::Midi {
                channel,
                message: MidiMessage::Controller { controller, value },
            } if channel.as_int() == 4
                && controller.as_int() == 74
                && value.as_int() == 91
        )
    }));
}
#[test]
fn export_replays_captured_scene_actions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("performance.mid");
    let mut project = fixture();
    let mut second = project.tracks[0].patterns[0].clone();
    second.id = PatternId(2);
    second.name = "B".into();
    let Event::Note(note) = &mut second.events[0] else {
        unreachable!("note-only fixture")
    };
    note.id = EventId(2);
    note.start = MusicalTime::new(3, 1).unwrap();
    note.pitch = 72;
    project.tracks[0].patterns.push(second);
    project.scenes = vec![
        Scene {
            id: SceneId(1),
            name: "A".into(),
            evolution_policy: Default::default(),
            slots: vec![SceneSlot {
                track_id: TrackId(1),
                pattern_id: PatternId(1),
            }],
        },
        Scene {
            id: SceneId(2),
            name: "B".into(),
            evolution_policy: Default::default(),
            slots: vec![SceneSlot {
                track_id: TrackId(1),
                pattern_id: PatternId(2),
            }],
        },
    ];
    project.active_scene = Some(SceneId(1));
    project.performance_origin = Some(project.capture_performance_origin());
    project.performance = vec![PerformanceEvent {
        time: MusicalTime::new(2, 1).unwrap(),
        action: PerformanceAction::SceneLaunch {
            scene_id: SceneId(2),
            quantization: LaunchQuantization::Beat,
        },
    }];
    project.performance_replay_enabled = true;
    project.validate().unwrap();

    export_project(&path, &project, 1, DEFAULT_PPQN).unwrap();

    let bytes = std::fs::read(path).unwrap();
    let parsed = Smf::parse(&bytes).unwrap();
    let pitches = parsed.tracks[1]
        .iter()
        .filter_map(|event| match event.kind {
            TrackEventKind::Midi {
                message: MidiMessage::NoteOn { key, vel },
                ..
            } if vel.as_int() > 0 => Some(key.as_int()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(pitches.contains(&64));
    assert!(pitches.contains(&72));
}
#[test]
fn finite_export_closes_a_note_crossing_the_take_boundary() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("closed.mid");
    let mut project = fixture();
    let Event::Note(note) = &mut project.tracks[0].patterns[0].events[0] else {
        unreachable!("note-only fixture")
    };
    note.start = MusicalTime::new(15, 4).unwrap();
    note.duration = MusicalTime::new(1, 2).unwrap();

    export_project(&path, &project, 1, DEFAULT_PPQN).unwrap();

    let bytes = std::fs::read(path).unwrap();
    let parsed = Smf::parse(&bytes).unwrap();
    let note_ons = parsed.tracks[1]
        .iter()
        .filter(|event| {
            matches!(
                event.kind,
                TrackEventKind::Midi {
                    message: MidiMessage::NoteOn { .. },
                    ..
                }
            )
        })
        .count();
    let note_offs = parsed.tracks[1]
        .iter()
        .filter(|event| {
            matches!(
                event.kind,
                TrackEventKind::Midi {
                    message: MidiMessage::NoteOff { .. },
                    ..
                }
            )
        })
        .count();
    assert_eq!(note_ons, 1);
    assert_eq!(note_offs, 1);
}
#[test]
fn microtonal_export_orders_bend_note_release_and_reset_on_the_allocated_channel() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("microtonal-mpe.mid");
    let mut project = fixture();
    project.tuning.scale.pitches[3].microcents = 450_000_000;
    project.tracks[0].route.tuning_output = liminal_core::TuningOutputMode::MpeLower {
        member_channels: 4,
        bend_range_semitones: 2,
    };
    export_project(&path, &project, 1, DEFAULT_PPQN).unwrap();

    let bytes = std::fs::read(path).unwrap();
    let parsed = Smf::parse(&bytes).unwrap();
    let track = &parsed.tracks[1];
    let note_on = track
        .iter()
        .position(|event| {
            matches!(
                event.kind,
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOn { .. },
                } if channel.as_int() == 1
            )
        })
        .unwrap();
    assert!(matches!(
        track[note_on - 1].kind,
        TrackEventKind::Midi {
            channel,
            message: MidiMessage::PitchBend { bend },
        } if channel.as_int() == 1 && bend.0.as_int() == 10_240
    ));
    let note_off = track
        .iter()
        .position(|event| {
            matches!(
                event.kind,
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOff { .. },
                } if channel.as_int() == 1
            )
        })
        .unwrap();
    assert!(matches!(
        track[note_off + 1].kind,
        TrackEventKind::Midi {
            channel,
            message: MidiMessage::PitchBend { bend },
        } if channel.as_int() == 1 && bend.0.as_int() == 8_192
    ));
}
#[test]
fn exact_triplet_maps_to_expected_tick() {
    let project = fixture();
    let events =
        liminal_engine::render(&project, MusicalTime::ZERO, MusicalTime::new(1, 1).unwrap())
            .unwrap();
    assert_eq!(event_tick(&events[0], project.tempo_bpm, 960), 318);
}

#[test]
fn export_preserves_every_channel_expression_message() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("channel-expression.mid");
    let mut project = fixture();
    project.tracks[0].patterns[0].events.extend([
        Event::PitchBend(PitchBendEvent {
            id: EventId(10),
            start: MusicalTime::new(1, 8).unwrap(),
            value: 12_345,
            channel: 1,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        }),
        Event::ChannelPressure(ChannelPressureEvent {
            id: EventId(11),
            start: MusicalTime::new(1, 4).unwrap(),
            pressure: 87,
            channel: 2,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        }),
        Event::PolyPressure(PolyPressureEvent {
            id: EventId(12),
            start: MusicalTime::new(3, 8).unwrap(),
            pitch: 66,
            pressure: 92,
            channel: 3,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        }),
        Event::ProgramChange(ProgramChangeEvent {
            id: EventId(13),
            start: MusicalTime::new(1, 2).unwrap(),
            program: 41,
            channel: 4,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        }),
    ]);

    export_project(&path, &project, 1, DEFAULT_PPQN).unwrap();

    let bytes = std::fs::read(path).unwrap();
    let parsed = Smf::parse(&bytes).unwrap();
    let messages = parsed.tracks[1]
        .iter()
        .filter_map(|event| match event.kind {
            TrackEventKind::Midi { channel, message } => Some((channel.as_int(), message)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(messages.iter().any(|(channel, message)| {
        *channel == 1
            && matches!(
                message,
                MidiMessage::PitchBend { bend } if bend.0.as_int() == 12_345
            )
    }));
    assert!(messages.iter().any(|(channel, message)| {
        *channel == 2
            && matches!(
                message,
                MidiMessage::ChannelAftertouch { vel } if vel.as_int() == 87
            )
    }));
    assert!(messages.iter().any(|(channel, message)| {
        *channel == 3
            && matches!(
                message,
                MidiMessage::Aftertouch { key, vel }
                    if key.as_int() == 66 && vel.as_int() == 92
            )
    }));
    assert!(messages.iter().any(|(channel, message)| {
        *channel == 4
            && matches!(
                message,
                MidiMessage::ProgramChange { program } if program.as_int() == 41
            )
    }));
}

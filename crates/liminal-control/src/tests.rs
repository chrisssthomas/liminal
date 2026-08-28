use liminal_core::{
    ControllerMapping, ControllerMappingId, ControllerMappingMode, ControllerTarget, Event,
    LaunchQuantization, LinkSettings, MidiClockSlaveSettings, MidiControlSource, MidiRoute,
    PROJECT_SCHEMA_VERSION, Pattern, PatternId, ProceduralGenerator, ProceduralLane,
    ProceduralLaneId, ProceduralTransform, Project, Scene, SceneId, SceneSlot, Track, TrackId,
};
use liminal_time::MusicalTime;

use super::*;

fn project() -> Project {
    Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "Controller test".into(),
        root_seed: 1,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: MusicalTime::new(4, 1).unwrap(),
        tuning: liminal_core::TuningDefinition::default(),
        tracks: vec![Track {
            id: TrackId(1),
            name: "Track".into(),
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
                name: "Pattern".into(),
                length: MusicalTime::new(4, 1).unwrap(),
                seed: 1,
                events: Vec::<Event>::new(),
            }],
        }],
        scenes: vec![Scene {
            id: SceneId(1),
            name: "Scene".into(),
            evolution_policy: Default::default(),
            slots: vec![SceneSlot {
                track_id: TrackId(1),
                pattern_id: PatternId(1),
            }],
        }],
        active_scene: Some(SceneId(1)),
        performance: Vec::new(),
        performance_origin: None,
        performance_replay_enabled: false,
        procedural_lanes: vec![ProceduralLane {
            id: ProceduralLaneId(1),
            name: "Probability".into(),
            track_id: TrackId(1),
            pattern_id: PatternId(1),
            generator: ProceduralGenerator::Euclidean {
                pulses: 1,
                steps: 4,
                rotation: 0,
                pitch: 60,
                velocity: 100,
                channel: 0,
                gate_milli: 500,
            },
            transforms: vec![ProceduralTransform::SeededProbability {
                probability_milli: 1_000,
                seed_offset: 0,
            }],
            enabled: true,
        }],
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
        midi_clock_slave: MidiClockSlaveSettings::default(),
        link: LinkSettings::default(),
        tension: Default::default(),
    }
}

fn probability_mapping() -> ControllerMapping {
    ControllerMapping {
        id: ControllerMappingId(1),
        name: "Density".into(),
        source: MidiControlSource::ControlChange {
            channel: Some(2),
            controller: 74,
        },
        target: ControllerTarget::ProceduralProbability {
            lane_id: ProceduralLaneId(1),
        },
        mode: ControllerMappingMode::Absolute {
            minimum: 100,
            maximum: 900,
        },
        enabled: true,
    }
}

#[test]
fn absolute_cc_mapping_is_channel_scoped_scaled_and_duplicate_suppressed() {
    let mut mapper = ControllerMapper::default();
    let mapping = probability_mapping();
    assert!(
        mapper
            .process(std::slice::from_ref(&mapping), &[0xb1, 74, 127])
            .is_empty()
    );
    assert_eq!(
        mapper.process(std::slice::from_ref(&mapping), &[0xb2, 74, 0]),
        vec![ControllerAction::SetProbability {
            lane_id: ProceduralLaneId(1),
            probability_milli: 100,
        }]
    );
    assert!(
        mapper
            .process(std::slice::from_ref(&mapping), &[0xb2, 74, 0])
            .is_empty()
    );
    assert_eq!(
        mapper.process(&[mapping], &[0xb2, 74, 127]),
        vec![ControllerAction::SetProbability {
            lane_id: ProceduralLaneId(1),
            probability_milli: 900,
        }]
    );
}

#[test]
fn trigger_and_toggle_emit_only_on_rising_edges() {
    let scene = ControllerMapping {
        id: ControllerMappingId(2),
        name: "Scene".into(),
        source: MidiControlSource::Note {
            channel: None,
            note: 40,
        },
        target: ControllerTarget::SceneLaunch {
            scene_id: SceneId(1),
            quantization: LaunchQuantization::Bar,
        },
        mode: ControllerMappingMode::Trigger { threshold: 1 },
        enabled: true,
    };
    let mute = ControllerMapping {
        id: ControllerMappingId(3),
        name: "Mute".into(),
        source: MidiControlSource::ControlChange {
            channel: None,
            controller: 80,
        },
        target: ControllerTarget::TrackMute {
            track_id: TrackId(1),
        },
        mode: ControllerMappingMode::Toggle { threshold: 64 },
        enabled: true,
    };
    let mut mapper = ControllerMapper::default();
    assert_eq!(
        mapper.process(&[scene.clone(), mute.clone()], &[0x95, 40, 100]),
        vec![ControllerAction::LaunchScene {
            scene_id: SceneId(1),
            quantization: LaunchQuantization::Bar,
        }]
    );
    assert!(
        mapper
            .process(&[scene.clone(), mute.clone()], &[0x95, 40, 120])
            .is_empty()
    );
    assert!(
        mapper
            .process(&[scene.clone(), mute.clone()], &[0x85, 40, 0])
            .is_empty()
    );
    assert_eq!(
        mapper.process(&[scene, mute.clone()], &[0xb7, 80, 64]),
        vec![ControllerAction::ToggleTrackMute {
            track_id: TrackId(1),
        }]
    );
    assert!(
        mapper
            .process(std::slice::from_ref(&mute), &[0xb7, 80, 127])
            .is_empty()
    );
    assert!(
        mapper
            .process(std::slice::from_ref(&mute), &[0xb7, 80, 0])
            .is_empty()
    );
    assert_eq!(
        mapper.process(&[mute], &[0xb7, 80, 127]),
        vec![ControllerAction::ToggleTrackMute {
            track_id: TrackId(1),
        }]
    );
}

#[test]
fn actions_resolve_then_apply_against_current_project_state() {
    let mut project = project();
    let probability = ControllerAction::SetProbability {
        lane_id: ProceduralLaneId(1),
        probability_milli: 417,
    };
    let resolved = resolve_controller_action(&project, &probability).unwrap();
    apply_resolved_action(&mut project, &resolved).unwrap();
    assert!(matches!(
        project.procedural_lanes[0].transforms[0],
        ProceduralTransform::SeededProbability {
            probability_milli: 417,
            ..
        }
    ));

    let toggle = ControllerAction::ToggleTrackMute {
        track_id: TrackId(1),
    };
    let resolved = resolve_controller_action(&project, &toggle).unwrap();
    assert_eq!(
        resolved,
        ResolvedControllerAction::SetTrackMute {
            track_id: TrackId(1),
            muted: true,
        }
    );
    apply_resolved_action(&mut project, &resolved).unwrap();
    assert!(project.tracks[0].muted);
}

#[test]
fn learn_accepts_cc_and_positive_note_on_only() {
    assert_eq!(
        learn_source(&[0xb3, 21, 0]),
        Some(MidiControlSource::ControlChange {
            channel: Some(3),
            controller: 21,
        })
    );
    assert_eq!(
        learn_source(&[0x9f, 64, 100]),
        Some(MidiControlSource::Note {
            channel: Some(15),
            note: 64,
        })
    );
    assert_eq!(learn_source(&[0x9f, 64, 0]), None);
    assert_eq!(learn_source(&[0x8f, 64, 0]), None);
    assert_eq!(learn_source(&[0xe0, 0, 64]), None);
}

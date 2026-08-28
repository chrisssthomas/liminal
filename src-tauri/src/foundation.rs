use super::*;

fn authored_note(id: u64, start: MusicalTime, pitch: u8, velocity: u8, timing: i32) -> Event {
    authored_channel_note(id, start, pitch, velocity, timing, 9)
}

fn authored_channel_note(
    id: u64,
    start: MusicalTime,
    pitch: u8,
    velocity: u8,
    timing: i32,
    channel: u8,
) -> Event {
    Event::Note(NoteEvent {
        id: EventId(id),
        start,
        duration: MusicalTime::new(1, 4).expect("valid note duration"),
        pitch,
        velocity,
        release_velocity: None,
        channel,
        timing_offset_micros: timing,
        provenance: Provenance::Authored,
    })
}

pub(super) fn foundation_project() -> Project {
    let route = |channel_override| MidiRoute {
        destination: "mock".into(),
        channel_override: Some(channel_override),
        latency_micros: 0,
        tuning_output: liminal_core::TuningOutputMode::default(),
    };
    Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "Foundation".into(),
        root_seed: 7,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: MusicalTime::new(4, 1).expect("valid loop"),
        tuning: liminal_core::TuningDefinition::default(),
        tracks: vec![
            Track {
                id: TrackId(1),
                name: "Drums".into(),
                muted: false,
                tuning_override: None,
                route: route(9),
                active_pattern: PatternId(1),
                patterns: vec![
                    Pattern {
                        id: PatternId(1),
                        name: "Foundation A".into(),
                        length: MusicalTime::new(4, 1).expect("valid pattern length"),
                        seed: 7,
                        events: vec![
                            authored_note(1, MusicalTime::ZERO, 36, 112, 0),
                            authored_note(2, MusicalTime::new(2, 1).unwrap(), 38, 104, 3_500),
                        ],
                    },
                    Pattern {
                        id: PatternId(2),
                        name: "Displaced B".into(),
                        length: MusicalTime::new(15, 4).expect("valid pattern length"),
                        seed: 19,
                        events: vec![
                            authored_note(3, MusicalTime::new(1, 4).unwrap(), 36, 118, -2_000),
                            authored_note(4, MusicalTime::new(7, 4).unwrap(), 42, 76, 4_200),
                            authored_note(5, MusicalTime::new(3, 1).unwrap(), 38, 110, 7_000),
                        ],
                    },
                ],
            },
            Track {
                id: TrackId(2),
                name: "Bass".into(),
                muted: false,
                tuning_override: None,
                route: route(0),
                active_pattern: PatternId(1),
                patterns: vec![
                    Pattern {
                        id: PatternId(1),
                        name: "Sparse 15".into(),
                        length: MusicalTime::new(15, 4).unwrap(),
                        seed: 23,
                        events: vec![
                            authored_channel_note(6, MusicalTime::ZERO, 36, 92, -1_200, 0),
                            authored_channel_note(
                                7,
                                MusicalTime::new(9, 4).unwrap(),
                                43,
                                84,
                                2_100,
                                0,
                            ),
                        ],
                    },
                    Pattern {
                        id: PatternId(2),
                        name: "Answer 16".into(),
                        length: MusicalTime::new(4, 1).unwrap(),
                        seed: 29,
                        events: vec![
                            authored_channel_note(8, MusicalTime::new(1, 2).unwrap(), 38, 88, 0, 0),
                            authored_channel_note(
                                9,
                                MusicalTime::new(11, 4).unwrap(),
                                33,
                                96,
                                -800,
                                0,
                            ),
                        ],
                    },
                ],
            },
            Track {
                id: TrackId(3),
                name: "Harmony".into(),
                muted: false,
                tuning_override: None,
                route: route(1),
                active_pattern: PatternId(1),
                patterns: vec![
                    Pattern {
                        id: PatternId(1),
                        name: "Five-beat field".into(),
                        length: MusicalTime::new(5, 1).unwrap(),
                        seed: 31,
                        events: vec![
                            authored_channel_note(10, MusicalTime::ZERO, 55, 66, 1_500, 1),
                            authored_channel_note(11, MusicalTime::ZERO, 62, 59, -900, 1),
                            authored_channel_note(12, MusicalTime::ZERO, 69, 54, 2_800, 1),
                        ],
                    },
                    Pattern {
                        id: PatternId(2),
                        name: "Open answer".into(),
                        length: MusicalTime::new(4, 1).unwrap(),
                        seed: 37,
                        events: vec![
                            authored_channel_note(13, MusicalTime::ZERO, 53, 64, 0, 1),
                            authored_channel_note(14, MusicalTime::ZERO, 60, 57, 2_000, 1),
                            authored_channel_note(15, MusicalTime::ZERO, 70, 52, -1_300, 1),
                        ],
                    },
                ],
            },
            Track {
                id: TrackId(4),
                name: "Lead".into(),
                muted: false,
                tuning_override: None,
                route: route(2),
                active_pattern: PatternId(1),
                patterns: vec![
                    Pattern {
                        id: PatternId(1),
                        name: "Twenty-one step motif".into(),
                        length: MusicalTime::new(21, 4).unwrap(),
                        seed: 41,
                        events: vec![
                            authored_channel_note(
                                16,
                                MusicalTime::new(3, 4).unwrap(),
                                72,
                                73,
                                -2_400,
                                2,
                            ),
                            authored_channel_note(
                                17,
                                MusicalTime::new(11, 4).unwrap(),
                                74,
                                68,
                                1_600,
                                2,
                            ),
                            authored_channel_note(
                                18,
                                MusicalTime::new(19, 4).unwrap(),
                                67,
                                76,
                                600,
                                2,
                            ),
                        ],
                    },
                    Pattern {
                        id: PatternId(2),
                        name: "Contrary answer".into(),
                        length: MusicalTime::new(4, 1).unwrap(),
                        seed: 43,
                        events: vec![
                            authored_channel_note(
                                19,
                                MusicalTime::new(1, 4).unwrap(),
                                70,
                                70,
                                0,
                                2,
                            ),
                            authored_channel_note(
                                20,
                                MusicalTime::new(7, 4).unwrap(),
                                65,
                                74,
                                -1_000,
                                2,
                            ),
                            authored_channel_note(
                                21,
                                MusicalTime::new(13, 4).unwrap(),
                                69,
                                67,
                                2_200,
                                2,
                            ),
                        ],
                    },
                ],
            },
        ],
        scenes: vec![
            Scene {
                id: SceneId(1),
                name: "Polymetric Field".into(),
                evolution_policy: Default::default(),
                slots: (1..=4)
                    .map(|track_id| SceneSlot {
                        track_id: TrackId(track_id),
                        pattern_id: PatternId(1),
                    })
                    .collect(),
            },
            Scene {
                id: SceneId(2),
                name: "Aligned Answer".into(),
                evolution_policy: Default::default(),
                slots: (1..=4)
                    .map(|track_id| SceneSlot {
                        track_id: TrackId(track_id),
                        pattern_id: PatternId(2),
                    })
                    .collect(),
            },
        ],
        active_scene: Some(SceneId(1)),
        performance: Vec::new(),
        performance_origin: None,
        performance_replay_enabled: false,
        procedural_lanes: vec![ProceduralLane {
            id: ProceduralLaneId(1),
            name: "Evolving hats".into(),
            track_id: TrackId(1),
            pattern_id: PatternId(1),
            generator: ProceduralGenerator::Euclidean {
                pulses: 7,
                steps: 16,
                rotation: 1,
                pitch: 42,
                velocity: 78,
                channel: 9,
                gate_milli: 420,
            },
            transforms: vec![
                ProceduralTransform::SeededProbability {
                    probability_milli: 780,
                    seed_offset: 11,
                },
                ProceduralTransform::RatchetAccumulator {
                    base: 1,
                    increment: 1,
                    every_cycles: 8,
                    maximum: 4,
                },
            ],
            enabled: true,
        }],
        evolution_lanes: vec![EvolutionLane {
            id: EvolutionLaneId(1),
            name: "Hat density memory".into(),
            procedural_lane_id: ProceduralLaneId(1),
            target: EvolutionTarget::PulseCount,
            initial_value: 7,
            minimum: 2,
            maximum: 13,
            history_capacity: 16,
            phase_offset_cycles: 0,
            operators: vec![
                EvolutionOperator::Accumulate {
                    amount: 1,
                    every_cycles: 4,
                },
                EvolutionOperator::SparseRecovery {
                    threshold: 12,
                    consecutive_cycles: 2,
                    recovery_value: 3,
                    recovery_cycles: 2,
                },
            ],
            enabled: true,
        }],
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

pub(super) fn route_project_to_managed(project: &mut Project) {
    for track in &mut project.tracks {
        track.route.destination = MANAGED_VIRTUAL_OUTPUT_ID.into();
    }
}

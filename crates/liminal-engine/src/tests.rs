use super::*;
use crate::persistence::sidecar_path;
use liminal_core::{
    ChannelPressureEvent, ControlChangeEvent, CrossTrackRelationship, CrossTrackRelationshipId,
    CrossTrackRelationshipKind, DrumRoleLane, DrumRoleLaneId, DrumRoleProfile, Event, EventId,
    EvolutionLane, EvolutionLaneId, EvolutionOperator, EvolutionTarget, HarmonyChord,
    HarmonyChordId, HarmonyLane, HarmonyLaneId, HarmonyTransition, IntegerParameterPattern,
    LaunchQuantization, LinkSettings, MetricalAccent, MidiRoute, MotifLane, MotifLaneId,
    MotifVariation, MotifVariationId, MotifVariationKind, NoteEvent, PROJECT_SCHEMA_VERSION,
    Pattern, PatternId, PatternTransformGraph, PatternTransformKind, PerformanceAction,
    PerformanceEvent, PitchBendEvent, PolyPressureEvent, ProceduralGenerator, ProceduralLane,
    ProceduralLaneId, ProceduralTransform, ProgramChangeEvent, Project, Provenance,
    ReusableGraphId, ReusableTransformGraph, Scene, SceneId, SceneSlot, Track, TrackId,
    TransformCondition, TransformInput, TransformNode, TransformNodeId, VoiceLeadingSettings,
};
use liminal_time::MusicalTime;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

fn time(n: i64, d: u32) -> MusicalTime {
    MusicalTime::new(n, d).unwrap()
}
fn fixture() -> Project {
    Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "Foundation".into(),
        root_seed: 7,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: time(4, 1),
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
                length: time(1, 1),
                seed: 9,
                events: vec![Event::Note(NoteEvent {
                    id: EventId(1),
                    start: time(3, 4),
                    duration: time(1, 2),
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
fn quantization_uses_exact_upcoming_boundaries() {
    assert_eq!(
        quantized_boundary(time(7, 4), LaunchQuantization::Beat).unwrap(),
        time(2, 1)
    );
    assert_eq!(
        quantized_boundary(time(4, 1), LaunchQuantization::Bar).unwrap(),
        time(4, 1)
    );
    assert_eq!(
        quantized_boundary(time(17, 4), LaunchQuantization::Bars(2)).unwrap(),
        time(8, 1)
    );
    assert_eq!(
        quantized_boundary(time(7, 12), LaunchQuantization::Immediate).unwrap(),
        time(7, 12)
    );
}

#[test]
fn polymetric_common_boundary_is_exact_for_fifteen_sixteen_and_twenty_one_steps() {
    let mut project = fixture();
    let mut fifteen = project.tracks[0].clone();
    fifteen.id = TrackId(1);
    fifteen.patterns[0].length = time(15, 4);
    let mut sixteen = fifteen.clone();
    sixteen.id = TrackId(2);
    sixteen.patterns[0].length = time(16, 4);
    let mut twenty_one = fifteen.clone();
    twenty_one.id = TrackId(3);
    twenty_one.patterns[0].length = time(21, 4);
    project.tracks = vec![fifteen, sixteen, twenty_one];
    for track in &mut project.tracks {
        track.patterns[0].events.clear();
    }
    project.validate().unwrap();

    assert_eq!(common_pattern_period(&project).unwrap(), time(420, 1));
    assert_eq!(
        scene_launch_boundary(
            &project,
            time(17, 4),
            LaunchQuantization::CommonPatternBoundary,
        )
        .unwrap(),
        time(420, 1)
    );
    assert_eq!(
        scene_launch_boundary(
            &project,
            time(420, 1),
            LaunchQuantization::CommonPatternBoundary,
        )
        .unwrap(),
        time(420, 1)
    );
}

#[test]
fn step_and_custom_scene_quanta_retain_exact_rational_boundaries() {
    assert_eq!(
        quantized_boundary(time(7, 12), LaunchQuantization::Step).unwrap(),
        time(3, 4)
    );
    assert_eq!(
        quantized_boundary(time(8, 12), LaunchQuantization::Custom(time(7, 12)),).unwrap(),
        time(7, 6)
    );
    assert!(
        quantized_boundary(
            MusicalTime::ZERO,
            LaunchQuantization::Custom(MusicalTime::ZERO),
        )
        .is_err()
    );
}
#[test]
fn rendering_is_deterministic_and_ordered() {
    let project = fixture();
    let first = render(&project, MusicalTime::ZERO, time(4, 1)).unwrap();
    assert_eq!(
        first,
        render(&project, MusicalTime::ZERO, time(4, 1)).unwrap()
    );
    assert!(first.windows(2).all(|pair| pair[0].time <= pair[1].time));
}

#[test]
fn procedural_euclidean_probability_and_ratchet_evaluation_is_deterministic() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(1),
        name: "Accumulating hats".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        generator: ProceduralGenerator::Euclidean {
            pulses: 2,
            steps: 4,
            rotation: 0,
            pitch: 42,
            velocity: 91,
            channel: 9,
            gate_milli: 500,
        },
        transforms: vec![
            ProceduralTransform::SeededProbability {
                probability_milli: 1_000,
                seed_offset: 17,
            },
            ProceduralTransform::RatchetAccumulator {
                base: 1,
                increment: 1,
                every_cycles: 1,
                maximum: 3,
            },
        ],
        enabled: true,
    });
    let end = time(3, 1);
    let first = render(&project, MusicalTime::ZERO, end).unwrap();
    let second = render(&project, MusicalTime::ZERO, end).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        first
            .iter()
            .filter(|event| event.kind == MessageKind::NoteOn)
            .count(),
        12
    );
    assert!(first.iter().all(|event| event.data1 == 42));
}

#[test]
fn notes_cross_loop_boundaries_without_being_truncated() {
    let events = render(&fixture(), MusicalTime::ZERO, time(2, 1)).unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == MessageKind::NoteOff && event.time == time(5, 4))
    );
}

#[test]
fn repeated_save_replaces_existing_project_on_windows_and_recovers_backup() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("repeated.liminal.json");
    let mut project = fixture();
    save_project(&path, &project).unwrap();
    project.tempo_bpm = 97.5;
    save_project(&path, &project).unwrap();
    assert_eq!(load_project(&path).unwrap(), project);

    let backup = sidecar_path(&path, ".bak");
    fs::rename(&path, &backup).unwrap();
    fs::write(&path, b"interrupted save").unwrap();
    assert_eq!(load_project(&path).unwrap(), project);
}

#[test]
fn stop_releases_every_active_note() {
    let event = render(&fixture(), MusicalTime::ZERO, time(1, 1))
        .unwrap()
        .remove(0);
    let mut destination = MockMidiDestination::default();
    let mut ledger = NoteLedger::default();
    ledger.dispatch(&mut destination, &event);
    ledger.stop_all(&mut destination);
    assert!(ledger.is_empty());
    assert!(destination.messages.contains(&vec![0x80, 60, 0]));
    assert!(destination.messages.contains(&vec![0xB0, 123, 0]));
}

#[test]
fn legacy_project_without_link_or_performance_take_fields_migrates_by_default() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("legacy.json");
    let project = fixture();
    let mut value = serde_json::to_value(&project).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("link");
    object.remove("midi_clock_destination");
    object.remove("midi_clock_slave");
    object.remove("pattern_transforms");
    object.remove("reusable_transform_graphs");
    object.remove("performance_origin");
    object.remove("performance_replay_enabled");
    fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();

    let loaded = load_project(&path).unwrap();

    assert_eq!(loaded.link, liminal_core::LinkSettings::default());
    assert!(loaded.midi_clock_destination.is_none());
    assert!(loaded.pattern_transforms.is_empty());
    assert!(loaded.reusable_transform_graphs.is_empty());
    assert!(loaded.performance_origin.is_none());
    assert!(!loaded.performance_replay_enabled);
    loaded.validate().unwrap();
}
#[test]
fn ordered_pattern_transforms_are_exact_and_visible_in_rendering() {
    let mut project = fixture();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(1),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Transpose { semitones: 7 },
            },
            TransformNode {
                id: TransformNodeId(2),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Rotate { offset: time(1, 4) },
            },
            TransformNode {
                id: TransformNodeId(3),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Reverse,
            },
            TransformNode {
                id: TransformNodeId(4),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::VelocityScale { amount_milli: 500 },
            },
        ],
    });

    let events = render(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
    let note_on = events
        .iter()
        .find(|event| event.kind == MessageKind::NoteOn)
        .unwrap();

    assert_eq!(note_on.time, MusicalTime::ZERO);
    assert_eq!(note_on.data1, 67);
    assert_eq!(note_on.data2, 50);
}

#[test]
fn reverse_twice_and_full_length_rotation_preserve_authored_notes() {
    let project = fixture();
    let pattern = &project.tracks[0].patterns[0];
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(1),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Reverse,
            },
            TransformNode {
                id: TransformNodeId(2),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Reverse,
            },
            TransformNode {
                id: TransformNodeId(3),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Rotate {
                    offset: pattern.length,
                },
            },
        ],
    };

    let transformed = transform_pattern_notes(project.root_seed, pattern, Some(&graph), 0).unwrap();

    assert_eq!(transformed.len(), 1);
    assert_eq!(transformed[0].start, pattern.events[0].start());
    assert_eq!(transformed[0].pitch, 60);
    assert_eq!(transformed[0].provenance, Provenance::Transformed);
}

#[test]
fn seeded_thinning_is_cycle_scoped_and_deterministic() {
    let project = fixture();
    let pattern = &project.tracks[0].patterns[0];
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(9),
            enabled: true,
            input: TransformInput::Previous,
            parameter: None,
            condition: TransformCondition::Always,
            secondary_parameter: None,
            kind: PatternTransformKind::SeededThin {
                probability_milli: 500,
                seed_offset: 17,
            },
        }],
    };

    let first = transform_pattern_notes(project.root_seed, pattern, Some(&graph), 12).unwrap();
    let replay = transform_pattern_notes(project.root_seed, pattern, Some(&graph), 12).unwrap();

    assert_eq!(first, replay);
}

fn four_event_pattern() -> Pattern {
    Pattern {
        id: PatternId(1),
        name: "Four-event seed".into(),
        length: time(1, 1),
        seed: 44,
        events: [60_u8, 62, 64, 67]
            .into_iter()
            .enumerate()
            .map(|(index, pitch)| {
                Event::Note(NoteEvent {
                    id: EventId(u64::try_from(index + 1).unwrap()),
                    start: time(i64::try_from(index).unwrap(), 4),
                    duration: time(1, 8),
                    pitch,
                    velocity: 100,
                    release_velocity: None,
                    channel: 0,
                    timing_offset_micros: 0,
                    provenance: Provenance::Authored,
                })
            })
            .collect(),
    }
}

fn node(id: u64, kind: PatternTransformKind) -> TransformNode {
    TransformNode {
        id: TransformNodeId(id),
        enabled: true,
        input: TransformInput::Previous,
        parameter: None,
        secondary_parameter: None,
        condition: TransformCondition::Always,
        kind,
    }
}

fn parameter_node(
    id: u64,
    kind: PatternTransformKind,
    parameter: IntegerParameterPattern,
) -> TransformNode {
    TransformNode {
        parameter: Some(parameter),
        ..node(id, kind)
    }
}

#[test]
fn sequence_parameters_loop_or_hold_and_report_the_resolved_value() {
    let pattern = four_event_pattern();
    let looping = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![parameter_node(
            1,
            PatternTransformKind::Repeat { times: 1 },
            IntegerParameterPattern::Sequence {
                values: vec![1, 2, 3],
                looped: true,
            },
        )],
    };
    let counts_and_values: Vec<_> = (0..5)
        .map(|cycle| {
            let result = evaluate_pattern_transforms(7, &pattern, Some(&looping), cycle).unwrap();
            (result.notes.len(), result.traces[0].resolved_parameter)
        })
        .collect();
    assert_eq!(
        counts_and_values,
        vec![
            (4, Some(1)),
            (8, Some(2)),
            (12, Some(3)),
            (4, Some(1)),
            (8, Some(2)),
        ]
    );

    let holding = PatternTransformGraph {
        nodes: vec![parameter_node(
            2,
            PatternTransformKind::Repeat { times: 1 },
            IntegerParameterPattern::Sequence {
                values: vec![1, 2],
                looped: false,
            },
        )],
        ..looping
    };
    let held = evaluate_pattern_transforms(7, &pattern, Some(&holding), 99).unwrap();
    assert_eq!(held.notes.len(), 8);
    assert_eq!(held.traces[0].resolved_parameter, Some(2));
}

#[test]
fn primary_and_secondary_parameter_patterns_run_at_independent_lengths() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![1, 2, 3],
                looped: true,
            }),
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![1_000, 500],
                looped: true,
            }),
            ..node(
                11,
                PatternTransformKind::Ratchet {
                    count: 1,
                    gate_milli: 1_000,
                },
            )
        }],
    };

    let evaluations: Vec<_> = (0..6)
        .map(|cycle| evaluate_pattern_transforms(31, &pattern, Some(&graph), cycle).unwrap())
        .collect();
    let resolved: Vec<_> = evaluations
        .iter()
        .map(|evaluation| {
            (
                evaluation.traces[0].resolved_parameter,
                evaluation.traces[0].resolved_secondary_parameter,
                evaluation.notes.len(),
            )
        })
        .collect();
    assert_eq!(
        resolved,
        vec![
            (Some(1), Some(1_000), 4),
            (Some(2), Some(500), 8),
            (Some(3), Some(1_000), 12),
            (Some(1), Some(500), 4),
            (Some(2), Some(1_000), 8),
            (Some(3), Some(500), 12),
        ]
    );
    assert!(
        evaluations[1]
            .notes
            .iter()
            .all(|note| note.duration == time(1, 32))
    );
    assert!(evaluations[1].explanations.iter().all(|explanation| {
        explanation.steps.iter().all(|step| {
            step.resolved_parameter == Some(2) && step.resolved_secondary_parameter == Some(500)
        })
    }));
    assert_eq!(
        evaluations,
        (0..6)
            .map(|cycle| evaluate_pattern_transforms(31, &pattern, Some(&graph), cycle).unwrap())
            .collect::<Vec<_>>()
    );
}

#[test]
fn secondary_patterns_drive_fragment_scale_and_register_values() {
    let pattern = four_event_pattern();
    let fragment = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![0, 2],
                looped: true,
            }),
            ..node(21, PatternTransformKind::Fragment { parts: 4, index: 0 })
        }],
    };
    let fragment_cycle = evaluate_pattern_transforms(1, &pattern, Some(&fragment), 1).unwrap();
    assert_eq!(
        fragment_cycle.traces[0].resolved_secondary_parameter,
        Some(2)
    );
    assert_eq!(fragment_cycle.notes.len(), 1);
    assert_eq!(fragment_cycle.notes[0].pitch, 64);
    assert_eq!(fragment_cycle.notes[0].start, MusicalTime::ZERO);

    let scale = PatternTransformGraph {
        nodes: vec![TransformNode {
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![1, 1 << 7],
                looped: true,
            }),
            ..node(
                22,
                PatternTransformKind::ScaleQuantize {
                    root: 0,
                    pitch_class_mask: 1,
                },
            )
        }],
        ..fragment.clone()
    };
    let scale_cycle = evaluate_pattern_transforms(1, &pattern, Some(&scale), 1).unwrap();
    assert_eq!(
        scale_cycle.traces[0].resolved_secondary_parameter,
        Some(1 << 7)
    );
    assert!(scale_cycle.notes.iter().all(|note| note.pitch % 12 == 7));

    let fold = PatternTransformGraph {
        nodes: vec![TransformNode {
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![60, 72],
                looped: true,
            }),
            ..node(23, PatternTransformKind::RegisterFold { low: 48, high: 72 })
        }],
        ..fragment
    };
    let narrow = evaluate_pattern_transforms(1, &pattern, Some(&fold), 0).unwrap();
    let wide = evaluate_pattern_transforms(1, &pattern, Some(&fold), 1).unwrap();
    assert!(
        narrow
            .notes
            .iter()
            .all(|note| (48..=60).contains(&note.pitch))
    );
    assert_eq!(
        wide.notes.iter().map(|note| note.pitch).collect::<Vec<_>>(),
        vec![60, 62, 64, 67]
    );
}
#[test]
fn seeded_range_parameters_are_bounded_cycle_scoped_and_replayable() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![parameter_node(
            7,
            PatternTransformKind::Transpose { semitones: 0 },
            IntegerParameterPattern::SeededRange {
                minimum: -12,
                maximum: 12,
                seed_offset: 91,
            },
        )],
    };
    let evaluate = || {
        (0..256)
            .map(|cycle| evaluate_pattern_transforms(55, &pattern, Some(&graph), cycle).unwrap())
            .collect::<Vec<_>>()
    };
    let first = evaluate();
    let replay = evaluate();
    assert_eq!(first, replay);
    let values: BTreeSet<_> = first
        .iter()
        .map(|result| result.traces[0].resolved_parameter.unwrap())
        .collect();
    assert!(values.len() > 1);
    assert!(values.iter().all(|value| (-12..=12).contains(value)));
}

#[test]
fn ramp_and_triangle_parameters_follow_exact_cycle_shapes() {
    let pattern = four_event_pattern();
    let ramp = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![parameter_node(
            1,
            PatternTransformKind::Repeat { times: 1 },
            IntegerParameterPattern::LinearRamp {
                start: 1,
                end: 4,
                cycles: 3,
                looped: true,
            },
        )],
    };
    let ramp_values: Vec<_> = (0..6)
        .map(|cycle| {
            evaluate_pattern_transforms(1, &pattern, Some(&ramp), cycle)
                .unwrap()
                .traces[0]
                .resolved_parameter
                .unwrap()
        })
        .collect();
    assert_eq!(ramp_values, vec![1, 2, 3, 4, 1, 2]);

    let triangle = PatternTransformGraph {
        nodes: vec![parameter_node(
            2,
            PatternTransformKind::Transpose { semitones: 0 },
            IntegerParameterPattern::TriangleLfo {
                low: 0,
                high: 12,
                period: 4,
                phase: 0,
            },
        )],
        ..ramp
    };
    let triangle_values: Vec<_> = (0..6)
        .map(|cycle| {
            evaluate_pattern_transforms(1, &pattern, Some(&triangle), cycle)
                .unwrap()
                .traces[0]
                .resolved_parameter
                .unwrap()
        })
        .collect();
    assert_eq!(triangle_values, vec![0, 6, 12, 6, 0, 6]);
}

#[test]
fn event_explanations_follow_sources_copies_changes_and_bypasses() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                condition: TransformCondition::Every {
                    period: 2,
                    offset: 1,
                },
                ..node(1, PatternTransformKind::Reverse)
            },
            node(2, PatternTransformKind::Repeat { times: 2 }),
            node(3, PatternTransformKind::Transpose { semitones: 7 }),
        ],
    };

    let evaluation = evaluate_pattern_transforms(7, &pattern, Some(&graph), 0).unwrap();
    let replay = evaluate_pattern_transforms(7, &pattern, Some(&graph), 0).unwrap();

    assert_eq!(evaluation, replay);
    assert_eq!(evaluation.notes.len(), evaluation.explanations.len());
    assert_eq!(evaluation.notes.len(), 8);
    for (note, explanation) in evaluation.notes.iter().zip(&evaluation.explanations) {
        assert_eq!(explanation.event_id, note.id.0);
        assert!((1..=4).contains(&explanation.source_event_id));
        assert_eq!(
            explanation
                .steps
                .iter()
                .map(|step| step.node_id)
                .collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert!(explanation.steps.iter().all(|step| step.node_id != 1));
    }
    assert!(evaluation.explanations.iter().any(|explanation| {
        explanation.steps[0].input_event_id != explanation.steps[0].output_event_id
            && explanation.steps[0].changes.contains(&"identity")
    }));
    assert!(
        evaluation
            .explanations
            .iter()
            .all(|explanation| explanation.steps[1].changes.contains(&"pitch"))
    );

    let untransformed = evaluate_pattern_transforms(7, &pattern, None, 0).unwrap();
    assert!(
        untransformed
            .explanations
            .iter()
            .all(
                |explanation| explanation.event_id == explanation.source_event_id
                    && explanation.steps.is_empty()
            )
    );
}

#[test]
fn reusable_graphs_nest_replay_and_preserve_authored_lineage() {
    let pattern = four_event_pattern();
    let reusable_graphs = vec![
        ReusableTransformGraph {
            id: ReusableGraphId(1),
            name: "Fifth".into(),
            nodes: vec![node(101, PatternTransformKind::Transpose { semitones: 7 })],
        },
        ReusableTransformGraph {
            id: ReusableGraphId(2),
            name: "Fifth plus gate".into(),
            nodes: vec![
                node(
                    201,
                    PatternTransformKind::ApplyReusable {
                        graph_id: ReusableGraphId(1),
                    },
                ),
                node(
                    202,
                    PatternTransformKind::DurationGate { amount_milli: 500 },
                ),
            ],
        },
    ];
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            1,
            PatternTransformKind::ApplyReusable {
                graph_id: ReusableGraphId(2),
            },
        )],
    };

    let first =
        evaluate_pattern_transforms_with_library(71, &pattern, Some(&graph), &reusable_graphs, 9)
            .unwrap();
    let replay =
        evaluate_pattern_transforms_with_library(71, &pattern, Some(&graph), &reusable_graphs, 9)
            .unwrap();

    assert_eq!(first, replay);
    assert!(first.notes.iter().all(|note| note.pitch >= 67));
    assert!(first.notes.iter().all(|note| note.duration == time(1, 16)));
    assert!(first.explanations.iter().all(|explanation| {
        (1..=4).contains(&explanation.source_event_id)
            && explanation
                .steps
                .iter()
                .filter(|step| step.kind == "apply_reusable")
                .count()
                == 2
            && explanation.steps.iter().any(|step| step.node_id == 101)
            && explanation.steps.iter().any(|step| step.node_id == 202)
    }));
}

#[test]
fn branches_can_fork_from_source_and_merge_with_unique_deterministic_lineage() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(1, PatternTransformKind::Transpose { semitones: 7 }),
            TransformNode {
                input: TransformInput::Source,
                ..node(2, PatternTransformKind::Reverse)
            },
            TransformNode {
                input: TransformInput::Merge(vec![TransformNodeId(1), TransformNodeId(2)]),
                ..node(
                    3,
                    PatternTransformKind::DurationGate {
                        amount_milli: 1_000,
                    },
                )
            },
        ],
    };

    let evaluation = evaluate_pattern_transforms(81, &pattern, Some(&graph), 12).unwrap();
    let replay = evaluate_pattern_transforms(81, &pattern, Some(&graph), 12).unwrap();

    assert_eq!(evaluation, replay);
    assert_eq!(evaluation.notes.len(), 8);
    assert_eq!(
        evaluation
            .notes
            .iter()
            .map(|note| note.id)
            .collect::<BTreeSet<_>>()
            .len(),
        8
    );
    assert!(evaluation.notes.iter().any(|note| note.pitch == 60));
    assert!(evaluation.notes.iter().any(|note| note.pitch == 67));
    assert!(evaluation.explanations.iter().all(|explanation| {
        (1..=4).contains(&explanation.source_event_id)
            && explanation.steps.iter().any(|step| step.kind == "merge")
    }));
    assert!(evaluation.explanations.iter().any(|explanation| {
        explanation
            .steps
            .iter()
            .any(|step| step.kind == "merge" && step.changes.contains(&"identity"))
    }));
    assert_eq!(evaluation.traces[2].before_count, 8);
    assert_eq!(evaluation.traces[2].after_count, 8);
}

#[test]
fn repeat_fragment_and_ratchet_create_exact_bounded_structures() {
    let pattern = four_event_pattern();
    let repeat_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(1, PatternTransformKind::Repeat { times: 3 })],
    };
    let repeated = evaluate_pattern_transforms(7, &pattern, Some(&repeat_graph), 0).unwrap();
    assert_eq!(repeated.notes.len(), 12);
    assert_eq!(repeated.traces[0].before_count, 4);
    assert_eq!(repeated.traces[0].after_count, 12);
    let ids: BTreeSet<_> = repeated.notes.iter().map(|note| note.id).collect();
    assert_eq!(ids.len(), 12);
    assert!(
        repeated
            .notes
            .iter()
            .all(|note| note.start < pattern.length)
    );

    let fragment_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            2,
            PatternTransformKind::Fragment { parts: 2, index: 1 },
        )],
    };
    let fragment = transform_pattern_notes(7, &pattern, Some(&fragment_graph), 0).unwrap();
    assert_eq!(fragment.len(), 2);
    assert_eq!(fragment[0].start, MusicalTime::ZERO);
    assert_eq!(fragment[1].start, time(1, 4));

    let ratchet_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            3,
            PatternTransformKind::Ratchet {
                count: 3,
                gate_milli: 750,
            },
        )],
    };
    let ratcheted = transform_pattern_notes(7, &pattern, Some(&ratchet_graph), 0).unwrap();
    assert_eq!(ratcheted.len(), 12);
    assert_eq!(ratcheted[0].duration, time(1, 32));
}

#[test]
fn mirror_gate_and_timing_nodes_are_exact_and_composable() {
    let pattern = four_event_pattern();
    let mirror_twice = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(1, PatternTransformKind::MirrorTime),
            node(2, PatternTransformKind::MirrorTime),
            node(3, PatternTransformKind::DurationGate { amount_milli: 500 }),
            node(
                4,
                PatternTransformKind::TimingNudge {
                    offset_micros: -2_500,
                },
            ),
        ],
    };
    let result = transform_pattern_notes(7, &pattern, Some(&mirror_twice), 0).unwrap();
    for (source, transformed) in pattern.events.iter().zip(&result) {
        let Event::Note(source) = source else {
            unreachable!("note-only fixture")
        };
        assert_eq!(transformed.start, source.start);
        assert_eq!(transformed.duration, time(1, 16));
        assert_eq!(transformed.timing_offset_micros, -2_500);
    }
}

#[test]
fn pitch_constraints_quantize_invert_and_fold_without_hidden_randomness() {
    let mut pattern = four_event_pattern();
    let Event::Note(first) = &mut pattern.events[0] else {
        unreachable!("note-only fixture")
    };
    first.pitch = 61;
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(
                1,
                PatternTransformKind::ScaleQuantize {
                    root: 0,
                    pitch_class_mask: 1_709,
                },
            ),
            node(2, PatternTransformKind::InvertPitch { axis: 60 }),
            node(3, PatternTransformKind::RegisterFold { low: 48, high: 71 }),
        ],
    };
    let first = transform_pattern_notes(9, &pattern, Some(&graph), 0).unwrap();
    let replay = transform_pattern_notes(9, &pattern, Some(&graph), 0).unwrap();
    assert_eq!(first, replay);
    assert!(first.iter().all(|note| (48..=71).contains(&note.pitch)));
    assert_eq!(first[0].pitch, 60);
}

#[test]
fn stretch_and_compress_are_exact_inverses_without_wrap() {
    for (stretch, compress) in [(1_250, 800), (2_000, 500), (4_000, 250)] {
        let mut pattern = four_event_pattern();
        pattern.events.truncate(1);
        let Event::Note(note) = &mut pattern.events[0] else {
            unreachable!("note-only fixture")
        };
        note.start = time(1, 8);
        note.duration = time(1, 16);
        let graph = PatternTransformGraph {
            track_id: TrackId(1),
            pattern_id: PatternId(1),
            nodes: vec![
                node(
                    1,
                    PatternTransformKind::Stretch {
                        factor_milli: stretch,
                    },
                ),
                node(
                    2,
                    PatternTransformKind::Compress {
                        factor_milli: compress,
                    },
                ),
            ],
        };

        let result = transform_pattern_notes(7, &pattern, Some(&graph), 0).unwrap();
        assert_eq!(result[0].start, time(1, 8));
        assert_eq!(result[0].duration, time(1, 16));
    }
}

#[test]
fn step_and_pitch_class_masks_report_every_removed_lineage() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                parameter: Some(IntegerParameterPattern::Constant(4)),
                secondary_parameter: Some(IntegerParameterPattern::Constant(0b0101)),
                ..node(
                    31,
                    PatternTransformKind::Mask {
                        steps: 4,
                        step_mask: 0b0101,
                    },
                )
            },
            node(
                32,
                PatternTransformKind::PitchClassMask {
                    root: 0,
                    pitch_class_mask: 1,
                },
            ),
        ],
    };

    let evaluation = evaluate_pattern_transforms(17, &pattern, Some(&graph), 0).unwrap();
    let replay = evaluate_pattern_transforms(17, &pattern, Some(&graph), 0).unwrap();
    assert_eq!(evaluation, replay);
    assert_eq!(
        evaluation
            .notes
            .iter()
            .map(|note| note.id.0)
            .collect::<Vec<_>>(),
        vec![1]
    );
    assert_eq!(evaluation.removed_explanations.len(), 3);
    assert_eq!(
        evaluation
            .removed_explanations
            .iter()
            .map(|explanation| explanation.steps.last().unwrap().kind)
            .collect::<Vec<_>>(),
        vec!["mask", "mask", "pitch_class_mask"]
    );
    assert!(
        evaluation
            .removed_explanations
            .iter()
            .all(|explanation| { explanation.steps.last().unwrap().changes == vec!["removed"] })
    );
}

#[test]
fn repetition_velocity_and_flam_create_stable_articulated_copies() {
    let mut pattern = four_event_pattern();
    for event in &mut pattern.events {
        let Event::Note(note) = event else {
            unreachable!("note-only fixture")
        };
        note.pitch = 60;
    }
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(
                41,
                PatternTransformKind::RepetitionVelocity { amount_milli: 800 },
            ),
            node(
                42,
                PatternTransformKind::Flam {
                    delay_micros: 20_000,
                    velocity_milli: 500,
                },
            ),
        ],
    };

    let evaluation = evaluate_pattern_transforms(19, &pattern, Some(&graph), 3).unwrap();
    let replay = evaluate_pattern_transforms(19, &pattern, Some(&graph), 3).unwrap();
    assert_eq!(evaluation, replay);
    assert_eq!(evaluation.notes.len(), 8);
    assert_eq!(
        evaluation
            .notes
            .iter()
            .filter(|note| note.timing_offset_micros == 0)
            .map(|note| note.velocity)
            .collect::<Vec<_>>(),
        vec![100, 80, 64, 51]
    );
    assert_eq!(
        evaluation
            .notes
            .iter()
            .filter(|note| note.timing_offset_micros == 20_000)
            .map(|note| note.velocity)
            .collect::<Vec<_>>(),
        vec![50, 40, 32, 26]
    );
    assert_eq!(
        evaluation
            .notes
            .iter()
            .map(|note| note.id)
            .collect::<BTreeSet<_>>()
            .len(),
        8
    );
}

#[test]
fn octave_displacement_and_pedal_tones_accept_cycle_parameters() {
    let pattern = four_event_pattern();
    let octave_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![parameter_node(
            51,
            PatternTransformKind::OctaveDisplace { octaves: 1 },
            IntegerParameterPattern::Sequence {
                values: vec![1, -1],
                looped: true,
            },
        )],
    };
    let high = transform_pattern_notes(23, &pattern, Some(&octave_graph), 0).unwrap();
    let low = transform_pattern_notes(23, &pattern, Some(&octave_graph), 1).unwrap();
    assert_eq!(high[0].pitch, 72);
    assert_eq!(low[0].pitch, 48);

    let pedal_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(52, PatternTransformKind::PedalTone { pitch: 43 })],
    };
    let pedal = transform_pattern_notes(23, &pattern, Some(&pedal_graph), 0).unwrap();
    assert!(pedal.iter().all(|note| note.pitch == 43));
}
#[test]
fn stutter_repeats_one_exact_slice_with_stable_lineage() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            61,
            PatternTransformKind::Stutter {
                slices: 4,
                index: 1,
            },
        )],
    };

    let evaluation = evaluate_pattern_transforms(101, &pattern, Some(&graph), 2).unwrap();
    let replay = evaluate_pattern_transforms(101, &pattern, Some(&graph), 2).unwrap();
    assert_eq!(evaluation, replay);
    assert_eq!(
        evaluation
            .notes
            .iter()
            .map(|note| note.start)
            .collect::<Vec<_>>(),
        vec![time(0, 1), time(1, 4), time(1, 2), time(3, 4)]
    );
    assert!(evaluation.notes.iter().all(|note| note.pitch == 62));
    assert_eq!(
        evaluation
            .notes
            .iter()
            .map(|note| note.id)
            .collect::<BTreeSet<_>>()
            .len(),
        4
    );
    assert_eq!(evaluation.removed_explanations.len(), 3);
    assert!(evaluation.removed_explanations.iter().all(|explanation| {
        explanation
            .steps
            .last()
            .is_some_and(|step| step.kind == "stutter")
    }));
}

#[test]
fn swing_and_density_fill_use_exact_steps_and_deterministic_ids() {
    let pattern = four_event_pattern();
    let swing_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            62,
            PatternTransformKind::Swing {
                steps: 4,
                amount_milli: 1_000,
            },
        )],
    };
    let swung = transform_pattern_notes(103, &pattern, Some(&swing_graph), 0).unwrap();
    assert_eq!(
        swung.iter().map(|note| note.start).collect::<Vec<_>>(),
        vec![time(0, 1), time(3, 8), time(1, 2), time(7, 8)]
    );

    let mut sparse = pattern;
    sparse.events.truncate(1);
    let fill_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            63,
            PatternTransformKind::DensityFill {
                steps: 4,
                probability_milli: 1_000,
                seed_offset: 11,
            },
        )],
    };
    let filled = evaluate_pattern_transforms(103, &sparse, Some(&fill_graph), 7).unwrap();
    let replay = evaluate_pattern_transforms(103, &sparse, Some(&fill_graph), 7).unwrap();
    assert_eq!(filled, replay);
    assert_eq!(filled.notes.len(), 4);
    assert_eq!(
        filled
            .notes
            .iter()
            .map(|note| note.start)
            .collect::<Vec<_>>(),
        vec![time(0, 1), time(1, 4), time(1, 2), time(3, 4)]
    );
    assert_eq!(
        filled
            .notes
            .iter()
            .map(|note| note.id)
            .collect::<BTreeSet<_>>()
            .len(),
        4
    );
    assert_eq!(
        filled
            .notes
            .iter()
            .map(|note| note.velocity)
            .collect::<Vec<_>>(),
        vec![100, 75, 75, 75]
    );
}

#[test]
fn velocity_curve_legato_and_interval_remap_are_exact_and_composable() {
    let mut pattern = four_event_pattern();
    let pitches = [60, 67, 64, 71];
    for (event, pitch) in pattern.events.iter_mut().zip(pitches) {
        let Event::Note(note) = event else {
            unreachable!("note-only fixture")
        };
        note.pitch = pitch;
        note.velocity = 64;
    }
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(64, PatternTransformKind::VelocityCurve { midpoint: 32 }),
            node(
                65,
                PatternTransformKind::IntervalRemap {
                    source_semitones: 7,
                    target_semitones: 5,
                },
            ),
        ],
    };
    let result = transform_pattern_notes(107, &pattern, Some(&graph), 0).unwrap();
    assert_eq!(
        result.iter().map(|note| note.velocity).collect::<Vec<_>>(),
        vec![32; 4]
    );
    assert_eq!(
        result.iter().map(|note| note.pitch).collect::<Vec<_>>(),
        vec![60, 65, 62, 67]
    );

    for event in &mut pattern.events {
        let Event::Note(note) = event else {
            unreachable!("note-only fixture")
        };
        note.pitch = 60;
    }
    let legato_graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            66,
            PatternTransformKind::Legato { overlap_milli: 100 },
        )],
    };
    let legato = transform_pattern_notes(107, &pattern, Some(&legato_graph), 0).unwrap();
    assert_eq!(legato[0].duration, time(11, 40));
    assert_eq!(legato[1].duration, time(11, 40));
    assert_eq!(legato[2].duration, time(11, 40));
    assert_eq!(legato[3].duration, time(1, 8));
}
#[test]
fn cycle_conditions_create_reproducible_multi_bar_variation_and_diagnostics() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(1),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Every {
                    period: 4,
                    offset: 3,
                },
                secondary_parameter: None,
                kind: PatternTransformKind::Transpose { semitones: 7 },
            },
            TransformNode {
                id: TransformNodeId(2),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Every {
                    period: 7,
                    offset: 6,
                },
                secondary_parameter: None,
                kind: PatternTransformKind::Fragment { parts: 2, index: 1 },
            },
            node(
                3,
                PatternTransformKind::ScaleQuantize {
                    root: 0,
                    pitch_class_mask: 1_709,
                },
            ),
        ],
    };

    let first: Vec<_> = (0..16)
        .map(|cycle| evaluate_pattern_transforms(99, &pattern, Some(&graph), cycle).unwrap())
        .collect();
    let replay: Vec<_> = (0..16)
        .map(|cycle| evaluate_pattern_transforms(99, &pattern, Some(&graph), cycle).unwrap())
        .collect();

    assert_eq!(first, replay);
    assert!(!first[0].traces[0].condition_matched);
    assert!(first[3].traces[0].condition_matched);
    assert!(first[6].traces[1].condition_matched);
    assert_eq!(first[6].notes.len(), 2);
    assert_eq!(first[3].notes[0].pitch, 67);
}

#[test]
fn seeded_node_conditions_are_replayable_and_cycle_scoped() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(1),
            enabled: true,
            input: TransformInput::Previous,
            parameter: None,
            condition: TransformCondition::SeededProbability {
                probability_milli: 500,
                seed_offset: 81,
            },
            secondary_parameter: None,
            kind: PatternTransformKind::Reverse,
        }],
    };
    let first: Vec<_> = (0..32)
        .map(|cycle| evaluate_pattern_transforms(123, &pattern, Some(&graph), cycle).unwrap())
        .collect();
    let replay: Vec<_> = (0..32)
        .map(|cycle| evaluate_pattern_transforms(123, &pattern, Some(&graph), cycle).unwrap())
        .collect();
    assert_eq!(first, replay);
    assert!(
        first
            .iter()
            .any(|evaluation| evaluation.traces[0].condition_matched)
    );
    assert!(
        first
            .iter()
            .any(|evaluation| !evaluation.traces[0].condition_matched)
    );
}

#[test]
fn legacy_transform_node_without_condition_migrates_to_always() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("legacy-transform.json");
    let mut project = fixture();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(1, PatternTransformKind::Reverse)],
    });
    let mut value = serde_json::to_value(project).unwrap();
    let legacy_node = value["pattern_transforms"][0]["nodes"][0]
        .as_object_mut()
        .unwrap();
    legacy_node.remove("condition");
    legacy_node.remove("parameter");
    legacy_node.remove("secondary_parameter");
    legacy_node.remove("input");
    fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();

    let loaded = load_project(&path).unwrap();

    assert_eq!(
        loaded.pattern_transforms[0].nodes[0].condition,
        TransformCondition::Always
    );
    assert!(loaded.pattern_transforms[0].nodes[0].parameter.is_none());
    assert!(
        loaded.pattern_transforms[0].nodes[0]
            .secondary_parameter
            .is_none()
    );
    assert_eq!(
        loaded.pattern_transforms[0].nodes[0].input,
        TransformInput::Previous
    );
}

#[test]
fn save_load_is_equivalent() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.json");
    let project = fixture();
    save_project(&path, &project).unwrap();
    assert_eq!(load_project(&path).unwrap(), project);
}

#[test]
fn fragment_reports_removed_events_with_resolved_primary_and_secondary_values() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            parameter: Some(IntegerParameterPattern::Constant(2)),
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![0, 1],
                looped: true,
            }),
            ..node(41, PatternTransformKind::Fragment { parts: 4, index: 0 })
        }],
    };

    let evaluation = evaluate_pattern_transforms(19, &pattern, Some(&graph), 1).unwrap();

    assert_eq!(
        evaluation
            .notes
            .iter()
            .map(|note| note.id.0)
            .collect::<Vec<_>>(),
        vec![3, 4]
    );
    assert_eq!(
        evaluation
            .removed_explanations
            .iter()
            .map(|explanation| explanation.event_id)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(evaluation.removed_explanations.iter().all(|explanation| {
        explanation.event_id == explanation.source_event_id
            && explanation.steps.len() == 1
            && explanation.steps[0].node_id == 41
            && explanation.steps[0].kind == "fragment"
            && explanation.steps[0].resolved_parameter == Some(2)
            && explanation.steps[0].resolved_secondary_parameter == Some(1)
            && explanation.steps[0].changes == vec!["removed"]
    }));
}

#[test]
fn seeded_thin_removal_explanations_are_deterministic_and_condition_scoped() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(
            42,
            PatternTransformKind::SeededThin {
                probability_milli: 0,
                seed_offset: 99,
            },
        )],
    };

    let first = evaluate_pattern_transforms(23, &pattern, Some(&graph), 7).unwrap();
    let replay = evaluate_pattern_transforms(23, &pattern, Some(&graph), 7).unwrap();
    assert_eq!(first, replay);
    assert!(first.notes.is_empty());
    assert_eq!(first.removed_explanations.len(), 4);
    assert!(first.removed_explanations.iter().all(|explanation| {
        explanation.steps.last().is_some_and(|step| {
            step.kind == "seeded_thin"
                && step.resolved_parameter.is_none()
                && step.changes == vec!["removed"]
        })
    }));

    let bypassed = PatternTransformGraph {
        nodes: vec![TransformNode {
            condition: TransformCondition::Every {
                period: 2,
                offset: 0,
            },
            ..graph.nodes[0].clone()
        }],
        ..graph
    };
    let bypassed = evaluate_pattern_transforms(23, &pattern, Some(&bypassed), 7).unwrap();
    assert_eq!(bypassed.notes.len(), 4);
    assert!(bypassed.removed_explanations.is_empty());
}

#[test]
fn reusable_filter_removals_compose_the_full_authored_lineage() {
    let pattern = four_event_pattern();
    let reusable_graphs = vec![ReusableTransformGraph {
        id: ReusableGraphId(8),
        name: "Second half".into(),
        nodes: vec![node(
            801,
            PatternTransformKind::Fragment { parts: 2, index: 1 },
        )],
    }];
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(80, PatternTransformKind::Transpose { semitones: 5 }),
            node(
                81,
                PatternTransformKind::ApplyReusable {
                    graph_id: ReusableGraphId(8),
                },
            ),
        ],
    };

    let evaluation =
        evaluate_pattern_transforms_with_library(29, &pattern, Some(&graph), &reusable_graphs, 0)
            .unwrap();

    assert_eq!(evaluation.removed_explanations.len(), 2);
    assert!(evaluation.removed_explanations.iter().all(|explanation| {
        (1..=2).contains(&explanation.source_event_id)
            && explanation
                .steps
                .iter()
                .map(|step| step.node_id)
                .collect::<Vec<_>>()
                == vec![80, 81, 801]
            && explanation
                .steps
                .last()
                .is_some_and(|step| step.changes == vec!["removed"])
    }));
}

#[test]
fn branch_local_filter_removals_remain_visible_when_source_is_selected_later() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(91, PatternTransformKind::Fragment { parts: 2, index: 0 }),
            TransformNode {
                input: TransformInput::Source,
                ..node(92, PatternTransformKind::Reverse)
            },
        ],
    };

    let evaluation = evaluate_pattern_transforms(31, &pattern, Some(&graph), 0).unwrap();

    assert_eq!(evaluation.notes.len(), 4);
    assert_eq!(
        evaluation
            .removed_explanations
            .iter()
            .map(|explanation| explanation.event_id)
            .collect::<Vec<_>>(),
        vec![3, 4]
    );
    assert!(
        evaluation
            .removed_explanations
            .iter()
            .all(|explanation| explanation.steps.last().unwrap().node_id == 91)
    );
}

#[test]
fn finite_take_closes_notes_that_cross_the_stop_boundary() {
    let project = fixture();
    let end = time(1, 1);
    let events = render_take(&project, MusicalTime::ZERO, end).unwrap();

    let note_ons = events
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOn)
        .count();
    let note_offs = events
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOff)
        .count();
    assert_eq!(note_ons, note_offs);
    assert!(events.iter().any(|event| {
        event.kind == MessageKind::NoteOff && event.time == end && event.source_event == EventId(1)
    }));
}

#[test]
fn scene_replay_does_not_emit_or_freeze_an_orphan_note_off() {
    let mut project = fixture();
    let mut second = project.tracks[0].patterns[0].clone();
    second.id = PatternId(2);
    second.name = "Mid-note scene".into();
    let Event::Note(note) = &mut second.events[0] else {
        unreachable!("note-only fixture")
    };
    note.id = EventId(2);
    note.start = time(1, 4);
    note.duration = time(1, 2);
    project.tracks[0].patterns.push(second);
    project.scenes = vec![Scene {
        id: SceneId(2),
        name: "B".into(),
        evolution_policy: Default::default(),
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(2),
        }],
    }];
    project.performance_origin = Some(project.capture_performance_origin());
    project.performance = vec![PerformanceEvent {
        time: time(1, 2),
        action: PerformanceAction::SceneLaunch {
            scene_id: SceneId(2),
            quantization: LaunchQuantization::Immediate,
        },
    }];
    project.performance_replay_enabled = true;
    project.validate().unwrap();

    let events = render_take(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
    assert!(!events.iter().any(|event| event.source_event == EventId(2)));
    let frozen = freeze_performance_take(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
    assert!(frozen.tracks[0].patterns[0].events.is_empty());
}
#[test]
fn four_minute_performance_take_replays_identically_after_reopen() {
    let mut project = fixture();
    let first_pattern = &mut project.tracks[0].patterns[0];
    first_pattern.events = vec![Event::Note(NoteEvent {
        id: EventId(1),
        start: MusicalTime::ZERO,
        duration: time(1, 8),
        pitch: 60,
        velocity: 100,
        release_velocity: None,
        channel: 0,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    })];
    let mut second_pattern = first_pattern.clone();
    second_pattern.id = PatternId(2);
    second_pattern.name = "Scene B".into();
    second_pattern.events = vec![Event::Note(NoteEvent {
        id: EventId(2),
        pitch: 72,
        ..match &first_pattern.events[0] {
            Event::Note(note) => note.clone(),
            Event::ControlChange(_)
            | Event::PitchBend(_)
            | Event::ChannelPressure(_)
            | Event::PolyPressure(_)
            | Event::ProgramChange(_) => unreachable!("note-only fixture"),
        }
    })];
    project.tracks[0].patterns.push(second_pattern);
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
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(1),
        name: "Accumulating hats".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        generator: ProceduralGenerator::Euclidean {
            pulses: 3,
            steps: 8,
            rotation: 1,
            pitch: 42,
            velocity: 81,
            channel: 9,
            gate_milli: 500,
        },
        transforms: vec![
            ProceduralTransform::SeededProbability {
                probability_milli: 1_000,
                seed_offset: 17,
            },
            ProceduralTransform::RatchetAccumulator {
                base: 1,
                increment: 1,
                every_cycles: 32,
                maximum: 4,
            },
        ],
        enabled: true,
    });
    project.performance_origin = Some(project.capture_performance_origin());
    project.performance = vec![
        PerformanceEvent {
            time: time(160, 1),
            action: PerformanceAction::SceneLaunch {
                scene_id: SceneId(2),
                quantization: LaunchQuantization::Bar,
            },
        },
        PerformanceEvent {
            time: time(240, 1),
            action: PerformanceAction::MacroMovement {
                lane_id: ProceduralLaneId(1),
                probability_milli: 0,
            },
        },
        PerformanceEvent {
            time: time(320, 1),
            action: PerformanceAction::SceneLaunch {
                scene_id: SceneId(1),
                quantization: LaunchQuantization::Bar,
            },
        },
    ];
    project.performance_replay_enabled = true;
    project.validate().unwrap();

    let end = time(480, 1);
    let first = render_take(&project, MusicalTime::ZERO, end).unwrap();
    let replay = render_take(&project, MusicalTime::ZERO, end).unwrap();
    assert_eq!(first, replay);
    assert!(first.iter().any(|event| {
        event.kind == MessageKind::NoteOn && event.data1 == 42 && event.time < time(160, 1)
    }));
    assert!(first.iter().any(|event| {
        event.kind == MessageKind::NoteOn
            && event.data1 == 72
            && event.time >= time(160, 1)
            && event.time < time(320, 1)
    }));
    assert!(first.iter().any(|event| {
        event.kind == MessageKind::NoteOn && event.data1 == 60 && event.time >= time(320, 1)
    }));
    assert!(!first.iter().any(|event| {
        event.kind == MessageKind::NoteOn && event.data1 == 42 && event.time >= time(320, 1)
    }));
    assert_eq!(
        first
            .iter()
            .filter(|event| event.kind == MessageKind::NoteOn)
            .count(),
        first
            .iter()
            .filter(|event| event.kind == MessageKind::NoteOff)
            .count()
    );

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("four-minute-take.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(
        render_take(&reopened, MusicalTime::ZERO, end).unwrap(),
        first
    );

    let frozen = freeze_performance_take(&reopened, MusicalTime::ZERO, end).unwrap();
    assert!(frozen.performance.is_empty());
    assert!(frozen.performance_origin.is_none());
    assert!(!frozen.performance_replay_enabled);
    assert!(frozen.scenes.is_empty());
    assert!(frozen.procedural_lanes.is_empty());
    assert!(frozen.pattern_transforms.is_empty());
    assert!(
        frozen
            .tracks
            .iter()
            .flat_map(|track| &track.patterns)
            .all(|pattern| {
                pattern.events.iter().all(|event| {
            matches!(event, Event::Note(note) if note.provenance == Provenance::Frozen)
        })
            })
    );
    let frozen_events = render_take(&frozen, MusicalTime::ZERO, end).unwrap();
    let signature = |events: &[RenderedEvent]| {
        events
            .iter()
            .map(|event| {
                (
                    event.time,
                    event.timing_offset_micros,
                    event.track_index,
                    event.kind,
                    event.channel,
                    event.data1,
                    event.data2,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(signature(&frozen_events), signature(&first));
}

#[test]
fn control_changes_render_transform_freeze_and_reopen_without_note_semantics() {
    let mut project = fixture();
    project.tracks[0].route.channel_override = Some(5);
    project.tracks[0].route.latency_micros = 200;
    project.tracks[0].patterns[0]
        .events
        .push(Event::ControlChange(ControlChangeEvent {
            id: EventId(2),
            start: time(1, 4),
            controller: 74,
            value: 88,
            channel: 2,
            timing_offset_micros: -50,
            provenance: Provenance::Authored,
        }));
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(1, PatternTransformKind::Transpose { semitones: 12 })],
    });
    project.validate().unwrap();

    let end = time(1, 1);
    let rendered = render_take(&project, MusicalTime::ZERO, end).unwrap();
    let control = rendered
        .iter()
        .find(|event| event.kind == MessageKind::ControlChange)
        .unwrap();
    assert_eq!(control.time, time(1, 4));
    assert_eq!(control.timing_offset_micros, 150);
    assert_eq!(control.channel, 5);
    assert_eq!((control.data1, control.data2), (74, 88));
    assert!(
        rendered
            .iter()
            .any(|event| event.kind == MessageKind::NoteOn && event.data1 == 72)
    );

    let frozen = freeze_performance_take(&project, MusicalTime::ZERO, end).unwrap();
    let frozen_control = frozen.tracks[0].patterns[0]
        .events
        .iter()
        .find_map(|event| match event {
            Event::ControlChange(control) => Some(control),
            Event::Note(_)
            | Event::PitchBend(_)
            | Event::ChannelPressure(_)
            | Event::PolyPressure(_)
            | Event::ProgramChange(_) => None,
        })
        .unwrap();
    assert_eq!(frozen_control.controller, 74);
    assert_eq!(frozen_control.value, 88);
    assert_eq!(frozen_control.channel, 5);
    assert_eq!(frozen_control.provenance, Provenance::Frozen);

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("control-change.liminal.json");
    save_project(&path, &frozen).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, frozen);
    let replayed = render_take(&reopened, MusicalTime::ZERO, end).unwrap();
    let signature = |events: &[RenderedEvent]| {
        events
            .iter()
            .map(|event| {
                (
                    event.time,
                    event.timing_offset_micros,
                    event.track_index,
                    event.kind,
                    event.channel,
                    event.data1,
                    event.data2,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(signature(&replayed), signature(&rendered));
}

#[test]
fn all_channel_expression_events_render_transform_freeze_and_reopen_losslessly() {
    let mut project = fixture();
    project.tracks[0].route.channel_override = Some(5);
    project.tracks[0].route.latency_micros = 200;
    project.tracks[0].patterns[0].events.extend([
        Event::ControlChange(ControlChangeEvent {
            id: EventId(20),
            start: time(1, 8),
            controller: 74,
            value: 88,
            channel: 1,
            timing_offset_micros: -50,
            provenance: Provenance::Authored,
        }),
        Event::PitchBend(PitchBendEvent {
            id: EventId(21),
            start: time(1, 4),
            value: 12_345,
            channel: 2,
            timing_offset_micros: -50,
            provenance: Provenance::Authored,
        }),
        Event::ChannelPressure(ChannelPressureEvent {
            id: EventId(22),
            start: time(3, 8),
            pressure: 87,
            channel: 3,
            timing_offset_micros: -50,
            provenance: Provenance::Authored,
        }),
        Event::PolyPressure(PolyPressureEvent {
            id: EventId(23),
            start: time(1, 2),
            pitch: 66,
            pressure: 92,
            channel: 4,
            timing_offset_micros: -50,
            provenance: Provenance::Authored,
        }),
        Event::ProgramChange(ProgramChangeEvent {
            id: EventId(24),
            start: time(5, 8),
            program: 41,
            channel: 6,
            timing_offset_micros: -50,
            provenance: Provenance::Authored,
        }),
    ]);
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node(1, PatternTransformKind::Transpose { semitones: 12 })],
    });
    project.validate().unwrap();

    let end = time(1, 1);
    let rendered = render_take(&project, MusicalTime::ZERO, end).unwrap();
    let expression_signature = rendered
        .iter()
        .filter(|event| !matches!(event.kind, MessageKind::NoteOn | MessageKind::NoteOff))
        .map(|event| {
            (
                event.time,
                event.kind,
                event.channel,
                event.data1,
                event.data2,
                event.timing_offset_micros,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        expression_signature,
        vec![
            (time(1, 8), MessageKind::ControlChange, 5, 74, 88, 150),
            (
                time(1, 4),
                MessageKind::PitchBend,
                5,
                (12_345 & 0x7f) as u8,
                (12_345 >> 7) as u8,
                150,
            ),
            (time(3, 8), MessageKind::ChannelPressure, 5, 87, 0, 150),
            (time(1, 2), MessageKind::PolyPressure, 5, 66, 92, 150),
            (time(5, 8), MessageKind::ProgramChange, 5, 41, 0, 150),
        ]
    );
    assert!(
        rendered
            .iter()
            .any(|event| event.kind == MessageKind::NoteOn && event.data1 == 72)
    );

    let frozen = freeze_performance_take(&project, MusicalTime::ZERO, end).unwrap();
    let frozen_expressions = frozen.tracks[0].patterns[0]
        .events
        .iter()
        .filter(|event| !matches!(event, Event::Note(_)))
        .collect::<Vec<_>>();
    assert_eq!(frozen_expressions.len(), 5);
    assert!(frozen_expressions.iter().all(|event| match event {
        Event::Note(_) => false,
        Event::ControlChange(event) => event.provenance == Provenance::Frozen,
        Event::PitchBend(event) => {
            event.value == 12_345 && event.provenance == Provenance::Frozen
        }
        Event::ChannelPressure(event) => {
            event.pressure == 87 && event.provenance == Provenance::Frozen
        }
        Event::PolyPressure(event) => {
            event.pitch == 66 && event.pressure == 92 && event.provenance == Provenance::Frozen
        }
        Event::ProgramChange(event) => {
            event.program == 41 && event.provenance == Provenance::Frozen
        }
    }));

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("channel-expression.liminal.json");
    save_project(&path, &frozen).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, frozen);
    let replayed = render_take(&reopened, MusicalTime::ZERO, end).unwrap();
    let signature = |events: &[RenderedEvent]| {
        events
            .iter()
            .map(|event| {
                (
                    event.time,
                    event.timing_offset_micros,
                    event.track_index,
                    event.kind,
                    event.channel,
                    event.data1,
                    event.data2,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(signature(&replayed), signature(&rendered));
}

#[test]
fn stateful_density_evolution_replays_freezes_and_reopens_for_256_bars() {
    let mut project = fixture();
    project.tracks[0].patterns[0].length = time(4, 1);
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(7),
        name: "Remembered density".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        generator: ProceduralGenerator::Euclidean {
            pulses: 2,
            steps: 8,
            rotation: 0,
            pitch: 42,
            velocity: 90,
            channel: 9,
            gate_milli: 500,
        },
        transforms: Vec::new(),
        enabled: true,
    });
    let evolution = EvolutionLane {
        id: EvolutionLaneId(1),
        name: "Rise and recover".into(),
        procedural_lane_id: ProceduralLaneId(7),
        target: EvolutionTarget::PulseCount,
        initial_value: 2,
        minimum: 1,
        maximum: 8,
        history_capacity: 16,
        phase_offset_cycles: 0,
        operators: vec![
            EvolutionOperator::Accumulate {
                amount: 1,
                every_cycles: 1,
            },
            EvolutionOperator::SparseRecovery {
                threshold: 6,
                consecutive_cycles: 2,
                recovery_value: 1,
                recovery_cycles: 2,
            },
        ],
        enabled: true,
    };
    project.evolution_lanes.push(evolution.clone());
    project.validate().unwrap();
    let end = time(4 * 256, 1);

    let first = render_take(&project, MusicalTime::ZERO, end).unwrap();
    let second = render_take(&project, MusicalTime::ZERO, end).unwrap();
    assert_eq!(first, second);
    for cycle in 0..256_u64 {
        let cycle_start = time(i64::try_from(cycle * 4).unwrap(), 1);
        let cycle_end = cycle_start.checked_add(time(4, 1)).unwrap();
        let note_ons = first
            .iter()
            .filter(|event| {
                event.kind == MessageKind::NoteOn
                    && event.data1 == 42
                    && event.time >= cycle_start
                    && event.time < cycle_end
            })
            .count();
        assert_eq!(
            note_ons,
            usize::try_from(liminal_evolution::evaluate_at(7, &evolution, cycle).value).unwrap()
        );
    }

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("evolution-256-bars.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(
        render_take(&reopened, MusicalTime::ZERO, end).unwrap(),
        first
    );

    let frozen = freeze_performance_take(&reopened, MusicalTime::ZERO, end).unwrap();
    assert!(frozen.procedural_lanes.is_empty());
    assert!(frozen.evolution_lanes.is_empty());
    let frozen_events = render_take(&frozen, MusicalTime::ZERO, end).unwrap();
    let signature = |events: &[RenderedEvent]| {
        events
            .iter()
            .map(|event| {
                (
                    event.time,
                    event.timing_offset_micros,
                    event.track_index,
                    event.kind,
                    event.channel,
                    event.data1,
                    event.data2,
                )
            })
            .collect::<Vec<_>>()
    };
    let frozen_signature = signature(&frozen_events);
    let first_signature = signature(&first);
    assert_eq!(frozen_signature.len(), first_signature.len());
    for (index, (frozen_event, original_event)) in
        frozen_signature.iter().zip(&first_signature).enumerate()
    {
        assert_eq!(
            frozen_event, original_event,
            "frozen evolution stream diverged at event {index}"
        );
    }
}

#[test]
fn weighted_urn_evolution_renders_reopens_and_freezes_the_same_density_per_cycle() {
    let mut project = fixture();
    project.tracks[0].patterns[0].length = time(4, 1);
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(8),
        name: "Fatiguing density".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        generator: ProceduralGenerator::Euclidean {
            pulses: 1,
            steps: 8,
            rotation: 0,
            pitch: 46,
            velocity: 84,
            channel: 9,
            gate_milli: 450,
        },
        transforms: Vec::new(),
        enabled: true,
    });
    let evolution = EvolutionLane {
        id: EvolutionLaneId(8),
        name: "Weighted density urn".into(),
        procedural_lane_id: ProceduralLaneId(8),
        target: EvolutionTarget::PulseCount,
        initial_value: 1,
        minimum: 1,
        maximum: 8,
        history_capacity: 12,
        phase_offset_cycles: 0,
        operators: vec![EvolutionOperator::WeightedUrn {
            values: vec![1, 3, 6],
            weights: vec![8, 3, 1],
            fatigue_milli: 850,
            recovery_milli: 125,
            seed_offset: 41,
        }],
        enabled: true,
    };
    project.evolution_lanes.push(evolution.clone());
    project.validate().unwrap();
    let end = time(4 * 64, 1);
    let first = render_take(&project, MusicalTime::ZERO, end).unwrap();
    assert_eq!(
        render_take(&project, MusicalTime::ZERO, end).unwrap(),
        first
    );

    for cycle in 0..64_u64 {
        let cycle_start = time(i64::try_from(cycle * 4).unwrap(), 1);
        let cycle_end = cycle_start.checked_add(time(4, 1)).unwrap();
        let note_ons = first
            .iter()
            .filter(|event| {
                event.kind == MessageKind::NoteOn
                    && event.data1 == 46
                    && event.time >= cycle_start
                    && event.time < cycle_end
            })
            .count();
        assert_eq!(
            note_ons,
            usize::try_from(liminal_evolution::evaluate_at(7, &evolution, cycle).value).unwrap()
        );
    }

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("weighted-urn-evolution.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(
        render_take(&reopened, MusicalTime::ZERO, end).unwrap(),
        first
    );

    let frozen = freeze_performance_take(&reopened, MusicalTime::ZERO, end).unwrap();
    let frozen_events = render_take(&frozen, MusicalTime::ZERO, end).unwrap();
    let signature = |events: &[RenderedEvent]| {
        events
            .iter()
            .map(|event| {
                (
                    event.time,
                    event.timing_offset_micros,
                    event.track_index,
                    event.kind,
                    event.channel,
                    event.data1,
                    event.data2,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(signature(&frozen_events), signature(&first));
}

#[test]
fn directed_trajectory_renders_reopens_and_freezes_with_exact_cycle_density() {
    let mut project = fixture();
    project.tracks[0].patterns[0].length = time(4, 1);
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(29),
        name: "Oscillating density".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        generator: ProceduralGenerator::Euclidean {
            pulses: 2,
            steps: 8,
            rotation: 0,
            pitch: 47,
            velocity: 82,
            channel: 9,
            gate_milli: 500,
        },
        transforms: Vec::new(),
        enabled: true,
    });
    let evolution = EvolutionLane {
        id: EvolutionLaneId(29),
        name: "Bounded oscillation".into(),
        procedural_lane_id: ProceduralLaneId(29),
        target: EvolutionTarget::PulseCount,
        initial_value: 2,
        minimum: 0,
        maximum: 8,
        history_capacity: 8,
        phase_offset_cycles: 0,
        operators: vec![EvolutionOperator::Oscillate {
            lower: 2,
            upper: 8,
            amount: 3,
            every_cycles: 1,
        }],
        enabled: true,
    };
    project.evolution_lanes.push(evolution.clone());
    project.validate().unwrap();

    let end = time(4 * 16, 1);
    let rendered = render_take(&project, MusicalTime::ZERO, end).unwrap();
    for cycle in 0..16_u64 {
        let cycle_start = time(i64::try_from(cycle * 4).unwrap(), 1);
        let cycle_end = cycle_start.checked_add(time(4, 1)).unwrap();
        let note_ons = rendered
            .iter()
            .filter(|event| {
                event.kind == MessageKind::NoteOn
                    && event.data1 == 47
                    && event.time >= cycle_start
                    && event.time < cycle_end
            })
            .count();
        assert_eq!(
            note_ons,
            usize::try_from(liminal_evolution::evaluate_at(7, &evolution, cycle).value).unwrap()
        );
    }

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("trajectory-evolution.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(
        render_take(&reopened, MusicalTime::ZERO, end).unwrap(),
        rendered
    );

    let frozen = freeze_performance_take(&reopened, MusicalTime::ZERO, end).unwrap();
    let frozen_events = render_take(&frozen, MusicalTime::ZERO, end).unwrap();
    let signature = |events: &[RenderedEvent]| {
        events
            .iter()
            .map(|event| {
                (
                    event.time,
                    event.timing_offset_micros,
                    event.track_index,
                    event.kind,
                    event.channel,
                    event.data1,
                    event.data2,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(signature(&frozen_events), signature(&rendered));
}

fn microtonal_chord_fixture(member_channels: u8) -> Project {
    let mut project = fixture();
    project.tracks[0].route.tuning_output = liminal_core::TuningOutputMode::MpeLower {
        member_channels,
        bend_range_semitones: 2,
    };
    for (index, microcents) in [150_000_000, 250_000_000, 350_000_000, 450_000_000]
        .into_iter()
        .enumerate()
    {
        project.tuning.scale.pitches[index].microcents = microcents;
    }
    project.tracks[0].patterns[0].length = time(4, 1);
    project.tracks[0].patterns[0].events = (0..4)
        .map(|index| {
            Event::Note(NoteEvent {
                id: EventId(100 + index),
                start: MusicalTime::ZERO,
                duration: time(1, 1),
                pitch: 61 + index as u8,
                velocity: 100,
                release_velocity: Some(32),
                channel: 0,
                timing_offset_micros: 0,
                provenance: Provenance::Authored,
            })
        })
        .collect();
    project.validate().unwrap();
    project
}

#[test]
fn performance_replay_resets_scene_evolution_at_the_exact_launch_cycle() {
    let mut project = fixture();
    project.loop_end = time(6, 1);
    project.tracks[0].patterns[0].length = time(1, 1);
    project.tracks[0].patterns[0].events.clear();
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(1),
        name: "Four-step lane".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        generator: ProceduralGenerator::Euclidean {
            pulses: 1,
            steps: 4,
            rotation: 0,
            pitch: 42,
            velocity: 90,
            channel: 9,
            gate_milli: 500,
        },
        transforms: Vec::new(),
        enabled: true,
    });
    project.evolution_lanes.push(EvolutionLane {
        id: EvolutionLaneId(1),
        name: "Growing density".into(),
        procedural_lane_id: ProceduralLaneId(1),
        target: EvolutionTarget::PulseCount,
        initial_value: 1,
        minimum: 1,
        maximum: 4,
        history_capacity: 8,
        phase_offset_cycles: 0,
        operators: vec![EvolutionOperator::Accumulate {
            amount: 1,
            every_cycles: 1,
        }],
        enabled: true,
    });
    project.scenes.push(Scene {
        id: SceneId(1),
        name: "Restart density".into(),
        evolution_policy: liminal_core::EvolutionStatePolicy::Reset,
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(1),
        }],
    });
    project.performance_origin = Some(project.capture_performance_origin());
    project.performance_replay_enabled = true;
    project.performance.push(PerformanceEvent {
        time: time(4, 1),
        action: PerformanceAction::SceneLaunch {
            scene_id: SceneId(1),
            quantization: LaunchQuantization::CommonPatternBoundary,
        },
    });
    project.validate().unwrap();

    let events = render_take(&project, MusicalTime::ZERO, time(6, 1)).unwrap();
    let note_ons_in_cycle = |start: MusicalTime, end: MusicalTime| {
        events
            .iter()
            .filter(|event| {
                event.kind == MessageKind::NoteOn && event.time >= start && event.time < end
            })
            .count()
    };
    assert_eq!(note_ons_in_cycle(time(4, 1), time(5, 1)), 1);
    assert_eq!(note_ons_in_cycle(time(5, 1), time(6, 1)), 2);
}
#[test]
fn microtonal_mpe_chord_allocates_stable_channels_and_reports_every_pitch() {
    let project = microtonal_chord_fixture(4);
    let events = render(&project, MusicalTime::ZERO, time(2, 1)).unwrap();
    let note_ons = events
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOn)
        .collect::<Vec<_>>();
    let note_offs = events
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOff)
        .collect::<Vec<_>>();
    assert_eq!(
        note_ons
            .iter()
            .map(|event| event.channel)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    assert_eq!(
        note_offs
            .iter()
            .map(|event| event.channel)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    assert!(note_ons.iter().all(|event| {
        event.target_frequency_microhertz.is_some() && event.tuning_error_microcents == Some(0)
    }));
    for note in note_ons {
        let bend_index = events
            .iter()
            .position(|event| {
                event.time == note.time
                    && event.voice_id == note.voice_id
                    && event.kind == MessageKind::PitchBend
            })
            .unwrap();
        let note_index = events
            .iter()
            .position(|event| std::ptr::eq(event, note))
            .unwrap();
        assert!(bend_index < note_index);
    }
}

#[test]
fn tuning_state_preserves_note_off_channel_across_scheduler_windows() {
    let project = microtonal_chord_fixture(4);
    let mut state = TuningRenderState::default();
    let first =
        render_with_tuning_state(&project, MusicalTime::ZERO, time(1, 2), &mut state).unwrap();
    let second = render_with_tuning_state(&project, time(1, 2), time(3, 2), &mut state).unwrap();
    let on_channels = first
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOn)
        .map(|event| (event.voice_id, event.channel))
        .collect::<BTreeMap<_, _>>();
    let off_channels = second
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOff)
        .map(|event| (event.voice_id, event.channel))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(off_channels, on_channels);
}

#[test]
fn mpe_capacity_failure_is_explicit_instead_of_stealing_an_active_channel() {
    let project = microtonal_chord_fixture(3);
    let error = render(&project, MusicalTime::ZERO, time(2, 1)).unwrap_err();
    assert!(
        matches!(error, EngineError::Tuning(message) if message.contains("all 3 tuning channels are active"))
    );
}
#[test]
fn performance_track_mutes_replay_with_exact_note_closure() {
    let mut project = fixture();
    project.performance_origin = Some(project.capture_performance_origin());
    project.performance_replay_enabled = true;
    project.performance = vec![
        PerformanceEvent {
            time: time(1, 1),
            action: PerformanceAction::TrackMute {
                track_id: TrackId(1),
                muted: true,
            },
        },
        PerformanceEvent {
            time: time(3, 1),
            action: PerformanceAction::TrackMute {
                track_id: TrackId(1),
                muted: false,
            },
        },
    ];
    project.validate().unwrap();

    let rendered = render_take(&project, MusicalTime::ZERO, time(4, 1)).unwrap();
    let note_ons = rendered
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOn)
        .map(|event| event.time)
        .collect::<Vec<_>>();
    assert_eq!(note_ons, vec![time(3, 4), time(15, 4)]);
    assert!(
        rendered
            .iter()
            .any(|event| { event.kind == MessageKind::NoteOff && event.time == time(1, 1) })
    );
    assert!(!rendered.iter().any(|event| {
        event.kind == MessageKind::NoteOn && event.time >= time(1, 1) && event.time < time(3, 1)
    }));
}
#[test]
fn shuffled_bag_parameter_is_random_access_complete_and_never_repeats_on_eligible_cycles() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            condition: TransformCondition::Every {
                period: 7,
                offset: 6,
            },
            secondary_parameter: Some(IntegerParameterPattern::ShuffledBag {
                values: vec![0, 1, 2, 3],
                seed_offset: 91,
            }),
            ..node(501, PatternTransformKind::Fragment { parts: 4, index: 0 })
        }],
    };
    let evaluate = |project_seed| {
        (0..224_i64)
            .filter(|cycle| cycle % 7 == 6)
            .map(|cycle| {
                evaluate_pattern_transforms(project_seed, &pattern, Some(&graph), cycle)
                    .unwrap()
                    .traces[0]
                    .resolved_secondary_parameter
                    .unwrap()
            })
            .collect::<Vec<_>>()
    };

    let first = evaluate(44);
    assert_eq!(first, evaluate(44));
    assert_ne!(first, evaluate(45));
    assert!(first.windows(2).all(|pair| pair[0] != pair[1]));
    assert!(first.chunks_exact(4).all(|bag| {
        bag.iter().copied().collect::<BTreeSet<_>>() == BTreeSet::from([0, 1, 2, 3])
    }));

    let random_access = evaluate_pattern_transforms(44, &pattern, Some(&graph), 111)
        .unwrap()
        .traces[0]
        .resolved_secondary_parameter
        .unwrap();
    assert_eq!(random_access, first[15]);
}

#[test]
fn maximum_leap_constraint_preserves_quantized_pitch_classes_and_is_explained() {
    let mut pattern = four_event_pattern();
    for (event, pitch) in pattern.events.iter_mut().zip([60_u8, 83, 50, 79]) {
        let Event::Note(note) = event else {
            unreachable!("note-only fixture")
        };
        note.pitch = pitch;
    }
    let dorian_mask = 1_709;
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            node(
                601,
                PatternTransformKind::ScaleQuantize {
                    root: 2,
                    pitch_class_mask: dorian_mask,
                },
            ),
            node(
                602,
                PatternTransformKind::LimitLeap {
                    maximum_semitones: 9,
                },
            ),
        ],
    };

    let first = evaluate_pattern_transforms(73, &pattern, Some(&graph), 0).unwrap();
    let replay = evaluate_pattern_transforms(73, &pattern, Some(&graph), 0).unwrap();
    assert_eq!(first, replay);
    assert!(
        first
            .notes
            .windows(2)
            .all(|notes| notes[0].pitch.abs_diff(notes[1].pitch) <= 9)
    );
    assert!(first.notes.iter().all(|note| {
        let degree = (note.pitch + 12 - 2) % 12;
        dorian_mask & (1 << degree) != 0
    }));
    assert!(first.explanations.iter().skip(1).all(|explanation| {
        explanation
            .steps
            .iter()
            .any(|step| step.kind == "limit_leap" && step.changes.contains(&"pitch"))
    }));
}
#[test]
fn phrase_density_uses_stable_event_ranks_for_a_monotonic_bounded_rise() {
    let pattern = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            parameter: Some(IntegerParameterPattern::LinearRamp {
                start: 0,
                end: 1_000,
                cycles: 3,
                looped: true,
            }),
            ..node(
                701,
                PatternTransformKind::PhraseDensity {
                    probability_milli: 0,
                    phrase_cycles: 4,
                    seed_offset: 17,
                },
            )
        }],
    };
    let evaluations = (0..4)
        .map(|cycle| evaluate_pattern_transforms(88, &pattern, Some(&graph), cycle).unwrap())
        .collect::<Vec<_>>();
    let counts = evaluations
        .iter()
        .map(|evaluation| evaluation.notes.len())
        .collect::<Vec<_>>();

    assert!(counts.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(counts[0], 0);
    assert_eq!(counts[3], 4);
    for pair in evaluations.windows(2) {
        let before = pair[0]
            .notes
            .iter()
            .map(|note| note.id)
            .collect::<BTreeSet<_>>();
        let after = pair[1]
            .notes
            .iter()
            .map(|note| note.id)
            .collect::<BTreeSet<_>>();
        assert!(before.is_subset(&after));
    }
    assert_eq!(
        evaluate_pattern_transforms(88, &pattern, Some(&graph), 3).unwrap(),
        evaluations[3]
    );
}

#[test]
fn controlled_evolution_scenario_replays_explains_and_freezes_all_constraints() {
    let mut project = fixture();
    project.root_seed = 0x5ce7;
    project.tracks[0].patterns[0] = four_event_pattern();
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                condition: TransformCondition::Every {
                    period: 4,
                    offset: 3,
                },
                ..node(711, PatternTransformKind::Transpose { semitones: 7 })
            },
            TransformNode {
                condition: TransformCondition::Every {
                    period: 7,
                    offset: 6,
                },
                secondary_parameter: Some(IntegerParameterPattern::ShuffledBag {
                    values: vec![0, 1],
                    seed_offset: 29,
                }),
                ..node(712, PatternTransformKind::Fragment { parts: 2, index: 0 })
            },
            TransformNode {
                parameter: Some(IntegerParameterPattern::LinearRamp {
                    start: 250,
                    end: 1_000,
                    cycles: 7,
                    looped: true,
                }),
                ..node(
                    713,
                    PatternTransformKind::PhraseDensity {
                        probability_milli: 250,
                        phrase_cycles: 8,
                        seed_offset: 31,
                    },
                )
            },
            TransformNode {
                condition: TransformCondition::Every {
                    period: 9,
                    offset: 8,
                },
                ..node(
                    714,
                    PatternTransformKind::SeededThin {
                        probability_milli: 0,
                        seed_offset: 37,
                    },
                )
            },
            node(
                715,
                PatternTransformKind::ScaleQuantize {
                    root: 2,
                    pitch_class_mask: 1_709,
                },
            ),
            node(
                716,
                PatternTransformKind::LimitLeap {
                    maximum_semitones: 9,
                },
            ),
        ],
    };
    project.pattern_transforms.push(graph.clone());
    project.validate().unwrap();

    let evaluate = || {
        (0..64_i64)
            .map(|cycle| {
                evaluate_pattern_transforms(
                    project.root_seed,
                    &project.tracks[0].patterns[0],
                    Some(&graph),
                    cycle,
                )
                .unwrap()
            })
            .collect::<Vec<_>>()
    };
    let first = evaluate();
    assert_eq!(first, evaluate());
    assert!(
        first.iter().enumerate().all(|(cycle, evaluation)| {
            evaluation.traces[0].condition_matched == (cycle % 4 == 3)
        })
    );
    let fragment_choices = first
        .iter()
        .enumerate()
        .filter(|(cycle, _)| cycle % 7 == 6)
        .map(|(_, evaluation)| evaluation.traces[1].resolved_secondary_parameter.unwrap())
        .collect::<Vec<_>>();
    assert!(fragment_choices.windows(2).all(|pair| pair[0] != pair[1]));
    let density_values = first[..8]
        .iter()
        .map(|evaluation| evaluation.traces[2].resolved_parameter.unwrap())
        .collect::<Vec<_>>();
    assert!(density_values.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!((density_values[0], density_values[7]), (250, 1_000));
    assert!(
        [8_usize, 17, 26, 35, 44, 53, 62]
            .iter()
            .all(|cycle| first[*cycle].notes.is_empty())
    );
    assert!(first.iter().all(|evaluation| {
        evaluation.notes.iter().all(|note| {
            let degree = (note.pitch + 12 - 2) % 12;
            1_709 & (1 << degree) != 0
        }) && evaluation
            .notes
            .windows(2)
            .all(|notes| notes[0].pitch.abs_diff(notes[1].pitch) <= 9)
    }));
    assert!(first.iter().any(|evaluation| {
        evaluation.notes.len() == 4
            && evaluation
                .explanations
                .iter()
                .all(|explanation| !explanation.steps.is_empty())
    }));

    let cycle = 7;
    let mut expected = first[usize::try_from(cycle).unwrap()].notes.clone();
    for note in &mut expected {
        note.provenance = Provenance::Frozen;
    }
    let frozen_count = freeze_pattern_cycle(&mut project, TrackId(1), cycle).unwrap();
    assert_eq!(frozen_count, expected.len());
    assert!(project.pattern_transforms.is_empty());
    let frozen_notes = project.tracks[0].patterns[0]
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Note(note) => Some(note.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(frozen_notes, expected);

    let directory = tempfile::tempdir().unwrap();
    let path = directory
        .path()
        .join("controlled-evolution-frozen.liminal.json");
    save_project(&path, &project).unwrap();
    assert_eq!(load_project(&path).unwrap(), project);
}

#[test]
fn pulse_script_weighted_choice_uses_the_shared_render_freeze_and_persistence_path() {
    let mut project = fixture();
    let source = r#"
        seed |> transpose(semitones=7)
             |> ratchet(count=choose([2, 3], weights=[8, 2], seed=17), gate=700)
                when cycle % 4 == 3;
    "#;
    let compiled = liminal_script::compile(source, 500).unwrap();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: compiled.nodes,
    });
    project.validate().unwrap();
    let graph = &project.pattern_transforms[0];
    let pattern = &project.tracks[0].patterns[0];
    let choices = (0..128_i64)
        .filter_map(|cycle| {
            let first = evaluate_pattern_transforms(project.root_seed, pattern, Some(graph), cycle)
                .unwrap();
            let second =
                evaluate_pattern_transforms(project.root_seed, pattern, Some(graph), cycle)
                    .unwrap();
            assert_eq!(first, second);
            first.traces[1]
                .condition_matched
                .then_some(first.traces[1].resolved_parameter.unwrap())
        })
        .collect::<Vec<_>>();
    assert!(choices.iter().all(|choice| [2, 3].contains(choice)));
    assert!(choices.contains(&2));
    assert!(choices.contains(&3));

    let end = time(64, 1);
    let rendered = render_take(&project, MusicalTime::ZERO, end).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory
        .path()
        .join("pulse-script-weighted-choice.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(
        render_take(&reopened, MusicalTime::ZERO, end).unwrap(),
        rendered
    );

    let frozen = freeze_performance_take(&reopened, MusicalTime::ZERO, end).unwrap();
    let frozen_events = render_take(&frozen, MusicalTime::ZERO, end).unwrap();
    let signature = |events: &[RenderedEvent]| {
        events
            .iter()
            .map(|event| {
                (
                    event.time,
                    event.timing_offset_micros,
                    event.track_index,
                    event.kind,
                    event.channel,
                    event.data1,
                    event.data2,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(signature(&frozen_events), signature(&rendered));
}

fn engine_harmony_fixture() -> HarmonyLane {
    let transitions = [
        (1, 2, 7),
        (1, 3, 3),
        (2, 1, 4),
        (2, 3, 6),
        (3, 1, 8),
        (3, 2, 2),
    ]
    .into_iter()
    .map(|(from, to, weight)| HarmonyTransition {
        from: HarmonyChordId(from),
        to: HarmonyChordId(to),
        weight,
        minimum_tension_milli: 0,
        maximum_tension_milli: 1_000,
    })
    .collect();
    HarmonyLane {
        id: HarmonyLaneId(41),
        name: "Glass field".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        initial_chord: HarmonyChordId(1),
        chords: vec![
            HarmonyChord {
                id: HarmonyChordId(1),
                symbol: "Cmaj7".into(),
                root_pitch_class: 0,
                pitch_class_mask: 2_193,
                bass_pitch_class: None,
                tension_milli: 150,
            },
            HarmonyChord {
                id: HarmonyChordId(2),
                symbol: "Fmaj7/A".into(),
                root_pitch_class: 5,
                pitch_class_mask: 561,
                bass_pitch_class: Some(9),
                tension_milli: 350,
            },
            HarmonyChord {
                id: HarmonyChordId(3),
                symbol: "G7".into(),
                root_pitch_class: 7,
                pitch_class_mask: 2_212,
                bass_pitch_class: None,
                tension_milli: 750,
            },
        ],
        transitions,
        steps_per_cycle: 3,
        tension_curve: vec![150, 750, 350],
        tension_feedback: liminal_core::HarmonyTensionFeedback::Disabled,
        recent_history_capacity: 6,
        recent_history_penalty: 300,
        seed_offset: 91,
        velocity: 84,
        channel: 2,
        gate_milli: 820,
        lock_to_project_key: true,
        voice_leading: VoiceLeadingSettings::default(),
        enabled: true,
    }
}

fn rendered_signature(
    events: &[RenderedEvent],
) -> Vec<(MusicalTime, i32, usize, MessageKind, u8, u8, u8)> {
    events
        .iter()
        .map(|event| {
            (
                event.time,
                event.timing_offset_micros,
                event.track_index,
                event.kind,
                event.channel,
                event.data1,
                event.data2,
            )
        })
        .collect()
}

#[test]
fn harmony_render_analysis_reopen_and_freeze_share_one_deterministic_path() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.harmony_lanes.push(engine_harmony_fixture());
    project.validate().unwrap();

    let preview = evaluate_harmony_cycle(&project, HarmonyLaneId(41), 2).unwrap();
    assert_eq!(
        preview,
        evaluate_harmony_cycle(&project, HarmonyLaneId(41), 2).unwrap()
    );
    assert_eq!(preview.steps.len(), 3);
    assert!(preview.steps.iter().all(|step| {
        step.pitches.len() == 4
            && !step.candidates.is_empty()
            && step.pitches.windows(2).all(|voices| voices[0] < voices[1])
    }));

    let end = time(4, 1);
    let rendered = render_take(&project, MusicalTime::ZERO, end).unwrap();
    assert_eq!(
        rendered
            .iter()
            .filter(|event| event.kind == MessageKind::NoteOn && event.data2 > 0)
            .count(),
        48
    );
    let report = analyze_track_tension(&project, TrackId(1), 2).unwrap();
    assert_eq!(report.features[0].sample_count, 12);

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("harmony-round-trip.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(
        rendered_signature(&render_take(&reopened, MusicalTime::ZERO, end).unwrap()),
        rendered_signature(&rendered)
    );
    assert_eq!(
        analyze_track_tension(&reopened, TrackId(1), 2).unwrap(),
        report
    );

    let live_cycle = render_take(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
    let mut frozen = project.clone();
    assert_eq!(
        freeze_harmony_lane_cycle(&mut frozen, HarmonyLaneId(41), 0).unwrap(),
        12
    );
    assert!(!frozen.harmony_lanes[0].enabled);
    assert!(frozen.tracks[0].patterns[0].events.iter().all(|event| {
        matches!(event, Event::Note(note) if note.provenance == Provenance::Frozen)
    }));
    let frozen_cycle = render_take(&frozen, MusicalTime::ZERO, time(1, 1)).unwrap();
    assert_eq!(
        rendered_signature(&frozen_cycle),
        rendered_signature(&live_cycle)
    );
}

#[test]
fn harmony_late_window_render_replays_runtime_history_exactly() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.harmony_lanes.push(engine_harmony_fixture());
    project.validate().unwrap();

    let all = render(&project, MusicalTime::ZERO, time(4, 1)).unwrap();
    let expected = all
        .into_iter()
        .filter(|event| event.time >= time(2, 1) && event.time < time(3, 1))
        .collect::<Vec<_>>();
    let window = render(&project, time(2, 1), time(3, 1)).unwrap();
    assert_eq!(rendered_signature(&window), rendered_signature(&expected));
}

#[test]
fn harmony_project_key_lock_keeps_preview_and_rendered_notes_in_scale() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.tension.harmony_root = 2;
    project.tension.harmony_pitch_class_mask = 2_741;
    project.harmony_lanes.push(engine_harmony_fixture());
    project.validate().unwrap();

    let harmony_root = project.tension.harmony_root;
    let harmony_mask = project.tension.harmony_pitch_class_mask;
    let in_project_key = |pitch: u8| {
        let relative = (pitch % 12 + 12 - harmony_root) % 12;
        harmony_mask & (1_u16 << relative) != 0
    };
    let preview = evaluate_harmony_cycle(&project, HarmonyLaneId(41), 0).unwrap();
    assert!(
        preview
            .steps
            .iter()
            .flat_map(|step| &step.pitches)
            .all(|pitch| in_project_key(*pitch))
    );

    let rendered = render_take(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
    assert!(
        rendered
            .iter()
            .filter(|event| { event.kind == MessageKind::NoteOn && event.data2 > 0 })
            .all(|event| in_project_key(event.data1))
    );

    project.harmony_lanes[0].lock_to_project_key = false;
    let unlocked = evaluate_harmony_cycle(&project, HarmonyLaneId(41), 0).unwrap();
    assert!(
        unlocked
            .steps
            .iter()
            .flat_map(|step| &step.pitches)
            .any(|pitch| !in_project_key(*pitch))
    );
}

fn engine_motif_fixture() -> MotifLane {
    let variations = vec![
        MotifVariation {
            id: MotifVariationId(1),
            name: "Statement".into(),
            weight: 8,
            kind: MotifVariationKind::ExactRepeat,
        },
        MotifVariation {
            id: MotifVariationId(2),
            name: "Answer".into(),
            weight: 5,
            kind: MotifVariationKind::Answer {
                transpose: 5,
                invert_contour: true,
            },
        },
        MotifVariation {
            id: MotifVariationId(3),
            name: "Fragment".into(),
            weight: 3,
            kind: MotifVariationKind::Fragment {
                start_attack: 1,
                attack_count: 2,
            },
        },
        MotifVariation {
            id: MotifVariationId(4),
            name: "Ornament".into(),
            weight: 2,
            kind: MotifVariationKind::OrnamentInsertion {
                every_attacks: 2,
                interval: 1,
            },
        },
    ];
    MotifLane {
        id: MotifLaneId(51),
        name: "Recognisable answer".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        anchor_pitch: 62,
        intervals: vec![2, -1, 4],
        rhythm: vec![time(0, 1), time(1, 4), time(1, 2), time(3, 4)],
        durations: vec![time(1, 8)],
        accents: vec![105, 82, 94, 112],
        scale_root: 2,
        scale_pitch_class_mask: 2_741,
        lowest_note: 50,
        highest_note: 86,
        maximum_leap: 12,
        variations,
        minimum_identity_milli: 350,
        recent_history_capacity: 6,
        recent_history_penalty: 220,
        seed_offset: 77,
        channel: 1,
        enabled: true,
    }
}

#[test]
fn motif_render_analysis_reopen_and_freeze_share_one_deterministic_path() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.motif_lanes.push(engine_motif_fixture());
    project.validate().unwrap();

    let preview = evaluate_motif_cycle(&project, MotifLaneId(51), 2).unwrap();
    assert_eq!(
        preview,
        evaluate_motif_cycle(&project, MotifLaneId(51), 2).unwrap()
    );
    assert!(preview.identity_milli >= project.motif_lanes[0].minimum_identity_milli);
    assert!(!preview.candidates.is_empty());
    assert!(preview.attacks.iter().all(|attack| {
        (project.motif_lanes[0].lowest_note..=project.motif_lanes[0].highest_note)
            .contains(&attack.pitch)
    }));

    let end = time(4, 1);
    let rendered = render_take(&project, MusicalTime::ZERO, end).unwrap();
    assert!(
        rendered
            .iter()
            .any(|event| { event.kind == MessageKind::NoteOn && event.data2 > 0 })
    );
    let report = analyze_track_tension(&project, TrackId(1), 2).unwrap();
    assert!(report.features[0].sample_count > 0);

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("motif-round-trip.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(
        rendered_signature(&render_take(&reopened, MusicalTime::ZERO, end).unwrap()),
        rendered_signature(&rendered)
    );
    assert_eq!(
        analyze_track_tension(&reopened, TrackId(1), 2).unwrap(),
        report
    );

    let live_cycle = render_take(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
    let expected_count = live_cycle
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOn && event.data2 > 0)
        .count();
    let mut frozen = project.clone();
    assert_eq!(
        freeze_motif_lane_cycle(&mut frozen, MotifLaneId(51), 0).unwrap(),
        expected_count
    );
    assert!(!frozen.motif_lanes[0].enabled);
    assert!(frozen.tracks[0].patterns[0].events.iter().all(|event| {
        matches!(event, Event::Note(note) if note.provenance == Provenance::Frozen)
    }));
    let frozen_cycle = render_take(&frozen, MusicalTime::ZERO, time(1, 1)).unwrap();
    assert_eq!(
        rendered_signature(&frozen_cycle),
        rendered_signature(&live_cycle)
    );
}

#[test]
fn motif_late_window_render_replays_runtime_history_exactly() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.motif_lanes.push(engine_motif_fixture());
    project.validate().unwrap();

    let all = render(&project, MusicalTime::ZERO, time(4, 1)).unwrap();
    let expected = all
        .into_iter()
        .filter(|event| event.time >= time(2, 1) && event.time < time(3, 1))
        .collect::<Vec<_>>();
    let window = render(&project, time(2, 1), time(3, 1)).unwrap();
    assert_eq!(rendered_signature(&window), rendered_signature(&expected));
}

fn engine_drum_role_fixture() -> DrumRoleLane {
    DrumRoleLane {
        id: DrumRoleLaneId(61),
        name: "Human counter rhythm".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        role: DrumRoleProfile::CounterRhythm,
        pitch: 42,
        channel: 9,
        allowed_subdivisions: vec![8, 12, 16],
        metrical_accents: vec![
            MetricalAccent {
                position: time(0, 1),
                strength_milli: 1_000,
            },
            MetricalAccent {
                position: time(1, 4),
                strength_milli: 250,
            },
            MetricalAccent {
                position: time(1, 2),
                strength_milli: 600,
            },
            MetricalAccent {
                position: time(3, 4),
                strength_milli: 250,
            },
        ],
        allow_tuplets: true,
        minimum_onsets: 3,
        maximum_onsets: 9,
        desired_density_milli: 420,
        syncopation_milli: 780,
        regularity_milli: 360,
        burstiness_milli: 540,
        rest_preference_milli: 180,
        phrase_cycles: 4,
        minimum_velocity: 46,
        maximum_velocity: 104,
        duration: time(1, 16),
        ratchet_maximum: 3,
        seed_offset: 101,
        enabled: true,
    }
}

#[test]
fn drum_role_render_analysis_reopen_and_freeze_share_one_path() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.drum_role_lanes.push(engine_drum_role_fixture());
    project.validate().unwrap();

    let preview = evaluate_drum_role_lane_cycle(&project, DrumRoleLaneId(61), 2).unwrap();
    assert_eq!(
        preview,
        evaluate_drum_role_lane_cycle(&project, DrumRoleLaneId(61), 2).unwrap()
    );
    assert!((3..=9).contains(&preview.actual_onsets));
    assert_eq!(preview.actual_onsets as usize, preview.hits.len());
    assert!(
        preview
            .candidates
            .iter()
            .any(|candidate| !candidate.selected)
    );

    let end = time(4, 1);
    let rendered = render_take(&project, MusicalTime::ZERO, end).unwrap();
    assert!(rendered.iter().any(|event| {
        event.kind == MessageKind::NoteOn && event.data1 == 42 && event.data2 > 0
    }));
    let report = analyze_track_tension(&project, TrackId(1), 2).unwrap();
    assert!(report.features[0].sample_count >= u32::from(preview.actual_onsets));

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("drum-role-round-trip.liminal.json");
    save_project(&path, &project).unwrap();
    let reopened = load_project(&path).unwrap();
    assert_eq!(reopened, project);
    assert_eq!(
        rendered_signature(&render_take(&reopened, MusicalTime::ZERO, end).unwrap()),
        rendered_signature(&rendered)
    );

    let live_cycle = render_take(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
    let expected_count = live_cycle
        .iter()
        .filter(|event| event.kind == MessageKind::NoteOn && event.data2 > 0)
        .count();
    let mut frozen = project.clone();
    assert_eq!(
        freeze_drum_role_lane_cycle(&mut frozen, DrumRoleLaneId(61), 0).unwrap(),
        expected_count
    );
    assert!(!frozen.drum_role_lanes[0].enabled);
    assert!(frozen.tracks[0].patterns[0].events.iter().all(|event| {
        matches!(event, Event::Note(note) if note.provenance == Provenance::Frozen)
    }));
    let frozen_cycle = render_take(&frozen, MusicalTime::ZERO, time(1, 1)).unwrap();
    assert_eq!(
        rendered_signature(&frozen_cycle),
        rendered_signature(&live_cycle)
    );
}

#[test]
fn drum_role_late_window_render_matches_full_render_filter() {
    let mut project = fixture();
    project.tracks[0].patterns[0].events.clear();
    project.drum_role_lanes.push(engine_drum_role_fixture());
    project.validate().unwrap();

    let all = render(&project, MusicalTime::ZERO, time(4, 1)).unwrap();
    let expected = all
        .into_iter()
        .filter(|event| event.time >= time(2, 1) && event.time < time(3, 1))
        .collect::<Vec<_>>();
    let window = render(&project, time(2, 1), time(3, 1)).unwrap();
    assert_eq!(rendered_signature(&window), rendered_signature(&expected));
}

fn relationship_project() -> Project {
    let mut project = fixture();
    let source_pattern = &mut project.tracks[0].patterns[0];
    source_pattern.events = vec![Event::Note(NoteEvent {
        id: EventId(101),
        start: MusicalTime::ZERO,
        duration: time(1, 8),
        pitch: 36,
        velocity: 112,
        release_velocity: None,
        channel: 0,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    })];

    let mut target = project.tracks[0].clone();
    target.id = TrackId(2);
    target.name = "Target".into();
    target.active_pattern = PatternId(2);
    target.patterns[0].id = PatternId(2);
    target.patterns[0].events = vec![Event::Note(NoteEvent {
        id: EventId(102),
        start: time(1, 16),
        duration: time(1, 4),
        pitch: 60,
        velocity: 91,
        release_velocity: None,
        channel: 1,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    })];

    let mut generated = target.clone();
    generated.id = TrackId(3);
    generated.name = "Generated".into();
    generated.active_pattern = PatternId(3);
    generated.patterns[0].id = PatternId(3);
    generated.patterns[0].events.clear();
    project.tracks.extend([target, generated]);
    project
}

fn relationship(
    id: u64,
    target: TrackId,
    kind: CrossTrackRelationshipKind,
) -> CrossTrackRelationship {
    CrossTrackRelationship {
        id: CrossTrackRelationshipId(id),
        name: format!("Relationship {id}"),
        source_track_ids: vec![TrackId(1)],
        target_track_id: target,
        kind,
        seed_offset: 77,
        enabled: true,
    }
}

#[test]
fn cross_track_alignment_and_collision_rules_transform_note_pairs_with_diagnostics() {
    let mut aligned = relationship_project();
    aligned.cross_track_relationships.push(relationship(
        1,
        TrackId(2),
        CrossTrackRelationshipKind::AlignAttacks {
            source_pitches: vec![36],
            maximum_distance: time(1, 8),
            probability_milli: 1_000,
        },
    ));
    let events = render_untuned(&aligned, MusicalTime::ZERO, time(1, 1)).unwrap();
    let target_on = events
        .iter()
        .find(|event| event.track_index == 1 && event.kind == MessageKind::NoteOn)
        .unwrap();
    let target_off = events
        .iter()
        .find(|event| event.track_index == 1 && event.kind == MessageKind::NoteOff)
        .unwrap();
    assert_eq!(target_on.time, MusicalTime::ZERO);
    assert_eq!(target_off.time, time(1, 4));
    let diagnostics =
        evaluate_cross_track_relationships(&aligned, MusicalTime::ZERO, time(1, 1)).unwrap();
    assert_eq!(diagnostics[0].aligned, 1);
    assert_eq!(diagnostics[0].decisions[0].action, "aligned");

    for kind in [
        CrossTrackRelationshipKind::AvoidAttacks {
            source_pitches: vec![36],
            clearance: time(1, 8),
        },
        CrossTrackRelationshipKind::FillGaps {
            source_pitches: vec![36],
            clearance: time(1, 8),
        },
    ] {
        let mut project = relationship_project();
        project
            .cross_track_relationships
            .push(relationship(2, TrackId(2), kind));
        let events = render_untuned(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
        assert!(!events.iter().any(|event| event.track_index == 1));
        let diagnostic =
            evaluate_cross_track_relationships(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
        assert_eq!(diagnostic[0].removed, 1);
    }
}

#[test]
fn cross_track_generation_supports_answers_density_and_near_miss_ghosts() {
    let cases = [
        (
            CrossTrackRelationshipKind::Answer {
                source_pitches: vec![36],
                delay: time(1, 4),
                transpose: 12,
                probability_milli: 1_000,
                maximum_answers: 8,
                channel: 2,
            },
            MessageKind::NoteOn,
            48,
            time(1, 4),
        ),
        (
            CrossTrackRelationshipKind::DensityControl {
                controller: 74,
                minimum: 10,
                maximum: 110,
                reference_attacks: 1,
                sample_step: time(1, 4),
                channel: 2,
            },
            MessageKind::ControlChange,
            74,
            MusicalTime::ZERO,
        ),
        (
            CrossTrackRelationshipKind::NearMissGhosts {
                source_pitches: vec![36],
                offset: time(1, 8),
                pitch: 38,
                velocity: 41,
                duration: time(1, 16),
                probability_milli: 1_000,
                channel: 2,
            },
            MessageKind::NoteOn,
            38,
            time(1, 8),
        ),
    ];
    for (index, (kind, expected_kind, data1, expected_time)) in cases.into_iter().enumerate() {
        let mut project = relationship_project();
        project.cross_track_relationships.push(relationship(
            u64::try_from(index + 10).unwrap(),
            TrackId(3),
            kind,
        ));
        let first = render_untuned(&project, MusicalTime::ZERO, time(2, 1)).unwrap();
        assert_eq!(
            first,
            render_untuned(&project, MusicalTime::ZERO, time(2, 1)).unwrap()
        );
        assert!(first.iter().any(|event| {
            event.track_index == 2
                && event.kind == expected_kind
                && event.data1 == data1
                && event.time == expected_time
        }));
        let diagnostics =
            evaluate_cross_track_relationships(&project, MusicalTime::ZERO, time(1, 1)).unwrap();
        assert!(diagnostics[0].generated > 0);

        let full = render_untuned(&project, MusicalTime::ZERO, time(2, 1)).unwrap();
        let expected_late = full
            .into_iter()
            .filter(|event| event.time >= time(1, 1))
            .collect::<Vec<_>>();
        assert_eq!(
            render_untuned(&project, time(1, 1), time(2, 1)).unwrap(),
            expected_late
        );
    }
}

#[test]
fn harmony_tension_feedback_is_visible_deterministic_and_freezes_exactly() {
    let mut project = fixture();
    let mut target = project.tracks[0].clone();
    target.id = TrackId(2);
    target.name = "Reactive harmony".into();
    target.active_pattern = PatternId(2);
    target.patterns[0].id = PatternId(2);
    target.patterns[0].events.clear();
    project.tracks.push(target);
    project.tension.enabled = true;
    let mut lane = engine_harmony_fixture();
    lane.track_id = TrackId(2);
    lane.pattern_id = PatternId(2);
    lane.tension_feedback = liminal_core::HarmonyTensionFeedback::Track {
        source_track_id: TrackId(1),
        influence_milli: 1_000,
    };
    project.harmony_lanes.push(lane);
    project.validate().unwrap();

    let source_tension = analyze_track_tension(&project, TrackId(1), 0).unwrap();
    let preview = evaluate_harmony_cycle(&project, HarmonyLaneId(41), 0).unwrap();
    assert!(
        preview
            .steps
            .iter()
            .all(|step| { step.desired_tension_milli == source_tension.score_milli })
    );
    assert_eq!(
        preview,
        evaluate_harmony_cycle(&project, HarmonyLaneId(41), 0).unwrap()
    );

    let live = render_untuned(&project, MusicalTime::ZERO, time(1, 1))
        .unwrap()
        .into_iter()
        .filter(|event| event.track_index == 1)
        .collect::<Vec<_>>();
    let mut frozen = project.clone();
    freeze_harmony_lane_cycle(&mut frozen, HarmonyLaneId(41), 0).unwrap();
    let frozen_events = render_untuned(&frozen, MusicalTime::ZERO, time(1, 1))
        .unwrap()
        .into_iter()
        .filter(|event| event.track_index == 1)
        .collect::<Vec<_>>();
    assert_eq!(
        rendered_signature(&live),
        rendered_signature(&frozen_events)
    );

    let full = render_untuned(&project, MusicalTime::ZERO, time(2, 1)).unwrap();
    let expected = full
        .into_iter()
        .filter(|event| event.time >= time(1, 1))
        .collect::<Vec<_>>();
    assert_eq!(
        render_untuned(&project, time(1, 1), time(2, 1)).unwrap(),
        expected
    );
}

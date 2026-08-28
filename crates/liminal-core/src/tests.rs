use super::*;
use liminal_time::MusicalTime;

#[test]
fn seed_derivation_is_stable_and_scope_sensitive() {
    let first = derive_seed(42, &[b"track", b"1"]);
    assert_eq!(first, derive_seed(42, &[b"track", b"1"]));
    assert_ne!(first, derive_seed(42, &[b"track", b"2"]));
    assert_ne!(
        derive_seed(42, &[b"ab", b"c"]),
        derive_seed(42, &[b"a", b"bc"])
    );
}

fn valid_project() -> Project {
    Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "Validation".into(),
        root_seed: 1,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: MusicalTime::new(4, 1).unwrap(),
        tuning: TuningDefinition::default(),
        tracks: vec![Track {
            id: TrackId(1),
            name: "Track".into(),
            muted: false,
            tuning_override: None,
            route: MidiRoute {
                destination: "mock".into(),
                channel_override: None,
                latency_micros: 0,
                tuning_output: TuningOutputMode::default(),
            },
            active_pattern: PatternId(1),
            patterns: vec![Pattern {
                id: PatternId(1),
                name: "Pattern".into(),
                length: MusicalTime::new(4, 1).unwrap(),
                seed: 1,
                events: vec![Event::Note(NoteEvent {
                    id: EventId(1),
                    start: MusicalTime::ZERO,
                    duration: MusicalTime::new(1, 4).unwrap(),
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
        midi_clock_slave: MidiClockSlaveSettings::default(),
        link: LinkSettings::default(),
        tension: Default::default(),
    }
}

#[test]
fn external_clock_rejects_missing_input_and_conflicting_master_sources() {
    let mut project = valid_project();
    project.midi_clock_slave.enabled = true;
    assert_eq!(project.validate(), Err(ValidationError::InvalidClockInput));

    project.midi_clock_slave.input_port = Some("input:Clock:0".into());
    project.send_midi_clock = true;
    assert_eq!(
        project.validate(),
        Err(ValidationError::ConflictingClockSources)
    );

    project.send_midi_clock = false;
    project.link.enabled = true;
    assert_eq!(
        project.validate(),
        Err(ValidationError::ConflictingClockSources)
    );

    project.link.enabled = false;
    project.validate().unwrap();
}
#[test]
fn pattern_transform_graph_validates_targets_ids_and_parameter_bounds() {
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(1),
            enabled: true,
            input: TransformInput::Previous,
            parameter: None,
            condition: TransformCondition::Always,
            secondary_parameter: None,
            kind: PatternTransformKind::VelocityScale { amount_milli: 800 },
        }],
    };
    let mut project = valid_project();
    project.pattern_transforms.push(graph.clone());
    project.validate().unwrap();

    let mut patterned = valid_project();
    let mut patterned_graph = graph.clone();
    patterned_graph.nodes[0].parameter = Some(IntegerParameterPattern::Sequence {
        values: vec![500, 800, 1_200],
        looped: true,
    });
    patterned.pattern_transforms.push(patterned_graph.clone());
    patterned.validate().unwrap();

    let mut invalid_pattern = valid_project();
    patterned_graph.nodes[0].parameter = Some(IntegerParameterPattern::Sequence {
        values: Vec::new(),
        looped: true,
    });
    invalid_pattern
        .pattern_transforms
        .push(patterned_graph.clone());
    assert_eq!(
        invalid_pattern.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_pattern = valid_project();
    patterned_graph.nodes[0].parameter = Some(IntegerParameterPattern::TriangleLfo {
        low: 500,
        high: 1_500,
        period: 4,
        phase: 4,
    });
    invalid_pattern.pattern_transforms.push(patterned_graph);
    assert_eq!(
        invalid_pattern.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_condition = valid_project();
    let mut invalid_graph = graph.clone();
    invalid_graph.nodes[0].condition = TransformCondition::Every {
        period: 0,
        offset: 0,
    };
    invalid_condition.pattern_transforms.push(invalid_graph);
    assert_eq!(
        invalid_condition.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    project.pattern_transforms.push(graph);
    assert_eq!(
        project.validate(),
        Err(ValidationError::DuplicateTransformTarget)
    );

    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(99),
        pattern_id: PatternId(1),
        nodes: Vec::new(),
    });
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidTransformTarget)
    );

    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(1),
            enabled: true,
            input: TransformInput::Previous,
            parameter: None,
            condition: TransformCondition::Always,
            secondary_parameter: None,
            kind: PatternTransformKind::SeededThin {
                probability_milli: 1_001,
                seed_offset: 0,
            },
        }],
    });
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}

#[test]
fn secondary_parameter_patterns_validate_ranges_and_cross_parameter_invariants() {
    let node = TransformNode {
        id: TransformNodeId(1),
        enabled: true,
        input: TransformInput::Previous,
        parameter: Some(IntegerParameterPattern::Sequence {
            values: vec![1, 2, 3],
            looped: true,
        }),
        secondary_parameter: Some(IntegerParameterPattern::Sequence {
            values: vec![1_000, 500],
            looped: true,
        }),
        condition: TransformCondition::Always,
        kind: PatternTransformKind::Ratchet {
            count: 1,
            gate_milli: 1_000,
        },
    };
    let mut valid = valid_project();
    valid.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![node.clone()],
    });
    valid.validate().unwrap();

    let mut invalid_gate = valid.clone();
    invalid_gate.pattern_transforms[0].nodes[0].secondary_parameter =
        Some(IntegerParameterPattern::Sequence {
            values: vec![1_000, 0],
            looped: true,
        });
    assert_eq!(
        invalid_gate.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_fragment = valid_project();
    invalid_fragment
        .pattern_transforms
        .push(PatternTransformGraph {
            track_id: TrackId(1),
            pattern_id: PatternId(1),
            nodes: vec![TransformNode {
                parameter: Some(IntegerParameterPattern::SeededRange {
                    minimum: 2,
                    maximum: 4,
                    seed_offset: 1,
                }),
                secondary_parameter: Some(IntegerParameterPattern::Sequence {
                    values: vec![0, 2],
                    looped: true,
                }),
                kind: PatternTransformKind::Fragment { parts: 4, index: 0 },
                ..node.clone()
            }],
        });
    assert_eq!(
        invalid_fragment.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_fold = valid_project();
    invalid_fold.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![48, 72],
                looped: true,
            }),
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![60, 84],
                looped: true,
            }),
            kind: PatternTransformKind::RegisterFold { low: 48, high: 84 },
            ..node.clone()
        }],
    });
    assert_eq!(
        invalid_fold.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut unsupported = valid_project();
    unsupported.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            parameter: None,
            secondary_parameter: Some(IntegerParameterPattern::Constant(1)),
            kind: PatternTransformKind::Transpose { semitones: 0 },
            ..node
        }],
    });
    assert_eq!(
        unsupported.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}
#[test]
fn expanded_transform_catalog_validates_and_round_trips_strictly() {
    let make_node = |id, kind| TransformNode {
        id: TransformNodeId(id),
        enabled: true,
        input: TransformInput::Previous,
        parameter: None,
        secondary_parameter: None,
        condition: TransformCondition::Always,
        kind,
    };
    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            make_node(
                1,
                PatternTransformKind::Stretch {
                    factor_milli: 1_500,
                },
            ),
            make_node(2, PatternTransformKind::Compress { factor_milli: 750 }),
            make_node(
                3,
                PatternTransformKind::Mask {
                    steps: 16,
                    step_mask: 0xaaaa,
                },
            ),
            make_node(
                4,
                PatternTransformKind::Flam {
                    delay_micros: 18_000,
                    velocity_milli: 650,
                },
            ),
            make_node(
                5,
                PatternTransformKind::RepetitionVelocity { amount_milli: 850 },
            ),
            make_node(6, PatternTransformKind::OctaveDisplace { octaves: -1 }),
            make_node(7, PatternTransformKind::PedalTone { pitch: 48 }),
            make_node(
                8,
                PatternTransformKind::PitchClassMask {
                    root: 0,
                    pitch_class_mask: 1_709,
                },
            ),
        ],
    });
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);

    let mut invalid = project.clone();
    invalid.pattern_transforms[0].nodes[0].kind = PatternTransformKind::Stretch {
        factor_milli: 1_000,
    };
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid = project.clone();
    invalid.pattern_transforms[0].nodes[2].kind = PatternTransformKind::Mask {
        steps: 4,
        step_mask: 0b1_0000,
    };
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid = project.clone();
    invalid.pattern_transforms[0].nodes[2].parameter = Some(IntegerParameterPattern::SeededRange {
        minimum: 4,
        maximum: 8,
        seed_offset: 9,
    });
    invalid.pattern_transforms[0].nodes[2].secondary_parameter =
        Some(IntegerParameterPattern::Constant(0b1_0000));
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid = project.clone();
    invalid.pattern_transforms[0].nodes[3].kind = PatternTransformKind::Flam {
        delay_micros: 18_000,
        velocity_milli: 0,
    };
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid = project;
    invalid.pattern_transforms[0].nodes[7].kind = PatternTransformKind::PitchClassMask {
        root: 0,
        pitch_class_mask: 0,
    };
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}
#[test]
fn musical_transform_slice_validates_patterns_and_round_trips() {
    let make_node = |id, kind| TransformNode {
        id: TransformNodeId(id),
        enabled: true,
        input: TransformInput::Previous,
        parameter: None,
        secondary_parameter: None,
        condition: TransformCondition::Always,
        kind,
    };
    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            make_node(
                20,
                PatternTransformKind::Stutter {
                    slices: 4,
                    index: 1,
                },
            ),
            make_node(
                21,
                PatternTransformKind::Swing {
                    steps: 16,
                    amount_milli: 600,
                },
            ),
            make_node(
                22,
                PatternTransformKind::DensityFill {
                    steps: 16,
                    probability_milli: 350,
                    seed_offset: 22,
                },
            ),
            make_node(23, PatternTransformKind::VelocityCurve { midpoint: 48 }),
            make_node(24, PatternTransformKind::Legato { overlap_milli: 100 }),
            make_node(
                25,
                PatternTransformKind::IntervalRemap {
                    source_semitones: 7,
                    target_semitones: 5,
                },
            ),
        ],
    });
    project.validate().unwrap();
    assert_eq!(
        serde_json::from_str::<Project>(&serde_json::to_string(&project).unwrap()).unwrap(),
        project
    );

    project.pattern_transforms[0].nodes[0].parameter = Some(IntegerParameterPattern::Sequence {
        values: vec![2, 4, 8],
        looped: true,
    });
    project.pattern_transforms[0].nodes[0].secondary_parameter =
        Some(IntegerParameterPattern::Constant(2));
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    project.pattern_transforms[0].nodes[0].secondary_parameter =
        Some(IntegerParameterPattern::Constant(1));
    project.validate().unwrap();

    project.pattern_transforms[0].nodes[2].kind = PatternTransformKind::DensityFill {
        steps: 16,
        probability_milli: 1_001,
        seed_offset: 22,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}
#[test]
fn transform_branch_inputs_must_reference_unique_earlier_nodes() {
    let graph = PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(1),
                enabled: true,
                input: TransformInput::Source,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Reverse,
            },
            TransformNode {
                id: TransformNodeId(2),
                enabled: true,
                input: TransformInput::Node(TransformNodeId(1)),
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::Transpose { semitones: 7 },
            },
        ],
    };
    let mut project = valid_project();
    project.pattern_transforms.push(graph.clone());
    project.validate().unwrap();

    let mut forward = valid_project();
    let mut forward_graph = graph.clone();
    forward_graph.nodes[0].input = TransformInput::Node(TransformNodeId(2));
    forward.pattern_transforms.push(forward_graph);
    assert_eq!(
        forward.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut duplicate_merge = valid_project();
    let mut duplicate_graph = graph;
    duplicate_graph.nodes[1].input =
        TransformInput::Merge(vec![TransformNodeId(1), TransformNodeId(1)]);
    duplicate_merge.pattern_transforms.push(duplicate_graph);
    assert_eq!(
        duplicate_merge.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}

#[test]
fn reusable_graphs_require_existing_acyclic_bounded_definitions() {
    let reusable = ReusableTransformGraph {
        id: ReusableGraphId(1),
        name: "Reusable fifth".into(),
        nodes: vec![TransformNode {
            id: TransformNodeId(101),
            enabled: true,
            input: TransformInput::Previous,
            parameter: None,
            condition: TransformCondition::Always,
            secondary_parameter: None,
            kind: PatternTransformKind::Transpose { semitones: 7 },
        }],
    };
    let mut project = valid_project();
    project.reusable_transform_graphs.push(reusable);
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(1),
            enabled: true,
            input: TransformInput::Previous,
            parameter: None,
            condition: TransformCondition::Always,
            secondary_parameter: None,
            kind: PatternTransformKind::ApplyReusable {
                graph_id: ReusableGraphId(1),
            },
        }],
    });
    project.validate().unwrap();

    let mut missing = project.clone();
    missing.pattern_transforms[0].nodes[0].kind = PatternTransformKind::ApplyReusable {
        graph_id: ReusableGraphId(99),
    };
    assert_eq!(
        missing.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut cyclic = valid_project();
    cyclic.reusable_transform_graphs = vec![
        ReusableTransformGraph {
            id: ReusableGraphId(1),
            name: "Cycle A".into(),
            nodes: vec![TransformNode {
                id: TransformNodeId(101),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::ApplyReusable {
                    graph_id: ReusableGraphId(2),
                },
            }],
        },
        ReusableTransformGraph {
            id: ReusableGraphId(2),
            name: "Cycle B".into(),
            nodes: vec![TransformNode {
                id: TransformNodeId(201),
                enabled: true,
                input: TransformInput::Previous,
                parameter: None,
                condition: TransformCondition::Always,
                secondary_parameter: None,
                kind: PatternTransformKind::ApplyReusable {
                    graph_id: ReusableGraphId(1),
                },
            }],
        },
    ];
    assert_eq!(
        cyclic.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}

#[test]
fn validation_rejects_schema_and_identity_corruption() {
    let mut project = valid_project();
    project.schema_version += 1;
    assert_eq!(
        project.validate(),
        Err(ValidationError::UnsupportedSchema(
            PROJECT_SCHEMA_VERSION + 1
        ))
    );

    let mut project = valid_project();
    let duplicate = project.tracks[0].patterns[0].events[0].clone();
    project.tracks[0].patterns[0].events.push(duplicate);
    assert_eq!(project.validate(), Err(ValidationError::DuplicateEventId));
}

#[test]
fn scene_activation_switches_only_listed_tracks() {
    let mut project = valid_project();
    project.tracks[0].patterns.push(Pattern {
        id: PatternId(2),
        name: "Variation".into(),
        length: MusicalTime::new(4, 1).unwrap(),
        seed: 2,
        events: Vec::new(),
    });
    project.scenes.push(Scene {
        id: SceneId(7),
        name: "Lift".into(),
        evolution_policy: Default::default(),
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(2),
        }],
    });
    project.activate_scene(SceneId(7)).unwrap();
    assert_eq!(project.active_scene, Some(SceneId(7)));
    assert_eq!(project.tracks[0].active_pattern, PatternId(2));
}

#[test]
fn scene_reset_policy_restarts_targeted_evolution_at_the_launch_cycle() {
    let mut project = valid_project();
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(7),
        name: "Evolving lane".into(),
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
    project.evolution_lanes.push(EvolutionLane {
        id: EvolutionLaneId(1),
        name: "Density".into(),
        procedural_lane_id: ProceduralLaneId(7),
        target: EvolutionTarget::PulseCount,
        initial_value: 2,
        minimum: 1,
        maximum: 8,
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
        name: "Reset evolution".into(),
        evolution_policy: EvolutionStatePolicy::Reset,
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(1),
        }],
    });
    project.validate().unwrap();

    project
        .activate_scene_at(SceneId(1), MusicalTime::new(20, 1).unwrap())
        .unwrap();
    assert_eq!(project.evolution_lanes[0].phase_offset_cycles, 5);

    project.evolution_lanes[0].phase_offset_cycles = 3;
    project.scenes[0].evolution_policy = EvolutionStatePolicy::Preserve;
    project
        .activate_scene_at(SceneId(1), MusicalTime::new(40, 1).unwrap())
        .unwrap();
    assert_eq!(project.evolution_lanes[0].phase_offset_cycles, 3);
}
#[test]
fn performance_origin_restores_patterns_and_macro_values() {
    let mut project = valid_project();
    project.tracks[0].patterns.push(Pattern {
        id: PatternId(2),
        name: "Variation".into(),
        length: MusicalTime::new(4, 1).unwrap(),
        seed: 2,
        events: Vec::new(),
    });
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(1),
        name: "Lane".into(),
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
            probability_milli: 750,
            seed_offset: 0,
        }],
        enabled: true,
    });
    project.performance_origin = Some(project.capture_performance_origin());
    project.tracks[0].active_pattern = PatternId(2);
    project.tracks[0].muted = true;
    let ProceduralTransform::SeededProbability {
        probability_milli, ..
    } = &mut project.procedural_lanes[0].transforms[0]
    else {
        panic!("expected probability transform");
    };
    *probability_milli = 125;

    project.restore_performance_origin().unwrap();

    assert_eq!(project.tracks[0].active_pattern, PatternId(1));
    assert!(!project.tracks[0].muted);
    assert!(matches!(
        project.procedural_lanes[0].transforms[0],
        ProceduralTransform::SeededProbability {
            probability_milli: 750,
            ..
        }
    ));
}
#[test]
fn performance_launch_must_reference_a_valid_scene_and_quantization() {
    let mut project = valid_project();
    project.performance.push(PerformanceEvent {
        time: MusicalTime::ZERO,
        action: PerformanceAction::SceneLaunch {
            scene_id: SceneId(99),
            quantization: LaunchQuantization::Beat,
        },
    });
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPerformanceScene)
    );

    project.scenes.push(Scene {
        id: SceneId(99),
        name: "Valid".into(),
        evolution_policy: Default::default(),
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(1),
        }],
    });
    let PerformanceAction::SceneLaunch { quantization, .. } = &mut project.performance[0].action
    else {
        panic!("expected scene launch");
    };
    *quantization = LaunchQuantization::Bars(0);
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidLaunchQuantization)
    );
}

#[test]
fn validation_rejects_event_start_outside_pattern() {
    let mut project = valid_project();
    let pattern_length = project.tracks[0].patterns[0].length;
    let Event::Note(note) = &mut project.tracks[0].patterns[0].events[0] else {
        unreachable!("note-only fixture")
    };
    note.start = pattern_length;
    assert_eq!(project.validate(), Err(ValidationError::InvalidEventStart));
}

#[test]
fn mixed_note_and_control_events_canonicalize_and_round_trip() {
    let mut project = valid_project();
    project.tracks[0].patterns[0]
        .events
        .push(Event::ControlChange(ControlChangeEvent {
            id: EventId(2),
            start: MusicalTime::new(1, 8).unwrap(),
            controller: 74,
            value: 96,
            channel: 3,
            timing_offset_micros: -750,
            provenance: Provenance::Authored,
        }));
    project.tracks[0].patterns[0].canonicalize();
    project.validate().unwrap();

    assert_eq!(project.tracks[0].patterns[0].events[0].id(), EventId(1));
    assert_eq!(project.tracks[0].patterns[0].events[1].id(), EventId(2));
    let json = serde_json::to_string(&project).unwrap();
    let decoded: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, project);
}

#[test]
fn control_events_reject_invalid_midi_values() {
    let mut project = valid_project();
    project.tracks[0].patterns[0]
        .events
        .push(Event::ControlChange(ControlChangeEvent {
            id: EventId(2),
            start: MusicalTime::ZERO,
            controller: 200,
            value: 64,
            channel: 0,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        }));
    assert_eq!(project.validate(), Err(ValidationError::InvalidMidiValue));
}

#[test]
fn channel_expression_events_round_trip_with_distinct_typed_variants() {
    let mut project = valid_project();
    let events = &mut project.tracks[0].patterns[0].events;
    events.extend([
        Event::PitchBend(PitchBendEvent {
            id: EventId(2),
            start: MusicalTime::new(1, 8).unwrap(),
            value: 12_345,
            channel: 1,
            timing_offset_micros: -100,
            provenance: Provenance::Authored,
        }),
        Event::ChannelPressure(ChannelPressureEvent {
            id: EventId(3),
            start: MusicalTime::new(1, 4).unwrap(),
            pressure: 87,
            channel: 2,
            timing_offset_micros: 20,
            provenance: Provenance::Recorded,
        }),
        Event::PolyPressure(PolyPressureEvent {
            id: EventId(4),
            start: MusicalTime::new(3, 8).unwrap(),
            pitch: 66,
            pressure: 92,
            channel: 3,
            timing_offset_micros: 0,
            provenance: Provenance::Frozen,
        }),
        Event::ProgramChange(ProgramChangeEvent {
            id: EventId(5),
            start: MusicalTime::new(1, 2).unwrap(),
            program: 41,
            channel: 4,
            timing_offset_micros: 250,
            provenance: Provenance::Transformed,
        }),
    ]);
    project.tracks[0].patterns[0].canonicalize();
    project.validate().unwrap();

    let json = serde_json::to_string(&project).unwrap();
    let decoded: Project = serde_json::from_str(&json).unwrap();

    assert_eq!(decoded, project);
    assert!(matches!(
        decoded.tracks[0].patterns[0].events[1],
        Event::PitchBend(PitchBendEvent { value: 12_345, .. })
    ));
    assert!(matches!(
        decoded.tracks[0].patterns[0].events[4],
        Event::ProgramChange(ProgramChangeEvent { program: 41, .. })
    ));
}

#[test]
fn validation_rejects_pitch_bend_outside_the_14_bit_range() {
    let mut project = valid_project();
    project.tracks[0].patterns[0]
        .events
        .push(Event::PitchBend(PitchBendEvent {
            id: EventId(2),
            start: MusicalTime::ZERO,
            value: 16_384,
            channel: 0,
            timing_offset_micros: 0,
            provenance: Provenance::Authored,
        }));

    assert_eq!(project.validate(), Err(ValidationError::InvalidMidiValue));
}

#[test]
fn evolution_definitions_validate_targets_bounds_and_operator_memory() {
    let mut project = valid_project();
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(7),
        name: "Evolving rhythm".into(),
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
    project.evolution_lanes.push(EvolutionLane {
        id: EvolutionLaneId(1),
        name: "Density memory".into(),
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
    });

    project.validate().unwrap();

    project.evolution_lanes[0].operators = vec![EvolutionOperator::WeightedUrn {
        values: vec![1, 3, 6],
        weights: vec![5, 3, 1],
        fatigue_milli: 750,
        recovery_milli: 125,
        seed_offset: 77,
    }];
    project.validate().unwrap();
    let valid_urn = project.evolution_lanes[0].operators.clone();
    project.evolution_lanes[0].operators = vec![EvolutionOperator::WeightedUrn {
        values: vec![1, 3, 3],
        weights: vec![5, 3, 1],
        fatigue_milli: 750,
        recovery_milli: 125,
        seed_offset: 77,
    }];
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidEvolutionDefinition)
    );
    project.evolution_lanes[0].operators = valid_urn;
    for operator in [
        EvolutionOperator::ApproachTarget {
            target: 6,
            amount: 2,
            every_cycles: 2,
        },
        EvolutionOperator::RetreatFromTarget {
            target: 4,
            amount: 1,
            every_cycles: 3,
        },
        EvolutionOperator::Oscillate {
            lower: 1,
            upper: 7,
            amount: 2,
            every_cycles: 1,
        },
        EvolutionOperator::RiseThenReset {
            amount: 2,
            every_cycles: 2,
            reset_at: 7,
            reset_to: 1,
        },
    ] {
        project.evolution_lanes[0].operators = vec![operator];
        project.validate().unwrap();
    }
    project.evolution_lanes[0].operators = vec![EvolutionOperator::Oscillate {
        lower: 5,
        upper: 5,
        amount: 1,
        every_cycles: 1,
    }];
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidEvolutionDefinition)
    );
    project.evolution_lanes[0].operators = vec![EvolutionOperator::RiseThenReset {
        amount: 2,
        every_cycles: 2,
        reset_at: 7,
        reset_to: 1,
    }];
    let reopened: Project =
        serde_json::from_str(&serde_json::to_string(&project).unwrap()).unwrap();
    assert_eq!(reopened, project);

    project.evolution_lanes[0].maximum = 9;
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidEvolutionDefinition)
    );
    project.evolution_lanes[0].maximum = 8;
    project.evolution_lanes[0].procedural_lane_id = ProceduralLaneId(999);
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidEvolutionLaneTarget)
    );
}

#[test]
fn legacy_project_without_evolution_controller_harmony_tuning_or_tension_fields_migrates_to_defaults()
 {
    let mut project = valid_project();
    project.scenes.push(Scene {
        id: SceneId(1),
        name: "Legacy scene".into(),
        evolution_policy: EvolutionStatePolicy::Reset,
        slots: vec![SceneSlot {
            track_id: TrackId(1),
            pattern_id: PatternId(1),
        }],
    });
    let mut json = serde_json::to_value(&project).unwrap();
    json.get_mut("scenes")
        .and_then(serde_json::Value::as_array_mut)
        .and_then(|scenes| scenes.first_mut())
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("evolution_policy");
    json.as_object_mut().unwrap().remove("evolution_lanes");
    json.as_object_mut().unwrap().remove("harmony_lanes");
    json.as_object_mut().unwrap().remove("motif_lanes");
    json.as_object_mut().unwrap().remove("drum_role_lanes");
    json.as_object_mut()
        .unwrap()
        .remove("cross_track_relationships");
    json.as_object_mut().unwrap().remove("controller_mappings");
    json.as_object_mut().unwrap().remove("tuning");
    json.as_object_mut().unwrap().remove("tension");
    let track = json
        .get_mut("tracks")
        .and_then(serde_json::Value::as_array_mut)
        .and_then(|tracks| tracks.first_mut())
        .and_then(serde_json::Value::as_object_mut)
        .unwrap();
    track.remove("tuning_override");
    track
        .get_mut("route")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("tuning_output");

    let migrated: Project = serde_json::from_value(json).unwrap();

    assert_eq!(
        migrated.scenes[0].evolution_policy,
        EvolutionStatePolicy::Preserve
    );
    assert!(migrated.evolution_lanes.is_empty());
    assert!(migrated.harmony_lanes.is_empty());
    assert!(migrated.motif_lanes.is_empty());
    assert!(migrated.drum_role_lanes.is_empty());
    assert!(migrated.cross_track_relationships.is_empty());
    assert!(migrated.controller_mappings.is_empty());
    assert_eq!(migrated.tuning, TuningDefinition::default());
    assert_eq!(migrated.tension, TensionSettings::default());
    assert!(migrated.tracks[0].tuning_override.is_none());
    assert_eq!(
        migrated.tracks[0].route.tuning_output,
        TuningOutputMode::TwelveTet
    );
    migrated.validate().unwrap();
}

#[test]
fn tension_settings_require_visible_bounded_nonzero_weights_and_harmony() {
    let mut project = valid_project();
    project.tension.weights.density = 1_001;
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidTensionSettings)
    );

    let mut project = valid_project();
    project.tension.weights = TensionWeights {
        density: 0,
        syncopation: 0,
        average_velocity: 0,
        register: 0,
        dissonance: 0,
        chromatic_alteration: 0,
        interval_size: 0,
        event_rate_acceleration: 0,
        phrase_instability: 0,
        controller_intensity: 0,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidTensionSettings)
    );

    for corrupt in [
        |project: &mut Project| project.tension.harmony_root = 12,
        |project: &mut Project| project.tension.harmony_pitch_class_mask = 0,
        |project: &mut Project| project.tension.density_reference = 0,
        |project: &mut Project| project.tension.phrase_cycles = 0,
    ] {
        let mut project = valid_project();
        corrupt(&mut project);
        assert_eq!(
            project.validate(),
            Err(ValidationError::InvalidTensionSettings)
        );
    }
}
fn harmony_fixture() -> HarmonyLane {
    let chords = vec![
        HarmonyChord {
            id: HarmonyChordId(1),
            symbol: "Cmaj7".into(),
            root_pitch_class: 0,
            pitch_class_mask: 0b1000_1001_0001,
            bass_pitch_class: None,
            tension_milli: 200,
        },
        HarmonyChord {
            id: HarmonyChordId(2),
            symbol: "Dbmaj7/C".into(),
            root_pitch_class: 1,
            pitch_class_mask: 0b0010_0010_0011,
            bass_pitch_class: Some(0),
            tension_milli: 700,
        },
    ];
    HarmonyLane {
        id: HarmonyLaneId(1),
        name: "Harmony field".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        initial_chord: HarmonyChordId(1),
        chords,
        transitions: vec![
            HarmonyTransition {
                from: HarmonyChordId(1),
                to: HarmonyChordId(2),
                weight: 5,
                minimum_tension_milli: 0,
                maximum_tension_milli: 1_000,
            },
            HarmonyTransition {
                from: HarmonyChordId(2),
                to: HarmonyChordId(1),
                weight: 5,
                minimum_tension_milli: 0,
                maximum_tension_milli: 1_000,
            },
        ],
        steps_per_cycle: 2,
        tension_curve: vec![200, 700],
        tension_feedback: HarmonyTensionFeedback::Disabled,
        recent_history_capacity: 4,
        recent_history_penalty: 250,
        seed_offset: 8,
        velocity: 80,
        channel: 0,
        gate_milli: 900,
        lock_to_project_key: true,
        voice_leading: VoiceLeadingSettings::default(),
        enabled: true,
    }
}

#[test]
fn harmony_graphs_validate_targets_transitions_voice_constraints_and_round_trip() {
    let mut project = valid_project();
    project.harmony_lanes.push(harmony_fixture());
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);

    let mut invalid = project.clone();
    invalid.harmony_lanes[0].transitions[0].maximum_tension_milli = 100;
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidHarmonyDefinition)
    );

    let mut invalid = project.clone();
    invalid.harmony_lanes[0].voice_leading.pinned_voices.pop();
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidHarmonyDefinition)
    );

    let mut invalid = project.clone();
    invalid.harmony_lanes[0].chords[0].pitch_class_mask &= !1;
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidHarmonyDefinition)
    );

    let mut duplicate = project;
    duplicate.harmony_lanes.push(harmony_fixture());
    assert_eq!(
        duplicate.validate(),
        Err(ValidationError::DuplicateHarmonyLaneId)
    );
}

#[test]
fn legacy_harmony_lane_without_key_lock_defaults_to_safe_playback() {
    let mut project = valid_project();
    project.harmony_lanes.push(harmony_fixture());
    let mut json = serde_json::to_value(project).unwrap();
    json["harmony_lanes"][0]
        .as_object_mut()
        .unwrap()
        .remove("lock_to_project_key");

    let migrated: Project = serde_json::from_value(json).unwrap();
    assert!(migrated.harmony_lanes[0].lock_to_project_key);
    migrated.validate().unwrap();
}
#[test]
fn tuning_definitions_output_modes_and_fallback_channels_are_validated() {
    let mut project = valid_project();
    project.tuning.scale.pitches.clear();
    assert_eq!(project.validate(), Err(ValidationError::InvalidTuning));

    let mut project = valid_project();
    let mut invalid_override = TuningDefinition::default();
    invalid_override
        .keyboard_mapping
        .reference_frequency_microhertz = 0;
    project.tracks[0].tuning_override = Some(invalid_override);
    assert_eq!(project.validate(), Err(ValidationError::InvalidTuning));

    let mut project = valid_project();
    project.tracks[0].route.tuning_output = TuningOutputMode::MpeLower {
        member_channels: 0,
        bend_range_semitones: 48,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidTuningOutput)
    );

    let mut project = valid_project();
    project.tracks[0].route.channel_override = Some(16);
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidTuningOutput)
    );
}

#[test]
fn controller_mappings_validate_sources_modes_targets_and_unique_ids() {
    let mut project = valid_project();
    project.procedural_lanes.push(ProceduralLane {
        id: ProceduralLaneId(7),
        name: "Mapped lane".into(),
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
    project.controller_mappings = vec![
        ControllerMapping {
            id: ControllerMappingId(1),
            name: "Density".into(),
            source: MidiControlSource::ControlChange {
                channel: Some(1),
                controller: 74,
            },
            target: ControllerTarget::ProceduralProbability {
                lane_id: ProceduralLaneId(7),
            },
            mode: ControllerMappingMode::Absolute {
                minimum: 100,
                maximum: 900,
            },
            enabled: true,
        },
        ControllerMapping {
            id: ControllerMappingId(2),
            name: "Mute".into(),
            source: MidiControlSource::Note {
                channel: None,
                note: 40,
            },
            target: ControllerTarget::TrackMute {
                track_id: TrackId(1),
            },
            mode: ControllerMappingMode::Toggle { threshold: 1 },
            enabled: true,
        },
    ];
    project.validate().unwrap();

    project.controller_mappings[1].id = ControllerMappingId(1);
    assert_eq!(
        project.validate(),
        Err(ValidationError::DuplicateControllerMappingId)
    );
    project.controller_mappings[1].id = ControllerMappingId(2);
    project.controller_mappings[0].mode = ControllerMappingMode::Trigger { threshold: 64 };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidControllerTarget)
    );
    project.controller_mappings[0].mode = ControllerMappingMode::Absolute {
        minimum: 0,
        maximum: 1_001,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidControllerTarget)
    );
    project.controller_mappings[0].source = MidiControlSource::ControlChange {
        channel: Some(16),
        controller: 74,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidControllerMapping)
    );
}

#[test]
fn performance_origin_preserves_seed_and_mutes_with_legacy_defaults() {
    let mut project = valid_project();
    project.performance_origin = Some(project.capture_performance_origin());
    project
        .apply_performance_action(&PerformanceAction::TrackMute {
            track_id: TrackId(1),
            muted: true,
        })
        .unwrap();
    assert!(project.tracks[0].muted);
    let captured_seed = project.root_seed;
    project.root_seed = u64::MAX;
    project.restore_performance_origin().unwrap();
    assert_eq!(project.root_seed, captured_seed);
    assert!(!project.tracks[0].muted);

    let mut json = serde_json::to_value(&project).unwrap();
    let legacy_origin = json
        .get_mut("performance_origin")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap();
    legacy_origin.remove("mutes");
    legacy_origin.remove("root_seed");
    let migrated: Project = serde_json::from_value(json).unwrap();
    let migrated_origin = migrated.performance_origin.unwrap();
    assert!(migrated_origin.mutes.is_empty());
    assert_eq!(migrated_origin.root_seed, None);
}
#[test]
fn shuffled_bag_and_maximum_leap_definitions_validate_strictly() {
    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(800),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: Some(IntegerParameterPattern::ShuffledBag {
                values: vec![7, 9, 12],
                seed_offset: 33,
            }),
            secondary_parameter: None,
            kind: PatternTransformKind::LimitLeap {
                maximum_semitones: 9,
            },
        }],
    });
    project.validate().unwrap();

    let json = serde_json::to_string(&project).unwrap();
    let reopened: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(reopened, project);

    project.pattern_transforms[0].nodes[0].parameter = Some(IntegerParameterPattern::ShuffledBag {
        values: vec![7, 7],
        seed_offset: 33,
    });
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    project.pattern_transforms[0].nodes[0].parameter = None;
    project.pattern_transforms[0].nodes[0].kind = PatternTransformKind::LimitLeap {
        maximum_semitones: 0,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}
#[test]
fn phrase_density_requires_bounded_probability_and_positive_phrase_length() {
    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(900),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: Some(IntegerParameterPattern::LinearRamp {
                start: 250,
                end: 1_000,
                cycles: 7,
                looped: true,
            }),
            secondary_parameter: None,
            kind: PatternTransformKind::PhraseDensity {
                probability_milli: 250,
                phrase_cycles: 8,
                seed_offset: 71,
            },
        }],
    });
    project.validate().unwrap();

    project.pattern_transforms[0].nodes[0].kind = PatternTransformKind::PhraseDensity {
        probability_milli: 1_001,
        phrase_cycles: 8,
        seed_offset: 71,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    project.pattern_transforms[0].nodes[0].kind = PatternTransformKind::PhraseDensity {
        probability_milli: 250,
        phrase_cycles: 0,
        seed_offset: 71,
    };
    assert_eq!(
        project.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}

#[test]
fn structural_transform_pack_validates_cross_parameters_and_round_trips() {
    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(101),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::Crop { parts: 4, index: 1 },
            },
            TransformNode {
                id: TransformNodeId(102),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::PolymetricRemap {
                    source_steps: 15,
                    target_steps: 16,
                },
            },
            TransformNode {
                id: TransformNodeId(103),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::EventRedistribute,
            },
            TransformNode {
                id: TransformNodeId(104),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::InterlockingComplement {
                    steps: 16,
                    step_mask: 0xaaaa,
                },
            },
        ],
    });
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    let reopened: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(reopened, project);

    let mut invalid_crop = project.clone();
    invalid_crop.pattern_transforms[0].nodes[0].kind =
        PatternTransformKind::Crop { parts: 4, index: 4 };
    assert_eq!(
        invalid_crop.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_remap = project.clone();
    invalid_remap.pattern_transforms[0].nodes[1].kind = PatternTransformKind::PolymetricRemap {
        source_steps: 15,
        target_steps: 0,
    };
    assert_eq!(
        invalid_remap.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_redistribution = project.clone();
    invalid_redistribution.pattern_transforms[0].nodes[2].parameter =
        Some(IntegerParameterPattern::Constant(2));
    assert_eq!(
        invalid_redistribution.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_complement = project;
    invalid_complement.pattern_transforms[0].nodes[3].kind =
        PatternTransformKind::InterlockingComplement {
            steps: 4,
            step_mask: 0b1_0000,
        };
    assert_eq!(
        invalid_complement.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}

#[test]
fn rhythm_transform_pack_validates_cross_patterns_and_round_trips() {
    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(301),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::EuclideanRedistribute {
                    pulses: 5,
                    steps: 16,
                },
            },
            TransformNode {
                id: TransformNodeId(302),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::EuclideanAccent {
                    pulses: 3,
                    steps: 8,
                },
            },
            TransformNode {
                id: TransformNodeId(303),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::TupletSubdivision {
                    notes: 3,
                    in_space_of: 2,
                },
            },
            TransformNode {
                id: TransformNodeId(304),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::PhraseBoundaryFill {
                    steps: 16,
                    count: 4,
                },
            },
        ],
    });
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);

    let mut invalid_euclidean = project.clone();
    invalid_euclidean.pattern_transforms[0].nodes[0].kind =
        PatternTransformKind::EuclideanRedistribute {
            pulses: 9,
            steps: 8,
        };
    assert_eq!(
        invalid_euclidean.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_cross_pattern = project.clone();
    invalid_cross_pattern.pattern_transforms[0].nodes[1].parameter =
        Some(IntegerParameterPattern::Sequence {
            values: vec![3, 9],
            looped: true,
        });
    invalid_cross_pattern.pattern_transforms[0].nodes[1].secondary_parameter =
        Some(IntegerParameterPattern::Sequence {
            values: vec![8, 16],
            looped: true,
        });
    assert_eq!(
        invalid_cross_pattern.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_tuplet = project.clone();
    invalid_tuplet.pattern_transforms[0].nodes[2].kind = PatternTransformKind::TupletSubdivision {
        notes: 1,
        in_space_of: 2,
    };
    assert_eq!(
        invalid_tuplet.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_fill = project;
    invalid_fill.pattern_transforms[0].nodes[3].kind =
        PatternTransformKind::PhraseBoundaryFill { steps: 8, count: 9 };
    assert_eq!(
        invalid_fill.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}

#[test]
fn dynamics_transform_pack_validates_patterns_and_round_trips() {
    let mut project = valid_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(501),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::AccentMap {
                    steps: 16,
                    step_mask: 0x1111,
                },
            },
            TransformNode {
                id: TransformNodeId(502),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::GhostDerive {
                    probability_milli: 350,
                    velocity_milli: 400,
                    seed_offset: u64::MAX,
                },
            },
            TransformNode {
                id: TransformNodeId(503),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::TieAdjacent {
                    maximum_gap_milli: 25,
                },
            },
            TransformNode {
                id: TransformNodeId(504),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::ReleaseShape { amount_milli: 500 },
            },
            TransformNode {
                id: TransformNodeId(505),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::VelocityArticulation {
                    threshold: 80,
                    gate_milli: 500,
                },
            },
        ],
    });
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);

    let mut invalid_accent_pattern = project.clone();
    invalid_accent_pattern.pattern_transforms[0].nodes[0].parameter =
        Some(IntegerParameterPattern::Sequence {
            values: vec![8, 16],
            looped: true,
        });
    invalid_accent_pattern.pattern_transforms[0].nodes[0].secondary_parameter =
        Some(IntegerParameterPattern::Constant(1 << 12));
    assert_eq!(
        invalid_accent_pattern.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_ghost = project.clone();
    invalid_ghost.pattern_transforms[0].nodes[1].kind = PatternTransformKind::GhostDerive {
        probability_milli: 1_001,
        velocity_milli: 0,
        seed_offset: 1,
    };
    assert_eq!(
        invalid_ghost.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_tie = project.clone();
    invalid_tie.pattern_transforms[0].nodes[2].kind = PatternTransformKind::TieAdjacent {
        maximum_gap_milli: 1_001,
    };
    assert_eq!(
        invalid_tie.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_release = project.clone();
    invalid_release.pattern_transforms[0].nodes[3].kind = PatternTransformKind::ReleaseShape {
        amount_milli: 1_001,
    };
    assert_eq!(
        invalid_release.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );

    let mut invalid_articulation = project;
    invalid_articulation.pattern_transforms[0].nodes[4].kind =
        PatternTransformKind::VelocityArticulation {
            threshold: 0,
            gate_milli: 0,
        };
    assert_eq!(
        invalid_articulation.validate(),
        Err(ValidationError::InvalidPatternTransform)
    );
}

fn motif_time(numerator: i64, denominator: u32) -> MusicalTime {
    MusicalTime::new(numerator, denominator).unwrap()
}

fn core_motif_fixture() -> MotifLane {
    MotifLane {
        id: MotifLaneId(71),
        name: "Four-note identity".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        anchor_pitch: 60,
        intervals: vec![2, 3, -2],
        rhythm: vec![
            motif_time(0, 1),
            motif_time(1, 4),
            motif_time(1, 2),
            motif_time(3, 4),
        ],
        durations: vec![motif_time(1, 8)],
        accents: vec![110, 84, 96, 105],
        scale_root: 0,
        scale_pitch_class_mask: 2_741,
        lowest_note: 48,
        highest_note: 84,
        maximum_leap: 12,
        variations: vec![
            MotifVariation {
                id: MotifVariationId(1),
                name: "Identity".into(),
                weight: 10,
                kind: MotifVariationKind::ExactRepeat,
            },
            MotifVariation {
                id: MotifVariationId(2),
                name: "Displaced".into(),
                weight: 4,
                kind: MotifVariationKind::RhythmicDisplacement {
                    offset: motif_time(1, 8),
                },
            },
        ],
        minimum_identity_milli: 500,
        recent_history_capacity: 4,
        recent_history_penalty: 250,
        seed_offset: 17,
        channel: 0,
        enabled: true,
    }
}

#[test]
fn motif_lanes_validate_identity_variations_targets_and_round_trip() {
    let mut project = valid_project();
    project.motif_lanes.push(core_motif_fixture());
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);

    let mut invalid = project.clone();
    invalid.motif_lanes[0].minimum_identity_milli = 99;
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidMotifDefinition)
    );

    let mut invalid = project.clone();
    invalid.motif_lanes[0].rhythm.pop();
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidMotifDefinition)
    );

    let mut invalid = project.clone();
    invalid.motif_lanes[0]
        .variations
        .retain(|variation| !matches!(variation.kind, MotifVariationKind::ExactRepeat));
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidMotifDefinition)
    );

    let mut invalid_target = project.clone();
    invalid_target.motif_lanes[0].pattern_id = PatternId(999);
    assert_eq!(
        invalid_target.validate(),
        Err(ValidationError::InvalidMotifLaneTarget)
    );

    let mut duplicate = project;
    duplicate.motif_lanes.push(core_motif_fixture());
    assert_eq!(
        duplicate.validate(),
        Err(ValidationError::DuplicateMotifLaneId)
    );
}

fn core_drum_role_fixture() -> DrumRoleLane {
    DrumRoleLane {
        id: DrumRoleLaneId(81),
        name: "Broken anchor".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        role: DrumRoleProfile::Anchor,
        pitch: 36,
        channel: 9,
        allowed_subdivisions: vec![8, 12, 16],
        metrical_accents: vec![
            MetricalAccent {
                position: MusicalTime::ZERO,
                strength_milli: 1_000,
            },
            MetricalAccent {
                position: motif_time(1, 1),
                strength_milli: 700,
            },
            MetricalAccent {
                position: motif_time(2, 1),
                strength_milli: 850,
            },
            MetricalAccent {
                position: motif_time(3, 1),
                strength_milli: 700,
            },
        ],
        allow_tuplets: true,
        minimum_onsets: 2,
        maximum_onsets: 10,
        desired_density_milli: 360,
        syncopation_milli: 180,
        regularity_milli: 720,
        burstiness_milli: 120,
        rest_preference_milli: 300,
        phrase_cycles: 4,
        minimum_velocity: 72,
        maximum_velocity: 118,
        duration: motif_time(1, 8),
        ratchet_maximum: 2,
        seed_offset: 29,
        enabled: true,
    }
}

#[test]
fn drum_role_lanes_validate_targets_grids_density_and_round_trip() {
    let mut project = valid_project();
    project.drum_role_lanes.push(core_drum_role_fixture());
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);

    let mut no_tuplets = project.clone();
    no_tuplets.drum_role_lanes[0].allow_tuplets = false;
    assert_eq!(
        no_tuplets.validate(),
        Err(ValidationError::InvalidDrumRoleDefinition)
    );

    let mut bad_density = project.clone();
    bad_density.drum_role_lanes[0].desired_density_milli = 1_001;
    assert_eq!(
        bad_density.validate(),
        Err(ValidationError::InvalidDrumRoleDefinition)
    );

    let mut impossible_count = project.clone();
    impossible_count.drum_role_lanes[0].maximum_onsets = 17;
    assert_eq!(
        impossible_count.validate(),
        Err(ValidationError::InvalidDrumRoleDefinition)
    );

    let mut bad_target = project.clone();
    bad_target.drum_role_lanes[0].pattern_id = PatternId(999);
    assert_eq!(
        bad_target.validate(),
        Err(ValidationError::InvalidDrumRoleLaneTarget)
    );

    let mut duplicate = project;
    duplicate.drum_role_lanes.push(core_drum_role_fixture());
    assert_eq!(
        duplicate.validate(),
        Err(ValidationError::DuplicateDrumRoleLaneId)
    );
}

fn cross_track_fixture(
    id: u64,
    source: u64,
    target: u64,
    kind: CrossTrackRelationshipKind,
) -> CrossTrackRelationship {
    CrossTrackRelationship {
        id: CrossTrackRelationshipId(id),
        name: format!("Relation {id}"),
        source_track_ids: vec![TrackId(source)],
        target_track_id: TrackId(target),
        kind,
        seed_offset: 44,
        enabled: true,
    }
}

fn project_with_relationship_tracks() -> Project {
    let mut project = valid_project();
    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    second.name = "Second".into();
    second
        .patterns
        .iter_mut()
        .for_each(|pattern| pattern.events.clear());
    let mut third = project.tracks[0].clone();
    third.id = TrackId(3);
    third.name = "Third".into();
    third
        .patterns
        .iter_mut()
        .for_each(|pattern| pattern.events.clear());
    project.tracks.extend([second, third]);
    project
}

#[test]
fn cross_track_relationships_validate_parameters_dependencies_and_round_trip() {
    let mut project = project_with_relationship_tracks();
    project.cross_track_relationships.push(cross_track_fixture(
        1,
        1,
        2,
        CrossTrackRelationshipKind::AlignAttacks {
            source_pitches: vec![36, 38],
            maximum_distance: motif_time(1, 4),
            probability_milli: 800,
        },
    ));
    project.cross_track_relationships.push(cross_track_fixture(
        2,
        2,
        3,
        CrossTrackRelationshipKind::Answer {
            source_pitches: Vec::new(),
            delay: motif_time(1, 2),
            transpose: 7,
            probability_milli: 700,
            maximum_answers: 8,
            channel: 2,
        },
    ));
    project.validate().unwrap();
    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), project);

    let mut cycle = project.clone();
    cycle.cross_track_relationships.push(cross_track_fixture(
        3,
        3,
        1,
        CrossTrackRelationshipKind::AvoidAttacks {
            source_pitches: Vec::new(),
            clearance: motif_time(1, 8),
        },
    ));
    assert_eq!(
        cycle.validate(),
        Err(ValidationError::CrossTrackRelationshipCycle)
    );

    let mut self_reference = project.clone();
    self_reference.cross_track_relationships[0].source_track_ids = vec![TrackId(2)];
    assert_eq!(
        self_reference.validate(),
        Err(ValidationError::InvalidCrossTrackRelationshipTarget)
    );

    let mut invalid = project.clone();
    if let CrossTrackRelationshipKind::Answer {
        probability_milli, ..
    } = &mut invalid.cross_track_relationships[1].kind
    {
        *probability_milli = 1_001;
    }
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidCrossTrackRelationshipDefinition)
    );

    let mut duplicate = project;
    duplicate
        .cross_track_relationships
        .push(cross_track_fixture(
            1,
            1,
            3,
            CrossTrackRelationshipKind::FillGaps {
                source_pitches: Vec::new(),
                clearance: motif_time(1, 8),
            },
        ));
    assert_eq!(
        duplicate.validate(),
        Err(ValidationError::DuplicateCrossTrackRelationshipId)
    );
}

#[test]
fn harmony_tension_feedback_requires_enabled_analysis_and_an_earlier_source() {
    let mut project = valid_project();
    let mut target = project.tracks[0].clone();
    target.id = TrackId(2);
    target.active_pattern = PatternId(2);
    target.patterns[0].id = PatternId(2);
    target.patterns[0].events.clear();
    project.tracks.push(target);
    project.tension.enabled = true;
    let mut lane = harmony_fixture();
    lane.track_id = TrackId(2);
    lane.pattern_id = PatternId(2);
    lane.tension_feedback = HarmonyTensionFeedback::Track {
        source_track_id: TrackId(1),
        influence_milli: 600,
    };
    project.harmony_lanes.push(lane);
    project.validate().unwrap();

    let mut disabled = project.clone();
    disabled.tension.enabled = false;
    assert_eq!(
        disabled.validate(),
        Err(ValidationError::InvalidHarmonyDefinition)
    );

    let mut backwards = project;
    backwards.harmony_lanes[0].tension_feedback = HarmonyTensionFeedback::Track {
        source_track_id: TrackId(2),
        influence_milli: 600,
    };
    assert_eq!(
        backwards.validate(),
        Err(ValidationError::InvalidHarmonyDefinition)
    );
}

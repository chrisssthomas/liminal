use super::*;
use liminal_link::LinkController;

#[test]
fn native_link_monitor_applies_session_tempo_without_ui_polling() {
    let mut project = foundation_project();
    project.link.enabled = true;
    let project = Mutex::new(project);
    let playback = Mutex::new(None);
    let link = LinkController::new(120.0).unwrap();
    link.set_enabled(true);
    link.propose_tempo(91.25).unwrap();

    follow_link_tempo_once(&project, &playback, &link).unwrap();

    assert!((project.lock().unwrap().tempo_bpm - 91.25).abs() < f64::EPSILON);
}

#[test]
fn managed_default_route_is_applied_without_a_runtime_probe() {
    let mut project = foundation_project();
    assert!(
        project
            .tracks
            .iter()
            .all(|track| track.route.destination == "mock")
    );

    route_project_to_managed(&mut project);

    assert!(
        project
            .tracks
            .iter()
            .all(|track| { track.route.destination == liminal_midi::MANAGED_VIRTUAL_OUTPUT_ID })
    );
}

#[test]
fn empty_project_has_four_valid_tracks_without_material() {
    let project = empty_project();
    project.validate().unwrap();
    assert_eq!(project.tracks.len(), 4);
    assert!(project.procedural_lanes.is_empty());
    assert!(project.evolution_lanes.is_empty());
    assert!(
        project
            .tracks
            .iter()
            .flat_map(|track| &track.patterns)
            .all(|pattern| pattern.events.is_empty())
    );
}

#[test]
fn procedural_lane_freezes_to_editable_notes_and_is_disabled() {
    let mut project = foundation_project();
    let before = project.tracks[0].patterns[0].events.len();
    let frozen = freeze_lane(&mut project, ProceduralLaneId(1)).unwrap();
    assert!(frozen > 0);
    assert_eq!(project.tracks[0].patterns[0].events.len(), before + frozen);
    assert!(!project.procedural_lanes[0].enabled);
    assert!(project.tracks[0].patterns[0].events.iter().any(|event| {
        matches!(event, Event::Note(note) if note.provenance == Provenance::Frozen)
    }));
    project.validate().unwrap();
}

#[test]
fn reusable_graph_cloning_remaps_node_and_branch_identities() {
    let project = empty_project();
    let nodes = vec![
        TransformNode {
            id: TransformNodeId(90),
            enabled: true,
            input: TransformInput::Source,
            condition: TransformCondition::Always,
            parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![1, 2, 3],
                looped: true,
            }),
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![1_000, 500],
                looped: true,
            }),
            kind: PatternTransformKind::Ratchet {
                count: 1,
                gate_milli: 1_000,
            },
        },
        TransformNode {
            id: TransformNodeId(91),
            enabled: true,
            input: TransformInput::Node(TransformNodeId(90)),
            condition: TransformCondition::Always,
            parameter: None,
            secondary_parameter: None,
            kind: PatternTransformKind::Reverse,
        },
    ];

    let cloned = clone_nodes_with_fresh_ids(&project, &nodes).unwrap();

    assert_eq!(cloned[0].id, TransformNodeId(1));
    assert_eq!(cloned[1].id, TransformNodeId(2));
    assert_eq!(cloned[1].input, TransformInput::Node(TransformNodeId(1)));
    assert_eq!(cloned[0].parameter, nodes[0].parameter);
    assert_eq!(cloned[0].secondary_parameter, nodes[0].secondary_parameter);
    assert_eq!(nodes[1].input, TransformInput::Node(TransformNodeId(90)));
}

#[test]
fn ui_projection_exposes_independent_secondary_parameter_patterns() {
    let mut project = empty_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(1),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![1, 2, 3],
                looped: true,
            }),
            secondary_parameter: Some(IntegerParameterPattern::LinearRamp {
                start: 1_000,
                end: 250,
                cycles: 8,
                looped: true,
            }),
            kind: PatternTransformKind::Ratchet {
                count: 1,
                gate_milli: 1_000,
            },
        }],
    });
    project.validate().unwrap();

    let summary = ui_project(&project);
    let node = &summary.pattern_transforms[0].nodes[0];
    assert_eq!(node.parameter_mode, "sequence");
    assert_eq!(node.parameter_values, vec![1, 2, 3]);
    assert_eq!(node.secondary_parameter_mode, "linear_ramp");
    assert_eq!(node.secondary_parameter_minimum, 1_000);
    assert_eq!(node.secondary_parameter_maximum, 250);
    assert_eq!(node.secondary_parameter_cycles, 8);
    assert!(node.secondary_parameter_looped);
}
#[test]
fn recording_capture_pairs_note_on_and_off_monotonically() {
    let mut capture = RecordingCapture::new(TrackId(1));
    capture.consume(&InputEvent {
        timestamp_micros: 10_000,
        bytes: vec![0x92, 64, 101],
    });
    capture.consume(&InputEvent {
        timestamp_micros: 510_000,
        bytes: vec![0x82, 64, 45],
    });
    let capture = capture.finish();
    assert_eq!(capture.notes.len(), 1);
    assert_eq!(capture.notes[0].start_micros, 0);
    assert_eq!(capture.notes[0].duration_micros, 500_000);
    assert_eq!(capture.notes[0].channel, 2);
}

#[test]
fn recording_capture_accepts_and_commits_every_channel_expression_message() {
    let mut capture = RecordingCapture::new(TrackId(1));
    let bend = 12_345_u16;
    for event in [
        InputEvent {
            timestamp_micros: 10_000,
            bytes: vec![0xB3, 74, 91],
        },
        InputEvent {
            timestamp_micros: 110_000,
            bytes: vec![0xA3, 66, 92],
        },
        InputEvent {
            timestamp_micros: 210_000,
            bytes: vec![0xC3, 41],
        },
        InputEvent {
            timestamp_micros: 310_000,
            bytes: vec![0xD3, 87],
        },
        InputEvent {
            timestamp_micros: 410_000,
            bytes: vec![0xE3, (bend & 0x7f) as u8, (bend >> 7) as u8],
        },
    ] {
        capture.consume(&event);
    }
    let capture = capture.finish();
    assert_eq!(capture.expressions.len(), 5);
    assert_eq!(capture.expressions[0].start_micros, 0);
    assert_eq!(capture.expressions[4].start_micros, 400_000);
    assert_eq!(
        capture.expressions[2].data,
        recording::RecordedExpressionData::ProgramChange { program: 41 }
    );
    assert_eq!(
        capture.expressions[3].data,
        recording::RecordedExpressionData::ChannelPressure { pressure: 87 }
    );

    let mut project = foundation_project();
    let report = apply_recording(&mut project, capture).unwrap();
    assert_eq!(
        report,
        RecordingReport {
            notes_recorded: 0,
            expressions_recorded: 5,
        }
    );
    let expressions = project.tracks[0].patterns[0]
        .events
        .iter()
        .filter(|event| match event {
            Event::Note(_) => false,
            Event::ControlChange(event) => event.provenance == Provenance::Recorded,
            Event::PitchBend(event) => event.provenance == Provenance::Recorded,
            Event::ChannelPressure(event) => event.provenance == Provenance::Recorded,
            Event::PolyPressure(event) => event.provenance == Provenance::Recorded,
            Event::ProgramChange(event) => event.provenance == Provenance::Recorded,
        })
        .collect::<Vec<_>>();
    assert_eq!(expressions.len(), 5);
    assert!(expressions.iter().any(|event| {
        matches!(event, Event::ControlChange(event) if event.controller == 74 && event.value == 91)
    }));
    assert!(expressions.iter().any(|event| {
        matches!(event, Event::PolyPressure(event) if event.pitch == 66 && event.pressure == 92)
    }));
    assert!(
        expressions
            .iter()
            .any(|event| { matches!(event, Event::ProgramChange(event) if event.program == 41) })
    );
    assert!(
        expressions.iter().any(|event| {
            matches!(event, Event::ChannelPressure(event) if event.pressure == 87)
        })
    );
    assert!(
        expressions
            .iter()
            .any(|event| { matches!(event, Event::PitchBend(event) if event.value == bend) })
    );
    project.validate().unwrap();
}
#[test]
fn recording_is_committed_as_exact_musical_time() {
    let mut capture = RecordingCapture::new(TrackId(1));
    capture.consume(&InputEvent {
        timestamp_micros: 1_000,
        bytes: vec![0x99, 42, 100],
    });
    capture.consume(&InputEvent {
        timestamp_micros: 501_000,
        bytes: vec![0x89, 42, 0],
    });
    let mut project = foundation_project();
    assert_eq!(
        apply_recording(&mut project, capture.finish()).unwrap(),
        RecordingReport {
            notes_recorded: 1,
            expressions_recorded: 0,
        }
    );
    project.validate().unwrap();

    let pattern = &project.tracks[0].patterns[0];
    let recorded = pattern
        .events
        .iter()
        .find_map(|event| match event {
            Event::Note(note) if note.provenance == Provenance::Recorded => Some(note),
            _ => None,
        })
        .unwrap();
    assert_eq!(recorded.start, MusicalTime::ZERO);
    assert_eq!(recorded.duration, MusicalTime::new(1, 1).unwrap());
    assert_eq!(recorded.pitch, 42);
}

#[test]
fn transform_preview_projects_removed_event_explanations() {
    let removal = liminal_engine::EventExplanation {
        event_id: 12,
        source_event_id: 7,
        steps: vec![liminal_engine::EventTransformStep {
            node_id: 4,
            kind: "fragment",
            resolved_parameter: Some(4),
            resolved_secondary_parameter: Some(2),
            input_event_id: 12,
            output_event_id: 12,
            changes: vec!["removed"],
        }],
    };
    let preview = UiTransformPreview::from(liminal_engine::TransformEvaluation {
        notes: Vec::new(),
        traces: Vec::new(),
        explanations: Vec::new(),
        removed_explanations: vec![removal],
    });

    assert!(preview.notes.is_empty());
    assert!(preview.explanations.is_empty());
    assert_eq!(preview.removed_explanations.len(), 1);
    assert_eq!(preview.removed_explanations[0].event_id, "12");
    assert_eq!(preview.removed_explanations[0].source_event_id, "7");
    assert_eq!(
        preview.removed_explanations[0].steps[0].changes,
        vec!["removed"]
    );
    assert_eq!(
        preview.removed_explanations[0].steps[0].resolved_secondary_parameter,
        Some(2)
    );
}

#[test]
fn control_change_ui_projection_preserves_lossless_identity_and_values() {
    let control = ControlChangeEvent {
        id: EventId(u64::MAX - 7),
        start: MusicalTime::new(7, 12).unwrap(),
        controller: 74,
        value: 91,
        channel: 4,
        timing_offset_micros: -875,
        provenance: Provenance::Authored,
    };

    let projected = UiExpressionEvent::from_event(&Event::ControlChange(control))
        .expect("control changes are expression events");

    assert_eq!(projected.id, (u64::MAX - 7).to_string());
    assert_eq!(projected.start.numerator, 7);
    assert_eq!(projected.start.denominator, 12);
    assert_eq!(projected.kind, "control_change");
    assert_eq!(projected.primary, 74);
    assert_eq!(projected.secondary, 91);
    assert_eq!(projected.channel, 4);
    assert_eq!(projected.timing_offset_micros, -875);
}

#[test]
fn expression_ui_projection_covers_bend_pressure_and_program_variants() {
    let start = MusicalTime::new(5, 16).unwrap();
    let events = [
        Event::PitchBend(PitchBendEvent {
            id: EventId(91),
            start,
            value: 12_345,
            channel: 1,
            timing_offset_micros: -100,
            provenance: Provenance::Authored,
        }),
        Event::ChannelPressure(ChannelPressureEvent {
            id: EventId(92),
            start,
            pressure: 87,
            channel: 2,
            timing_offset_micros: -200,
            provenance: Provenance::Authored,
        }),
        Event::PolyPressure(PolyPressureEvent {
            id: EventId(93),
            start,
            pitch: 66,
            pressure: 92,
            channel: 3,
            timing_offset_micros: -300,
            provenance: Provenance::Authored,
        }),
        Event::ProgramChange(ProgramChangeEvent {
            id: EventId(94),
            start,
            program: 41,
            channel: 4,
            timing_offset_micros: -400,
            provenance: Provenance::Authored,
        }),
    ];
    let projected = events
        .iter()
        .map(|event| UiExpressionEvent::from_event(event).unwrap())
        .collect::<Vec<_>>();

    assert_eq!(projected[0].kind, "pitch_bend");
    assert_eq!(projected[0].primary, 12_345);
    assert_eq!(projected[1].kind, "channel_pressure");
    assert_eq!(projected[1].primary, 87);
    assert_eq!(projected[2].kind, "poly_pressure");
    assert_eq!((projected[2].primary, projected[2].secondary), (66, 92));
    assert_eq!(projected[3].kind, "program_change");
    assert_eq!(projected[3].primary, 41);
    assert_eq!(projected[3].channel, 4);
    assert_eq!(projected[3].timing_offset_micros, -400);
}

#[test]
fn foundation_projects_expose_inspectable_bounded_evolution_state() {
    let project = foundation_project();
    project.validate().unwrap();
    let summary = ui_project(&project);
    let evolution = &summary.evolution_lanes[0];

    assert_eq!(evolution.target, "pulse_count");
    assert_eq!(evolution.procedural_lane_id, 1);
    assert_eq!(evolution.increment, 1);
    assert_eq!(evolution.every_cycles, 4);
    assert_eq!(evolution.high_threshold, 12);
    assert_eq!(evolution.sparse_pulses, 3);
    assert_eq!(evolution.history_capacity, 16);

    let snapshot =
        liminal_evolution::evaluate_at(project.root_seed, &project.evolution_lanes[0], 64);
    assert!(snapshot.recent_values.len() <= 16);
    assert_eq!(snapshot.cycle_index, 64);
}

#[test]
fn midi_import_projection_reports_exact_recovery_counts() {
    let bytes = [
        0x4d, 0x54, 0x68, 0x64, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x01, 0x01, 0xe0, 0x4d,
        0x54, 0x72, 0x6b, 0x00, 0x00, 0x00, 0x15, 0x00, 0xff, 0x03, 0x04, b'T', b'e', b's', b't',
        0x00, 0x90, 0x3c, 0x64, 0x83, 0x60, 0x80, 0x3c, 0x20, 0x00, 0xff, 0x2f, 0x00,
    ];
    let report = liminal_import::import_midi_bytes(&bytes, "Projection").unwrap();
    let projection = import_commands::UiMidiImportResult::from_report(report);

    assert_eq!(projection.source_format, "type_0");
    assert_eq!(projection.source_ppqn, 480);
    assert_eq!(projection.imported_tracks, 1);
    assert_eq!(projection.imported_events, 1);
    assert_eq!(projection.ignored_events, 0);
    assert_eq!(projection.unmatched_note_offs, 0);
    assert_eq!(projection.closed_dangling_notes, 0);
    assert_eq!(projection.ignored_tempo_changes, 0);
    assert_eq!(projection.project.name, "Projection");
    assert_eq!(projection.project.tracks[0].name, "Test");
}

#[test]
fn controller_mapping_projection_preserves_source_target_mode_and_channel() {
    let mut project = foundation_project();
    project
        .controller_mappings
        .push(liminal_core::ControllerMapping {
            id: liminal_core::ControllerMappingId(9),
            name: "Hat density".into(),
            source: MidiControlSource::ControlChange {
                channel: Some(3),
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
        });
    project.validate().unwrap();

    let summary = ui_project(&project);
    let mapping = &summary.controller_mappings[0];
    assert_eq!(mapping.id, 9);
    assert_eq!(mapping.name, "Hat density");
    assert_eq!(mapping.source_kind, "cc");
    assert_eq!(mapping.source_channel, Some(3));
    assert_eq!(mapping.source_number, 74);
    assert_eq!(mapping.target_kind, "probability");
    assert_eq!(mapping.target_id, 1);
    assert_eq!(mapping.mode, "absolute");
    assert_eq!((mapping.minimum, mapping.maximum), (100, 900));
    assert!(mapping.enabled);
}

#[test]
fn ui_projection_exposes_effective_track_tuning_and_pitch_error() {
    let mut project = empty_project();
    project.tuning.scale.description = "Project tuning".into();
    let mut track_tuning = project.tuning.clone();
    track_tuning.scale.description = "Track-only tuning".into();
    track_tuning.scale.pitches[0].microcents = 150_000_000;
    project.tracks[0].tuning_override = Some(track_tuning.clone());
    project.tracks[0].route.tuning_output = liminal_tuning::TuningOutputMode::MpeLower {
        member_channels: 8,
        bend_range_semitones: 2,
    };
    project.validate().unwrap();

    let summary = ui_project(&project);
    assert_eq!(summary.tuning_description, "Project tuning");
    assert_eq!(summary.tracks[0].tuning_description, "Track-only tuning");
    assert_eq!(summary.tracks[0].tuning_output_mode, "mpe_lower");
    assert_eq!(summary.tracks[0].tuning_channel_count, 8);
    assert!(summary.tracks[0].has_tuning_override);

    let resolution =
        liminal_tuning::resolve_pitch(61, &track_tuning, &project.tracks[0].route.tuning_output)
            .unwrap();
    let pitch = crate::ui::ui_tuning_pitch(61, resolution);
    assert!(pitch.mapped);
    assert_eq!(pitch.scale_degree, Some(1));
    assert_eq!(pitch.pitch_bend, Some(10_240));
    assert_eq!(pitch.error_microcents, Some(0));
}

#[test]
fn ui_projection_exposes_scene_evolution_policy() {
    let mut project = empty_project();
    project.scenes[0].evolution_policy = EvolutionStatePolicy::Reset;
    let summary = ui_project(&project);
    assert_eq!(summary.scenes[0].evolution_policy, "reset");
}
#[test]
fn ui_projection_exposes_the_expanded_transform_catalog() {
    let make_node = |id, kind| TransformNode {
        id: TransformNodeId(id),
        enabled: true,
        input: TransformInput::Previous,
        condition: TransformCondition::Always,
        parameter: None,
        secondary_parameter: None,
        kind,
    };
    let mut project = empty_project();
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
            make_node(2, PatternTransformKind::Compress { factor_milli: 500 }),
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

    let summary = ui_project(&project);
    let nodes = &summary.pattern_transforms[0].nodes;
    assert_eq!(
        nodes.iter().map(|node| node.kind).collect::<Vec<_>>(),
        vec![
            "stretch",
            "compress",
            "mask",
            "flam",
            "repetition_velocity",
            "octave_displace",
            "pedal_tone",
            "pitch_class_mask",
        ]
    );
    assert_eq!((nodes[2].amount, nodes[2].secondary), (16, 0xaaaa));
    assert_eq!((nodes[3].amount, nodes[3].secondary), (18_000, 650));
    assert_eq!((nodes[7].amount, nodes[7].secondary), (0, 1_709));
}
#[test]
fn ui_projection_exposes_the_musical_transform_slice() {
    let make_node = |id, kind| TransformNode {
        id: TransformNodeId(id),
        enabled: true,
        input: TransformInput::Previous,
        condition: TransformCondition::Always,
        parameter: None,
        secondary_parameter: None,
        kind,
    };
    let mut project = empty_project();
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

    let nodes = &ui_project(&project).pattern_transforms[0].nodes;
    assert_eq!(
        nodes.iter().map(|node| node.kind).collect::<Vec<_>>(),
        vec![
            "stutter",
            "swing",
            "density_fill",
            "velocity_curve",
            "legato",
            "interval_remap"
        ]
    );
    assert_eq!((nodes[0].amount, nodes[0].secondary), (4, 1));
    assert_eq!((nodes[1].amount, nodes[1].secondary), (16, 600));
    assert_eq!(nodes[2].seed_offset, 22);
    assert_eq!((nodes[5].amount, nodes[5].secondary), (7, 5));
}
#[test]
fn ui_projection_exposes_shuffled_bag_and_maximum_leap() {
    let mut project = empty_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(801),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Every {
                period: 7,
                offset: 6,
            },
            parameter: Some(IntegerParameterPattern::ShuffledBag {
                values: vec![7, 9, 12],
                seed_offset: 81,
            }),
            secondary_parameter: None,
            kind: PatternTransformKind::LimitLeap {
                maximum_semitones: 9,
            },
        }],
    });
    project.validate().unwrap();

    let summary = ui_project(&project);
    let node = &summary.pattern_transforms[0].nodes[0];
    assert_eq!(node.kind, "limit_leap");
    assert_eq!(node.amount, 9);
    assert_eq!(node.parameter_mode, "shuffled_bag");
    assert_eq!(node.parameter_values, vec![7, 9, 12]);
    assert_eq!(node.parameter_seed_offset, 81);
    assert_eq!(node.condition_kind, "every");
    assert_eq!(node.condition_amount, 7);
    assert_eq!(node.condition_offset, 6);
}
#[test]
fn ui_projection_exposes_phrase_density_constraints() {
    let mut project = empty_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![TransformNode {
            id: TransformNodeId(802),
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
                seed_offset: 82,
            },
        }],
    });
    project.validate().unwrap();

    let summary = ui_project(&project);
    let node = &summary.pattern_transforms[0].nodes[0];
    assert_eq!(node.kind, "phrase_density");
    assert_eq!(node.amount, 250);
    assert_eq!(node.secondary, 8);
    assert_eq!(node.seed_offset, 82);
    assert_eq!(node.parameter_mode, "linear_ramp");
    assert_eq!(node.parameter_minimum, 250);
    assert_eq!(node.parameter_maximum, 1_000);
    assert_eq!(node.parameter_cycles, 7);
}
#[test]
fn grid_note_creation_preserves_exact_rational_position_and_is_transaction_safe() {
    let mut project = empty_project();
    let request = note_commands::NoteCreateAt {
        track_id: 1,
        start_numerator: 7,
        start_denominator: 12,
        duration_numerator: 1,
        duration_denominator: 12,
        pitch: 61,
        velocity: 93,
    };

    let inserted = note_commands::insert_note_at(&mut project, &request).unwrap();
    assert_eq!(inserted.start.numerator, 7);
    assert_eq!(inserted.start.denominator, 12);
    assert_eq!(inserted.duration.numerator, 1);
    assert_eq!(inserted.duration.denominator, 12);
    assert_eq!(inserted.pitch, 61);
    assert_eq!(inserted.velocity, 93);
    assert!(matches!(
        &project.tracks[0].patterns[0].events[0],
        Event::Note(note)
            if note.start == MusicalTime::new(7, 12).unwrap()
                && note.duration == MusicalTime::new(1, 12).unwrap()
                && note.provenance == Provenance::Authored
    ));
    project.validate().unwrap();

    let before = project.clone();
    assert!(
        note_commands::insert_note_at(&mut project, &request)
            .err()
            .expect("invalid grid note must return an error")
            .contains("already exists")
    );
    assert_eq!(project, before);
}

#[test]
fn grid_note_creation_rejects_invalid_bounds_without_mutating_project() {
    let mut project = empty_project();
    let before = project.clone();
    let invalid = note_commands::NoteCreateAt {
        track_id: 1,
        start_numerator: 4,
        start_denominator: 1,
        duration_numerator: 1,
        duration_denominator: 16,
        pitch: 64,
        velocity: 100,
    };

    assert!(
        note_commands::insert_note_at(&mut project, &invalid)
            .err()
            .expect("invalid grid note must return an error")
            .contains("before pattern length")
    );
    assert_eq!(project, before);
}

#[test]
fn ui_projection_exposes_exact_pattern_length_for_visual_editors() {
    let project = empty_project();
    let summary = ui_project(&project);
    assert_eq!(summary.tracks[0].patterns[0].length.numerator, 4);
    assert_eq!(summary.tracks[0].patterns[0].length.denominator, 1);
}

#[test]
fn ui_projection_exposes_structural_transform_pack_without_loss() {
    let mut project = empty_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(201),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::Crop { parts: 8, index: 3 },
            },
            TransformNode {
                id: TransformNodeId(202),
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
                id: TransformNodeId(203),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::EventRedistribute,
            },
            TransformNode {
                id: TransformNodeId(204),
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

    let projected = ui_project(&project);
    let nodes = &projected.pattern_transforms[0].nodes;
    assert_eq!(
        (nodes[0].kind, nodes[0].amount, nodes[0].secondary),
        ("crop", 8, 3)
    );
    assert_eq!(
        (nodes[1].kind, nodes[1].amount, nodes[1].secondary),
        ("polymetric_remap", 15, 16)
    );
    assert_eq!(
        (nodes[2].kind, nodes[2].amount, nodes[2].secondary),
        ("event_redistribute", 0, 0)
    );
    assert_eq!(
        (nodes[3].kind, nodes[3].amount, nodes[3].secondary),
        ("interlocking_complement", 16, 0xaaaa)
    );
}

#[test]
fn ui_projection_exposes_rhythm_transform_pack_without_loss() {
    let mut project = empty_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(401),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::EuclideanRedistribute {
                    pulses: 5,
                    steps: 13,
                },
            },
            TransformNode {
                id: TransformNodeId(402),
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
                id: TransformNodeId(403),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::TupletSubdivision {
                    notes: 5,
                    in_space_of: 4,
                },
            },
            TransformNode {
                id: TransformNodeId(404),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::PhraseBoundaryFill {
                    steps: 16,
                    count: 3,
                },
            },
        ],
    });
    project.validate().unwrap();

    let projected = ui_project(&project);
    let nodes = &projected.pattern_transforms[0].nodes;
    assert_eq!(
        (nodes[0].kind, nodes[0].amount, nodes[0].secondary),
        ("euclidean_redistribute", 5, 13)
    );
    assert_eq!(
        (nodes[1].kind, nodes[1].amount, nodes[1].secondary),
        ("euclidean_accent", 3, 8)
    );
    assert_eq!(
        (nodes[2].kind, nodes[2].amount, nodes[2].secondary),
        ("tuplet_subdivision", 5, 4)
    );
    assert_eq!(
        (nodes[3].kind, nodes[3].amount, nodes[3].secondary),
        ("phrase_boundary_fill", 16, 3)
    );
}

#[test]
fn ui_projection_exposes_dynamics_transform_pack_without_loss() {
    let mut project = empty_project();
    project.pattern_transforms.push(PatternTransformGraph {
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        nodes: vec![
            TransformNode {
                id: TransformNodeId(601),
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
                id: TransformNodeId(602),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::GhostDerive {
                    probability_milli: 375,
                    velocity_milli: 325,
                    seed_offset: u64::MAX,
                },
            },
            TransformNode {
                id: TransformNodeId(603),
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
                id: TransformNodeId(604),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::ReleaseShape { amount_milli: 600 },
            },
            TransformNode {
                id: TransformNodeId(605),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::VelocityArticulation {
                    threshold: 72,
                    gate_milli: 450,
                },
            },
        ],
    });
    project.validate().unwrap();

    let projected = ui_project(&project);
    let nodes = &projected.pattern_transforms[0].nodes;
    assert_eq!(
        (nodes[0].kind, nodes[0].amount, nodes[0].secondary),
        ("accent_map", 16, 0x1111)
    );
    assert_eq!(
        (nodes[1].kind, nodes[1].amount, nodes[1].secondary),
        ("ghost_derive", 375, 325)
    );
    assert_eq!(nodes[1].seed_offset, u64::MAX);
    assert_eq!((nodes[2].kind, nodes[2].amount), ("tie_adjacent", 25));
    assert_eq!((nodes[3].kind, nodes[3].amount), ("release_shape", 600));
    assert_eq!(
        (nodes[4].kind, nodes[4].amount, nodes[4].secondary),
        ("velocity_articulation", 72, 450)
    );
}

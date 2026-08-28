use super::*;
use liminal_core::{
    EventId, LinkSettings, MidiClockSlaveSettings, MidiRoute, PROJECT_SCHEMA_VERSION, PatternId,
    PatternTransformKind, Project, Provenance, Track, TrackId, TransformCondition, TransformInput,
    TransformNode, TuningDefinition, TuningOutputMode,
};

fn time(numerator: i64, denominator: u32) -> MusicalTime {
    MusicalTime::new(numerator, denominator).unwrap()
}

fn note(id: u64, start: MusicalTime, duration: MusicalTime, velocity: u8) -> NoteEvent {
    NoteEvent {
        id: EventId(id),
        start,
        duration,
        pitch: 59 + u8::try_from(id).unwrap(),
        velocity,
        release_velocity: None,
        channel: 0,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    }
}

fn pattern(notes: Vec<NoteEvent>) -> Pattern {
    Pattern {
        id: PatternId(12),
        name: "rhythm fixture".into(),
        length: time(1, 1),
        seed: 31,
        events: notes.into_iter().map(Event::Note).collect(),
    }
}

fn graph(kind: PatternTransformKind) -> PatternTransformGraph {
    PatternTransformGraph {
        track_id: TrackId(6),
        pattern_id: PatternId(12),
        nodes: vec![TransformNode {
            id: TransformNodeId(51),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: None,
            secondary_parameter: None,
            kind,
        }],
    }
}

fn evaluate(source: &Pattern, kind: PatternTransformKind) -> TransformEvaluation {
    evaluate_pattern_transforms(73, source, Some(&graph(kind)), 0).unwrap()
}

#[test]
fn euclidean_redistribution_uses_exact_cells_and_stable_reused_source_lineage() {
    let source = pattern(vec![
        note(1, time(1, 7), time(1, 4), 90),
        note(2, time(5, 7), time(1, 4), 100),
    ]);
    let first = evaluate(
        &source,
        PatternTransformKind::EuclideanRedistribute {
            pulses: 5,
            steps: 8,
        },
    );
    let replay = evaluate(
        &source,
        PatternTransformKind::EuclideanRedistribute {
            pulses: 5,
            steps: 8,
        },
    );
    assert_eq!(first, replay);
    assert_eq!(
        first
            .notes
            .iter()
            .map(|note| note.start)
            .collect::<Vec<_>>(),
        vec![time(0, 1), time(1, 4), time(1, 2), time(5, 8), time(7, 8)]
    );
    assert!(first.notes.iter().all(|note| note.duration == time(1, 8)));
    assert_eq!(
        first
            .explanations
            .iter()
            .map(|explanation| explanation.source_event_id)
            .collect::<Vec<_>>(),
        vec![1, 2, 1, 2, 1]
    );
    assert!(first.removed_explanations.is_empty());
}

#[test]
fn euclidean_accent_preserves_notes_and_redistribution_reports_unused_sources() {
    let source = pattern(
        (0..8)
            .map(|step| {
                note(
                    u64::try_from(step + 1).unwrap(),
                    time(step, 8),
                    time(1, 16),
                    80,
                )
            })
            .collect(),
    );
    let accented = evaluate(
        &source,
        PatternTransformKind::EuclideanAccent {
            pulses: 3,
            steps: 8,
        },
    );
    assert_eq!(accented.notes.len(), 8);
    assert_eq!(
        accented
            .notes
            .iter()
            .map(|note| note.velocity)
            .collect::<Vec<_>>(),
        vec![104, 80, 80, 104, 80, 80, 104, 80]
    );

    let redistributed = evaluate(
        &source,
        PatternTransformKind::EuclideanRedistribute {
            pulses: 3,
            steps: 8,
        },
    );
    assert_eq!(redistributed.notes.len(), 3);
    assert_eq!(redistributed.removed_explanations.len(), 5);
    assert!(
        redistributed
            .removed_explanations
            .iter()
            .all(|explanation| {
                explanation.steps.last().unwrap().kind == "euclidean_redistribute"
            })
    );
}

#[test]
fn tuplet_and_phrase_fill_are_exact_bounded_and_deterministic() {
    let tuplet_source = pattern(vec![note(1, time(0, 1), time(1, 4), 100)]);
    let tuplet = evaluate(
        &tuplet_source,
        PatternTransformKind::TupletSubdivision {
            notes: 3,
            in_space_of: 2,
        },
    );
    assert_eq!(
        tuplet
            .notes
            .iter()
            .map(|note| note.start)
            .collect::<Vec<_>>(),
        vec![time(0, 1), time(1, 6), time(1, 3)]
    );
    assert!(tuplet.notes.iter().all(|note| note.duration == time(1, 6)));
    assert_eq!(
        tuplet
            .explanations
            .iter()
            .map(|explanation| explanation.source_event_id)
            .collect::<Vec<_>>(),
        vec![1, 1, 1]
    );

    let fill_source = pattern(vec![
        note(1, time(0, 1), time(1, 8), 100),
        note(2, time(3, 4), time(1, 8), 110),
    ]);
    let fill = evaluate(
        &fill_source,
        PatternTransformKind::PhraseBoundaryFill { steps: 8, count: 3 },
    );
    let replay = evaluate(
        &fill_source,
        PatternTransformKind::PhraseBoundaryFill { steps: 8, count: 3 },
    );
    assert_eq!(fill, replay);
    assert_eq!(
        fill.notes.iter().map(|note| note.start).collect::<Vec<_>>(),
        vec![time(0, 1), time(5, 8), time(3, 4), time(7, 8)]
    );
    assert_eq!(fill.notes[1].velocity, 80);
    assert_eq!(fill.notes[3].velocity, 88);
}

#[test]
fn rhythm_pack_preview_freeze_save_and_reopen_are_equivalent() {
    let source = pattern(vec![
        note(1, time(0, 1), time(1, 8), 96),
        note(2, time(1, 2), time(1, 8), 112),
    ]);
    let graph = graph(PatternTransformKind::PhraseBoundaryFill { steps: 8, count: 3 });
    let preview = evaluate_pattern_transforms(73, &source, Some(&graph), 0).unwrap();
    let mut project = Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "rhythm freeze".into(),
        root_seed: 73,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: time(4, 1),
        tuning: TuningDefinition::default(),
        tracks: vec![Track {
            id: TrackId(6),
            name: "rhythm".into(),
            muted: false,
            tuning_override: None,
            route: MidiRoute {
                destination: "mock".into(),
                channel_override: None,
                latency_micros: 0,
                tuning_output: TuningOutputMode::default(),
            },
            active_pattern: source.id,
            patterns: vec![source],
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
        pattern_transforms: vec![graph],
        reusable_transform_graphs: Vec::new(),
        send_midi_clock: false,
        midi_clock_destination: None,
        midi_clock_slave: MidiClockSlaveSettings::default(),
        link: LinkSettings::default(),
        tension: Default::default(),
    };

    assert_eq!(
        crate::freeze_pattern_cycle(&mut project, TrackId(6), 0).unwrap(),
        preview.notes.len()
    );
    assert!(project.pattern_transforms.is_empty());
    let frozen = &project.tracks[0].patterns[0].events;
    assert_eq!(
        frozen.iter().map(Event::start).collect::<Vec<_>>(),
        preview
            .notes
            .iter()
            .map(|note| note.start)
            .collect::<Vec<_>>()
    );
    assert!(frozen.iter().all(|event| {
        matches!(event, Event::Note(note) if note.provenance == Provenance::Frozen)
    }));

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("rhythm-pack.liminal.json");
    crate::save_project(&path, &project).unwrap();
    assert_eq!(crate::load_project(&path).unwrap(), project);
}

#[test]
fn rhythm_parameter_patterns_drive_independent_pulse_and_grid_phrases() {
    let source = pattern(vec![
        note(1, time(0, 1), time(1, 8), 90),
        note(2, time(1, 2), time(1, 8), 100),
    ]);
    let graph = PatternTransformGraph {
        track_id: TrackId(6),
        pattern_id: source.id,
        nodes: vec![TransformNode {
            id: TransformNodeId(52),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![3, 5],
                looped: true,
            }),
            secondary_parameter: Some(IntegerParameterPattern::Sequence {
                values: vec![8, 13],
                looped: true,
            }),
            kind: PatternTransformKind::EuclideanRedistribute {
                pulses: 3,
                steps: 8,
            },
        }],
    };

    let first = evaluate_pattern_transforms(73, &source, Some(&graph), 0).unwrap();
    let second = evaluate_pattern_transforms(73, &source, Some(&graph), 1).unwrap();
    assert_eq!(first.notes.len(), 3);
    assert_eq!(second.notes.len(), 5);
    assert_eq!(first.traces[0].resolved_parameter, Some(3));
    assert_eq!(first.traces[0].resolved_secondary_parameter, Some(8));
    assert_eq!(second.traces[0].resolved_parameter, Some(5));
    assert_eq!(second.traces[0].resolved_secondary_parameter, Some(13));
    assert_eq!(
        second
            .notes
            .iter()
            .map(|note| note.start)
            .collect::<Vec<_>>(),
        vec![
            time(0, 1),
            time(3, 13),
            time(6, 13),
            time(8, 13),
            time(11, 13)
        ]
    );
}

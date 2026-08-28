use super::*;
use liminal_core::{
    EventId, LinkSettings, MidiClockSlaveSettings, MidiRoute, PROJECT_SCHEMA_VERSION, PatternId,
    PatternTransformKind, Project, Provenance, Track, TrackId, TransformCondition, TransformInput,
    TransformNode, TuningDefinition, TuningOutputMode,
};

fn time(numerator: i64, denominator: u32) -> MusicalTime {
    MusicalTime::new(numerator, denominator).unwrap()
}

fn note(id: u64, start: MusicalTime) -> NoteEvent {
    NoteEvent {
        id: EventId(id),
        start,
        duration: time(1, 16),
        pitch: 60 + u8::try_from(id).unwrap(),
        velocity: 100,
        release_velocity: None,
        channel: 0,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    }
}

fn pattern(starts: &[MusicalTime]) -> Pattern {
    Pattern {
        id: PatternId(9),
        name: "structural fixture".into(),
        length: time(1, 1),
        seed: 17,
        events: starts
            .iter()
            .enumerate()
            .map(|(index, start)| Event::Note(note(u64::try_from(index + 1).unwrap(), *start)))
            .collect(),
    }
}

fn evaluate(pattern: &Pattern, kind: PatternTransformKind) -> TransformEvaluation {
    let graph = PatternTransformGraph {
        track_id: TrackId(4),
        pattern_id: pattern.id,
        nodes: vec![TransformNode {
            id: TransformNodeId(3),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: None,
            secondary_parameter: None,
            kind,
        }],
    };
    evaluate_pattern_transforms(99, pattern, Some(&graph), 0).unwrap()
}

#[test]
fn crop_and_interlocking_complement_filter_exact_cells_with_removal_lineage() {
    let starts = (0..8).map(|index| time(index, 8)).collect::<Vec<_>>();
    let source = pattern(&starts);

    let crop = evaluate(&source, PatternTransformKind::Crop { parts: 4, index: 1 });
    assert_eq!(
        crop.notes.iter().map(|note| note.id.0).collect::<Vec<_>>(),
        vec![3, 4]
    );
    assert_eq!(crop.notes[0].start, time(1, 4));
    assert_eq!(crop.notes[1].start, time(3, 8));
    assert_eq!(crop.removed_explanations.len(), 6);
    assert!(
        crop.removed_explanations
            .iter()
            .all(|explanation| explanation.steps.last().unwrap().kind == "crop")
    );

    let complement = evaluate(
        &source,
        PatternTransformKind::InterlockingComplement {
            steps: 8,
            step_mask: 0b0101_0101,
        },
    );
    assert_eq!(
        complement
            .notes
            .iter()
            .map(|note| note.id.0)
            .collect::<Vec<_>>(),
        vec![2, 4, 6, 8]
    );
    assert_eq!(complement.removed_explanations.len(), 4);
}

#[test]
fn polymetric_remap_and_redistribution_preserve_exact_order_and_replay() {
    let source = pattern(&[time(0, 1), time(1, 3), time(2, 3)]);
    let remapped = evaluate(
        &source,
        PatternTransformKind::PolymetricRemap {
            source_steps: 3,
            target_steps: 2,
        },
    );
    assert_eq!(
        remapped
            .notes
            .iter()
            .map(|note| note.start)
            .collect::<Vec<_>>(),
        vec![time(0, 1), time(2, 9), time(4, 9)]
    );
    assert!(
        remapped
            .notes
            .iter()
            .all(|note| note.duration == time(1, 24))
    );

    let irregular = pattern(&[time(7, 8), time(1, 8), time(1, 2)]);
    let redistributed = evaluate(&irregular, PatternTransformKind::EventRedistribute);
    let replay = evaluate(&irregular, PatternTransformKind::EventRedistribute);
    assert_eq!(redistributed, replay);
    assert_eq!(
        redistributed
            .notes
            .iter()
            .map(|note| (note.id.0, note.start))
            .collect::<Vec<_>>(),
        vec![(2, time(0, 1)), (3, time(1, 3)), (1, time(2, 3))]
    );
}

#[test]
fn structural_transform_preview_freeze_save_and_reopen_are_equivalent() {
    let starts = (0..8).map(|index| time(index, 8)).collect::<Vec<_>>();
    let source = pattern(&starts);
    let graph = PatternTransformGraph {
        track_id: TrackId(4),
        pattern_id: source.id,
        nodes: vec![TransformNode {
            id: TransformNodeId(44),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: None,
            secondary_parameter: None,
            kind: PatternTransformKind::InterlockingComplement {
                steps: 8,
                step_mask: 0b0101_0101,
            },
        }],
    };
    let preview = evaluate_pattern_transforms(99, &source, Some(&graph), 0).unwrap();
    let mut project = Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "structural freeze".into(),
        root_seed: 99,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: time(4, 1),
        tuning: TuningDefinition::default(),
        tracks: vec![Track {
            id: TrackId(4),
            name: "interlock".into(),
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

    let count = crate::freeze_pattern_cycle(&mut project, TrackId(4), 0).unwrap();
    assert_eq!(count, preview.notes.len());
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
    let path = directory.path().join("structural-freeze.liminal.json");
    crate::save_project(&path, &project).unwrap();
    assert_eq!(crate::load_project(&path).unwrap(), project);
}

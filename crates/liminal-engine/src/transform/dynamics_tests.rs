use super::*;
use liminal_core::{
    EventId, LinkSettings, MidiClockSlaveSettings, MidiRoute, PROJECT_SCHEMA_VERSION, PatternId,
    PatternTransformKind, Project, Provenance, Track, TrackId, TransformCondition, TransformInput,
    TransformNode, TuningDefinition, TuningOutputMode,
};

fn time(numerator: i64, denominator: u32) -> MusicalTime {
    MusicalTime::new(numerator, denominator).unwrap()
}

fn note(id: u64, start: MusicalTime, duration: MusicalTime, pitch: u8, velocity: u8) -> NoteEvent {
    NoteEvent {
        id: EventId(id),
        start,
        duration,
        pitch,
        velocity,
        release_velocity: None,
        channel: 0,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    }
}

fn pattern(notes: Vec<NoteEvent>) -> Pattern {
    Pattern {
        id: PatternId(14),
        name: "dynamics fixture".into(),
        length: time(1, 1),
        seed: 41,
        events: notes.into_iter().map(Event::Note).collect(),
    }
}

fn graph(nodes: Vec<PatternTransformKind>) -> PatternTransformGraph {
    PatternTransformGraph {
        track_id: TrackId(7),
        pattern_id: PatternId(14),
        nodes: nodes
            .into_iter()
            .enumerate()
            .map(|(index, kind)| TransformNode {
                id: TransformNodeId(60 + u64::try_from(index).unwrap()),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind,
            })
            .collect(),
    }
}

fn evaluate(source: &Pattern, kind: PatternTransformKind) -> TransformEvaluation {
    evaluate_pattern_transforms(83, source, Some(&graph(vec![kind])), 0).unwrap()
}

#[test]
fn accent_map_changes_only_selected_exact_cells() {
    let source = pattern(
        (0..8)
            .map(|step| {
                note(
                    u64::try_from(step + 1).unwrap(),
                    time(step, 8),
                    time(1, 16),
                    60,
                    80,
                )
            })
            .collect(),
    );
    let accented = evaluate(
        &source,
        PatternTransformKind::AccentMap {
            steps: 8,
            step_mask: 0b0001_0001,
        },
    );
    assert_eq!(
        accented
            .notes
            .iter()
            .map(|note| note.velocity)
            .collect::<Vec<_>>(),
        vec![104, 80, 80, 80, 104, 80, 80, 80]
    );
}

#[test]
fn ghost_derivation_is_seeded_replayable_and_preserves_source_lineage() {
    let source = pattern(vec![note(1, time(1, 4), time(1, 4), 60, 100)]);
    let kind = PatternTransformKind::GhostDerive {
        probability_milli: 1_000,
        velocity_milli: 250,
        seed_offset: u64::MAX,
    };
    let first = evaluate(&source, kind.clone());
    let replay = evaluate(&source, kind);
    assert_eq!(first, replay);
    assert_eq!(first.notes.len(), 2);
    let ghost = first
        .notes
        .iter()
        .find(|note| note.id != EventId(1))
        .unwrap();
    assert_eq!(ghost.start, time(1, 4));
    assert_eq!(ghost.duration, time(1, 8));
    assert_eq!(ghost.velocity, 25);
    assert_eq!(ghost.timing_offset_micros, -20_000);
    assert_eq!(
        first
            .explanations
            .iter()
            .find(|explanation| explanation.event_id == ghost.id.0)
            .unwrap()
            .source_event_id,
        1
    );

    let disabled = evaluate(
        &source,
        PatternTransformKind::GhostDerive {
            probability_milli: 0,
            velocity_milli: 250,
            seed_offset: u64::MAX,
        },
    );
    assert_eq!(disabled.notes.len(), 1);
}

#[test]
fn ties_merge_only_eligible_equal_pitches_and_explain_removed_attacks() {
    let source = pattern(vec![
        note(1, time(0, 1), time(1, 4), 60, 90),
        note(2, time(1, 4), time(1, 4), 60, 92),
        note(3, time(5, 8), time(1, 8), 60, 94),
        note(4, time(1, 4), time(1, 8), 64, 96),
    ]);
    let tied = evaluate(
        &source,
        PatternTransformKind::TieAdjacent {
            maximum_gap_milli: 100,
        },
    );
    assert_eq!(tied.notes.len(), 3);
    let first = tied
        .notes
        .iter()
        .find(|note| note.id == EventId(1))
        .unwrap();
    assert_eq!(first.duration, time(1, 2));
    assert!(tied.notes.iter().any(|note| note.id == EventId(3)));
    assert!(tied.notes.iter().any(|note| note.id == EventId(4)));
    assert_eq!(tied.removed_explanations.len(), 1);
    assert_eq!(tied.removed_explanations[0].event_id, 2);
    assert_eq!(
        tied.removed_explanations[0].steps.last().unwrap().kind,
        "tie_adjacent"
    );
}

#[test]
fn release_and_velocity_articulation_are_composable_and_patternable() {
    let source = pattern(vec![
        note(1, time(0, 1), time(1, 2), 60, 60),
        note(2, time(1, 2), time(1, 2), 64, 100),
    ]);
    let chain = graph(vec![
        PatternTransformKind::ReleaseShape { amount_milli: 500 },
        PatternTransformKind::VelocityArticulation {
            threshold: 80,
            gate_milli: 500,
        },
    ]);
    let result = evaluate_pattern_transforms(83, &source, Some(&chain), 0).unwrap();
    assert_eq!(result.notes[0].release_velocity, Some(30));
    assert_eq!(result.notes[1].release_velocity, Some(50));
    assert_eq!(result.notes[0].duration, time(1, 4));
    assert_eq!(result.notes[1].duration, time(1, 2));

    let mut automated = graph(vec![PatternTransformKind::ReleaseShape { amount_milli: 0 }]);
    automated.nodes[0].parameter = Some(IntegerParameterPattern::Sequence {
        values: vec![0, 1_000],
        looped: true,
    });
    let quiet = evaluate_pattern_transforms(83, &source, Some(&automated), 0).unwrap();
    let natural = evaluate_pattern_transforms(83, &source, Some(&automated), 1).unwrap();
    assert_eq!(quiet.notes[0].release_velocity, Some(0));
    assert_eq!(natural.notes[0].release_velocity, Some(60));
    assert_eq!(natural.traces[0].resolved_parameter, Some(1_000));
}

#[test]
fn dynamics_pack_preview_freeze_save_and_reopen_are_equivalent() {
    let source = pattern(vec![
        note(1, time(0, 1), time(1, 4), 60, 100),
        note(2, time(1, 2), time(1, 4), 64, 112),
    ]);
    let graph = graph(vec![PatternTransformKind::GhostDerive {
        probability_milli: 1_000,
        velocity_milli: 300,
        seed_offset: 72,
    }]);
    let preview = evaluate_pattern_transforms(83, &source, Some(&graph), 0).unwrap();
    let mut project = Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: "dynamics freeze".into(),
        root_seed: 83,
        tempo_bpm: 120.0,
        loop_start: MusicalTime::ZERO,
        loop_end: time(4, 1),
        tuning: TuningDefinition::default(),
        tracks: vec![Track {
            id: TrackId(7),
            name: "dynamics".into(),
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
        crate::freeze_pattern_cycle(&mut project, TrackId(7), 0).unwrap(),
        preview.notes.len()
    );
    assert!(project.pattern_transforms.is_empty());
    let frozen = &project.tracks[0].patterns[0].events;
    assert_eq!(
        frozen
            .iter()
            .map(|event| (
                event.start(),
                match event {
                    Event::Note(note) => note.timing_offset_micros,
                    _ => 0,
                }
            ))
            .collect::<Vec<_>>(),
        preview
            .notes
            .iter()
            .map(|note| (note.start, note.timing_offset_micros))
            .collect::<Vec<_>>()
    );

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("dynamics-pack.liminal.json");
    crate::save_project(&path, &project).unwrap();
    assert_eq!(crate::load_project(&path).unwrap(), project);
}

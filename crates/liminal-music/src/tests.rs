use liminal_core::{
    DrumRoleLane, DrumRoleLaneId, DrumRoleProfile, HarmonyChord, HarmonyChordId, HarmonyLane,
    HarmonyLaneId, HarmonyTransition, MetricalAccent, MotifLane, MotifLaneId, MotifVariation,
    MotifVariationId, MotifVariationKind, PatternId, TensionSettings, TensionWeights, TrackId,
    VoiceLeadingSettings,
};
use liminal_time::MusicalTime;

use crate::{
    HarmonyRuntime, MotifRuntime, TensionAnalysisInput, TensionAttack, TensionFeature,
    TensionInputError, TensionMaterial, TensionReport, analyze_tension_material,
    evaluate_drum_role_cycle, evaluate_motif_variation,
};

fn time(numerator: i64, denominator: u32) -> MusicalTime {
    MusicalTime::new(numerator, denominator).unwrap()
}

fn material() -> TensionMaterial {
    TensionMaterial {
        attacks: vec![
            TensionAttack {
                position: MusicalTime::ZERO,
                pitch: 60,
                velocity: 32,
            },
            TensionAttack {
                position: time(1, 4),
                pitch: 66,
                velocity: 127,
            },
        ],
        controller_values: vec![127],
    }
}

fn input(cycle: u64) -> TensionAnalysisInput {
    TensionAnalysisInput {
        track_id: 1,
        cycle,
        current: material(),
        previous_attack_count: 2,
        phrase_reference: (cycle >= 4).then(|| material().attacks),
    }
}

fn value(report: &TensionReport, feature: TensionFeature) -> u16 {
    report
        .features
        .iter()
        .find(|entry| entry.feature == feature)
        .unwrap()
        .value_milli
}

#[test]
fn analysis_is_deterministic_and_reports_every_visible_feature() {
    let settings = TensionSettings::default();
    let first = analyze_tension_material(&settings, input(4)).unwrap();
    let second = analyze_tension_material(&settings, input(4)).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.features.len(), 10);
    assert_eq!(first.total_weight, 1_000);
    assert!(first.score_milli <= 1_000);
}

#[test]
fn analysis_exposes_chromatic_syncopated_and_controller_evidence() {
    let report = analyze_tension_material(&TensionSettings::default(), input(0)).unwrap();
    assert_eq!(value(&report, TensionFeature::Density), 125);
    assert_eq!(value(&report, TensionFeature::Syncopation), 375);
    assert_eq!(value(&report, TensionFeature::ChromaticAlteration), 500);
    assert_eq!(value(&report, TensionFeature::ControllerIntensity), 1_000);
    assert!(value(&report, TensionFeature::Dissonance) > 0);
}

#[test]
fn user_weights_transparently_define_the_score() {
    let settings = TensionSettings {
        weights: TensionWeights {
            density: 1_000,
            syncopation: 0,
            average_velocity: 0,
            register: 0,
            dissonance: 0,
            chromatic_alteration: 0,
            interval_size: 0,
            event_rate_acceleration: 0,
            phrase_instability: 0,
            controller_intensity: 0,
        },
        ..TensionSettings::default()
    };
    let report = analyze_tension_material(&settings, input(0)).unwrap();
    assert_eq!(report.score_milli, value(&report, TensionFeature::Density));
    assert_eq!(
        report
            .features
            .iter()
            .map(|entry| entry.contribution_milli)
            .sum::<u16>(),
        report.score_milli
    );
}

#[test]
fn phrase_and_acceleration_inputs_are_explicit_and_replayable() {
    let mut developed = input(4);
    developed.previous_attack_count = 1;
    developed.phrase_reference = Some(vec![TensionAttack {
        position: MusicalTime::ZERO,
        pitch: 60,
        velocity: 32,
    }]);
    let report = analyze_tension_material(&TensionSettings::default(), developed.clone()).unwrap();
    assert!(value(&report, TensionFeature::EventRateAcceleration) > 0);
    assert!(value(&report, TensionFeature::PhraseInstability) > 0);
    assert_eq!(
        analyze_tension_material(&TensionSettings::default(), developed).unwrap(),
        report
    );
}

#[test]
fn silent_material_has_zero_features() {
    let report = analyze_tension_material(
        &TensionSettings::default(),
        TensionAnalysisInput {
            track_id: 1,
            cycle: 0,
            current: TensionMaterial::default(),
            previous_attack_count: 0,
            phrase_reference: None,
        },
    )
    .unwrap();
    assert_eq!(report.score_milli, 0);
    assert!(report.features.iter().all(|entry| entry.value_milli == 0));
}

#[test]
fn invalid_settings_and_material_are_rejected() {
    let settings = TensionSettings {
        harmony_pitch_class_mask: 0,
        ..TensionSettings::default()
    };
    assert_eq!(
        analyze_tension_material(&settings, input(0)),
        Err(TensionInputError::InvalidSettings)
    );

    let mut invalid = input(0);
    invalid.current.controller_values = vec![128];
    assert_eq!(
        analyze_tension_material(&TensionSettings::default(), invalid),
        Err(TensionInputError::InvalidMidiValue)
    );
}
fn pitch_mask(pitches: &[u8]) -> u16 {
    pitches
        .iter()
        .fold(0_u16, |mask, pitch| mask | (1_u16 << pitch))
}

fn harmony_lane() -> HarmonyLane {
    let chords = vec![
        HarmonyChord {
            id: HarmonyChordId(1),
            symbol: "Dm9".into(),
            root_pitch_class: 2,
            pitch_class_mask: pitch_mask(&[0, 2, 4, 5, 9]),
            bass_pitch_class: None,
            tension_milli: 250,
        },
        HarmonyChord {
            id: HarmonyChordId(2),
            symbol: "Abmaj7#11".into(),
            root_pitch_class: 8,
            pitch_class_mask: pitch_mask(&[0, 2, 3, 7, 8]),
            bass_pitch_class: None,
            tension_milli: 450,
        },
        HarmonyChord {
            id: HarmonyChordId(3),
            symbol: "Eadd9/B".into(),
            root_pitch_class: 4,
            pitch_class_mask: pitch_mask(&[4, 6, 8, 11]),
            bass_pitch_class: Some(11),
            tension_milli: 750,
        },
    ];
    let mut transitions = Vec::new();
    for from in 1..=3 {
        for to in 1..=3 {
            if from != to {
                transitions.push(HarmonyTransition {
                    from: HarmonyChordId(from),
                    to: HarmonyChordId(to),
                    weight: if to == 2 { 8 } else { 5 },
                    minimum_tension_milli: 0,
                    maximum_tension_milli: 1_000,
                });
            }
        }
    }
    HarmonyLane {
        id: HarmonyLaneId(1),
        name: "Non-functional three-chord field".into(),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        initial_chord: HarmonyChordId(1),
        chords,
        transitions,
        steps_per_cycle: 3,
        tension_curve: vec![250, 700, 450],
        tension_feedback: liminal_core::HarmonyTensionFeedback::Disabled,
        recent_history_capacity: 4,
        recent_history_penalty: 300,
        seed_offset: 77,
        velocity: 84,
        channel: 0,
        gate_milli: 900,
        lock_to_project_key: true,
        voice_leading: VoiceLeadingSettings::default(),
        enabled: true,
    }
}

#[test]
fn harmony_graph_replays_nonfunctional_progression_and_exposes_ranking() {
    let lane = harmony_lane();
    let mut first = HarmonyRuntime::new(91, &lane);
    let mut second = HarmonyRuntime::new(91, &lane);
    let cycles = (0..16)
        .map(|cycle| first.resolve_cycle(&lane, cycle).unwrap())
        .collect::<Vec<_>>();
    let replay = (0..16)
        .map(|cycle| second.resolve_cycle(&lane, cycle).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(cycles, replay);
    assert!(cycles.iter().flat_map(|cycle| &cycle.steps).all(|step| {
        !step.candidates.is_empty()
            && step
                .candidates
                .iter()
                .all(|candidate| candidate.effective_weight > 0)
    }));
    let ids = cycles
        .iter()
        .flat_map(|cycle| cycle.steps.iter().map(|step| step.selected_chord_id))
        .collect::<Vec<_>>();
    assert!(ids.windows(2).all(|pair| pair[0] != pair[1]));
}

#[test]
fn voice_leading_obeys_range_spacing_slash_bass_and_bounded_leaps() {
    let lane = harmony_lane();
    let mut runtime = HarmonyRuntime::new(7, &lane);
    let cycles = (0..24)
        .map(|cycle| runtime.resolve_cycle(&lane, cycle).unwrap())
        .collect::<Vec<_>>();
    for step in cycles.iter().flat_map(|cycle| &cycle.steps) {
        assert_eq!(step.pitches.len(), 4);
        assert!(step.pitches.iter().all(|pitch| (48..=84).contains(pitch)));
        assert!(
            step.pitches
                .windows(2)
                .all(|pair| { (3..=12).contains(&pair[1].saturating_sub(pair[0])) })
        );
        if step.selected_chord_id == 3 {
            assert_eq!(step.pitches[0] % 12, 11);
        }
    }
    for pair in cycles
        .iter()
        .flat_map(|cycle| &cycle.steps)
        .map(|step| &step.pitches)
        .collect::<Vec<_>>()
        .windows(2)
    {
        assert!(
            pair[0]
                .iter()
                .zip(pair[1])
                .all(|(before, after)| before.abs_diff(*after) <= 12)
        );
    }
}

#[test]
fn explicit_tension_ranges_filter_candidates_before_seeded_choice() {
    let mut lane = harmony_lane();
    lane.steps_per_cycle = 2;
    lane.tension_curve = vec![200, 800];
    lane.transitions = vec![
        HarmonyTransition {
            from: HarmonyChordId(1),
            to: HarmonyChordId(2),
            weight: 1,
            minimum_tension_milli: 0,
            maximum_tension_milli: 400,
        },
        HarmonyTransition {
            from: HarmonyChordId(1),
            to: HarmonyChordId(3),
            weight: 1,
            minimum_tension_milli: 401,
            maximum_tension_milli: 1_000,
        },
        HarmonyTransition {
            from: HarmonyChordId(2),
            to: HarmonyChordId(1),
            weight: 1,
            minimum_tension_milli: 0,
            maximum_tension_milli: 1_000,
        },
        HarmonyTransition {
            from: HarmonyChordId(3),
            to: HarmonyChordId(1),
            weight: 1,
            minimum_tension_milli: 0,
            maximum_tension_milli: 1_000,
        },
    ];
    let cycle = HarmonyRuntime::new(1, &lane)
        .resolve_cycle(&lane, 0)
        .unwrap();
    assert_eq!(cycle.steps[0].selected_chord_id, 1);
    assert_eq!(cycle.steps[1].selected_chord_id, 3);
    assert_eq!(cycle.steps[1].candidates.len(), 1);
}

#[test]
fn different_seeds_change_details_without_replacing_chord_identity() {
    let lane = harmony_lane();
    let render = |seed| {
        let mut runtime = HarmonyRuntime::new(seed, &lane);
        (0..32)
            .flat_map(|cycle| {
                runtime
                    .resolve_cycle(&lane, cycle)
                    .unwrap()
                    .steps
                    .into_iter()
                    .map(|step| step.selected_chord_id)
            })
            .collect::<Vec<_>>()
    };
    let first = render(10);
    let second = render(11);
    assert_eq!(first[0], 1);
    assert_eq!(second[0], 1);
    assert_ne!(first, second);
    assert!(first.iter().chain(&second).all(|id| (1..=3).contains(id)));
}

#[test]
fn runtime_rewind_reconstructs_the_exact_bounded_history() {
    let lane = harmony_lane();
    let mut runtime = HarmonyRuntime::new(44, &lane);
    let _ = runtime.resolve_cycle(&lane, 12).unwrap();
    let rewound = runtime.resolve_cycle(&lane, 3).unwrap();
    let fresh = HarmonyRuntime::new(44, &lane)
        .resolve_cycle(&lane, 3)
        .unwrap();
    assert_eq!(rewound, fresh);
    assert!(
        rewound
            .steps
            .iter()
            .flat_map(|step| &step.candidates)
            .all(|candidate| { candidate.recent_occurrences <= lane.recent_history_capacity })
    );
}

fn motif_lane() -> MotifLane {
    let kinds = vec![
        MotifVariationKind::ExactRepeat,
        MotifVariationKind::Transpose { semitones: 7 },
        MotifVariationKind::RhythmicDisplacement { offset: time(1, 8) },
        MotifVariationKind::IntervalScale {
            numerator: 2,
            denominator: 1,
        },
        MotifVariationKind::ContourRemap { span_semitones: 9 },
        MotifVariationKind::Fragment {
            start_attack: 1,
            attack_count: 2,
        },
        MotifVariationKind::Completion { attack_count: 3 },
        MotifVariationKind::Answer {
            transpose: 5,
            invert_contour: true,
        },
        MotifVariationKind::OrnamentInsertion {
            every_attacks: 2,
            interval: 1,
        },
        MotifVariationKind::CadenceAdjustment {
            target_pitch_class: 2,
        },
    ];
    MotifLane {
        id: MotifLaneId(9),
        name: "Question and answer".into(),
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
        variations: kinds
            .into_iter()
            .enumerate()
            .map(|(index, kind)| MotifVariation {
                id: MotifVariationId(u64::try_from(index + 1).unwrap()),
                name: format!("Variation {}", index + 1),
                weight: 100,
                kind,
            })
            .collect(),
        minimum_identity_milli: 350,
        recent_history_capacity: 6,
        recent_history_penalty: 220,
        seed_offset: 77,
        channel: 1,
        enabled: true,
    }
}

#[test]
fn every_motif_operation_preserves_explicit_identity_scale_range_and_leap_constraints() {
    let lane = motif_lane();
    for variation in &lane.variations {
        let (attacks, identity) =
            evaluate_motif_variation(&lane, variation.id, time(1, 1)).unwrap();
        assert!(
            identity >= lane.minimum_identity_milli,
            "{}",
            variation.name
        );
        assert!(!attacks.is_empty());
        assert!(attacks.iter().all(|attack| {
            (lane.lowest_note..=lane.highest_note).contains(&attack.pitch)
                && lane.scale_pitch_class_mask & (1_u16 << (attack.pitch % 12)) != 0
        }));
        assert!(
            attacks
                .windows(2)
                .all(|pair| { pair[0].pitch.abs_diff(pair[1].pitch) <= lane.maximum_leap })
        );
    }
}

#[test]
fn motif_runtime_is_seed_scoped_deterministic_inspectable_and_rewindable() {
    let lane = motif_lane();
    let resolve = |seed| {
        let mut runtime = MotifRuntime::new(seed, &lane);
        (0..24)
            .map(|cycle| runtime.resolve_cycle(&lane, time(1, 1), cycle).unwrap())
            .collect::<Vec<_>>()
    };
    let first = resolve(22);
    assert_eq!(first, resolve(22));
    assert_ne!(
        first
            .iter()
            .map(|cycle| cycle.selected_variation_id)
            .collect::<Vec<_>>(),
        resolve(23)
            .iter()
            .map(|cycle| cycle.selected_variation_id)
            .collect::<Vec<_>>()
    );
    assert!(first.iter().all(|cycle| {
        cycle.identity_milli >= lane.minimum_identity_milli
            && cycle.candidates.len() == lane.variations.len()
            && cycle.candidates.iter().all(|candidate| {
                candidate.effective_weight > 0
                    && candidate.recent_occurrences <= lane.recent_history_capacity
            })
    }));

    let mut runtime = MotifRuntime::new(22, &lane);
    let _ = runtime.resolve_cycle(&lane, time(1, 1), 20).unwrap();
    assert_eq!(
        runtime.resolve_cycle(&lane, time(1, 1), 4).unwrap(),
        first[4]
    );
}

fn drum_role_fixture(role: DrumRoleProfile) -> DrumRoleLane {
    DrumRoleLane {
        id: DrumRoleLaneId(17),
        name: format!("{role:?}"),
        track_id: TrackId(1),
        pattern_id: PatternId(1),
        role,
        pitch: match role {
            DrumRoleProfile::Anchor => 36,
            DrumRoleProfile::Backbeat => 38,
            DrumRoleProfile::Subdivision => 42,
            DrumRoleProfile::Ghost => 40,
            DrumRoleProfile::Ornament => 46,
            DrumRoleProfile::Fill => 45,
            DrumRoleProfile::CounterRhythm => 37,
            DrumRoleProfile::Texture => 51,
        },
        channel: 9,
        allowed_subdivisions: vec![8, 12, 16],
        metrical_accents: vec![
            MetricalAccent {
                position: time(0, 1),
                strength_milli: 1_000,
            },
            MetricalAccent {
                position: time(1, 1),
                strength_milli: 700,
            },
            MetricalAccent {
                position: time(2, 1),
                strength_milli: 850,
            },
            MetricalAccent {
                position: time(3, 1),
                strength_milli: 700,
            },
        ],
        allow_tuplets: true,
        minimum_onsets: 2,
        maximum_onsets: 10,
        desired_density_milli: 360,
        syncopation_milli: 420,
        regularity_milli: 650,
        burstiness_milli: 280,
        rest_preference_milli: 240,
        phrase_cycles: 4,
        minimum_velocity: 48,
        maximum_velocity: 118,
        duration: time(1, 8),
        ratchet_maximum: 3,
        seed_offset: 33,
        enabled: true,
    }
}

#[test]
fn every_drum_role_is_bounded_inspectable_and_musically_distinct() {
    let roles = [
        DrumRoleProfile::Anchor,
        DrumRoleProfile::Backbeat,
        DrumRoleProfile::Subdivision,
        DrumRoleProfile::Ghost,
        DrumRoleProfile::Ornament,
        DrumRoleProfile::Fill,
        DrumRoleProfile::CounterRhythm,
        DrumRoleProfile::Texture,
    ];
    let mut signatures = std::collections::BTreeSet::new();
    for role in roles {
        let lane = drum_role_fixture(role);
        let cycle = evaluate_drum_role_cycle(91, &lane, time(4, 1), 3).unwrap();
        assert!((lane.minimum_onsets..=lane.maximum_onsets).contains(&cycle.actual_onsets));
        assert_eq!(usize::from(cycle.actual_onsets), cycle.hits.len());
        assert_eq!(
            cycle
                .candidates
                .iter()
                .filter(|candidate| candidate.selected)
                .count(),
            cycle.hits.len()
        );
        assert!(cycle.confidence_milli <= 1_000);
        assert!(
            cycle
                .hits
                .windows(2)
                .all(|pair| pair[0].start < pair[1].start)
        );
        assert!(cycle.hits.iter().all(|hit| {
            hit.start >= MusicalTime::ZERO
                && hit.start < time(4, 1)
                && (lane.minimum_velocity..=lane.maximum_velocity).contains(&hit.velocity)
                && (1..=lane.ratchet_maximum).contains(&hit.ratchet_count)
        }));
        signatures.insert(cycle.hits.iter().map(|hit| hit.start).collect::<Vec<_>>());
    }
    assert!(
        signatures.len() >= 6,
        "role profiles must not collapse to one rhythm"
    );
}

#[test]
fn drum_role_seed_replay_and_phrase_fill_are_exact() {
    let lane = drum_role_fixture(DrumRoleProfile::Texture);
    let first = (0..16)
        .map(|cycle| evaluate_drum_role_cycle(71, &lane, time(4, 1), cycle).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        first,
        (0..16)
            .map(|cycle| evaluate_drum_role_cycle(71, &lane, time(4, 1), cycle).unwrap())
            .collect::<Vec<_>>()
    );
    assert_ne!(
        first,
        (0..16)
            .map(|cycle| evaluate_drum_role_cycle(72, &lane, time(4, 1), cycle).unwrap())
            .collect::<Vec<_>>()
    );

    let fill = drum_role_fixture(DrumRoleProfile::Fill);
    let early = evaluate_drum_role_cycle(71, &fill, time(4, 1), 0).unwrap();
    let phrase_end = evaluate_drum_role_cycle(71, &fill, time(4, 1), 3).unwrap();
    assert!(early.actual_onsets <= fill.minimum_onsets + 1);
    assert_eq!(phrase_end.actual_onsets, fill.maximum_onsets);
    assert!(phrase_end.actual_density_milli > early.actual_density_milli);
}

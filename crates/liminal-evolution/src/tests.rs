use liminal_core::{
    EvolutionLane, EvolutionLaneId, EvolutionOperator, EvolutionTarget, ProceduralLaneId,
};

use super::*;

fn definition() -> EvolutionLane {
    EvolutionLane {
        id: EvolutionLaneId(1),
        name: "Density memory".into(),
        procedural_lane_id: ProceduralLaneId(7),
        target: EvolutionTarget::PulseCount,
        initial_value: 2,
        minimum: 1,
        maximum: 8,
        history_capacity: 4,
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
    }
}

#[test]
fn accumulator_forces_and_holds_a_sparse_recovery_cycle() {
    let definition = definition();
    let values = (0..=9)
        .map(|cycle| evaluate_at(42, &definition, cycle).value)
        .collect::<Vec<_>>();

    assert_eq!(values, vec![2, 3, 4, 5, 6, 1, 1, 2, 3, 4]);
}

#[test]
fn history_is_bounded_and_rewind_replays_exactly() {
    let definition = definition();
    let mut state = EvolutionState::new(42, &definition);
    state.advance_to(256);
    let first = state.snapshot();
    assert_eq!(first.recent_values.len(), 4);

    state.advance_to(12);
    let rewound = state.snapshot();
    assert_eq!(rewound, evaluate_at(42, &definition, 12));
}

#[test]
fn seeded_walk_is_deterministic_seed_scoped_and_home_biased() {
    let mut definition = definition();
    definition.operators = vec![EvolutionOperator::SeededRandomWalk {
        maximum_step: 2,
        inertia_milli: 650,
        home: 4,
        home_pull_milli: 500,
        seed_offset: 9,
    }];
    let sequence = |seed| {
        (0..256)
            .map(|cycle| evaluate_at(seed, &definition, cycle).value)
            .collect::<Vec<_>>()
    };

    let first = sequence(99);
    assert_eq!(first, sequence(99));
    assert_ne!(first, sequence(100));
    assert!(first.iter().all(|value| (1..=8).contains(value)));
}

fn urn_definition() -> EvolutionLane {
    EvolutionLane {
        id: EvolutionLaneId(9),
        name: "Fatiguing density choices".into(),
        procedural_lane_id: ProceduralLaneId(7),
        target: EvolutionTarget::PulseCount,
        initial_value: 2,
        minimum: 0,
        maximum: 8,
        history_capacity: 16,
        phase_offset_cycles: 0,
        operators: vec![EvolutionOperator::WeightedUrn {
            values: vec![2, 5, 8],
            weights: vec![10, 3, 1],
            fatigue_milli: 900,
            recovery_milli: 100,
            seed_offset: 17,
        }],
        enabled: true,
    }
}

#[test]
fn weighted_urn_fatigues_selected_choices_recovers_others_and_rewinds_exactly() {
    let definition = urn_definition();
    let mut state = EvolutionState::new(73, &definition);
    state.advance_to(1);
    let first = state.snapshot();
    let selected = [2, 5, 8]
        .iter()
        .position(|value| *value == first.value)
        .unwrap();
    let bases = [10_000_u64, 3_000, 1_000];
    assert!(first.urn_effective_weights[selected] < bases[selected]);
    assert!(
        first
            .urn_effective_weights
            .iter()
            .enumerate()
            .all(|(index, weight)| *weight >= 1 && *weight <= bases[index])
    );

    let mut observed_recovery = false;
    let mut previous = first;
    for cycle in 2..=64 {
        state.advance_to(cycle);
        let current = state.snapshot();
        let current_selected = [2, 5, 8]
            .iter()
            .position(|value| *value == current.value)
            .unwrap();
        if current_selected != selected
            && current.urn_effective_weights[selected] > previous.urn_effective_weights[selected]
        {
            observed_recovery = true;
        }
        assert!([2, 5, 8].contains(&current.value));
        assert!(
            current
                .urn_effective_weights
                .iter()
                .enumerate()
                .all(|(index, weight)| *weight >= 1 && *weight <= bases[index])
        );
        previous = current;
    }
    assert!(observed_recovery);

    let at_sixty_four = state.snapshot();
    state.advance_to(8);
    assert_eq!(state.snapshot(), evaluate_at(73, &definition, 8));
    state.advance_to(64);
    assert_eq!(state.snapshot(), at_sixty_four);
}

#[test]
fn weighted_urn_is_seed_scoped_and_long_run_memory_stays_bounded() {
    let definition = urn_definition();
    let sequence = |seed| {
        (0..256)
            .map(|cycle| evaluate_at(seed, &definition, cycle).value)
            .collect::<Vec<_>>()
    };
    let first = sequence(91);
    assert_eq!(first, sequence(91));
    assert_ne!(first, sequence(92));
    assert!(first.iter().all(|value| [2, 5, 8].contains(value)));
    let snapshot = evaluate_at(91, &definition, 4_096);
    assert_eq!(snapshot.recent_values.len(), 16);
    assert_eq!(snapshot.urn_effective_weights.len(), 3);
}

#[test]
fn runtime_resolves_independent_typed_targets() {
    let pulse = definition();
    let mut probability = pulse.clone();
    probability.id = EvolutionLaneId(2);
    probability.target = EvolutionTarget::ProbabilityMilli;
    probability.initial_value = 500;
    probability.minimum = 0;
    probability.maximum = 1_000;
    probability.operators = vec![EvolutionOperator::Accumulate {
        amount: 100,
        every_cycles: 2,
    }];
    let mut runtime = EvolutionRuntime::new(42, [&pulse, &probability]);

    let values = runtime.resolve_lane(ProceduralLaneId(7), 4);

    assert_eq!(values.pulse_count, Some(6));
    assert_eq!(values.probability_milli, Some(700));
    assert_eq!(values.ratchet_count, None);
}

fn trajectory_definition(operator: EvolutionOperator, initial_value: i32) -> EvolutionLane {
    EvolutionLane {
        id: EvolutionLaneId(21),
        name: "Directed trajectory".into(),
        procedural_lane_id: ProceduralLaneId(7),
        target: EvolutionTarget::PulseCount,
        initial_value,
        minimum: 0,
        maximum: 8,
        history_capacity: 8,
        phase_offset_cycles: 0,
        operators: vec![operator],
        enabled: true,
    }
}

#[test]
fn approach_and_retreat_are_directed_bounded_and_cycle_gated() {
    let approach = trajectory_definition(
        EvolutionOperator::ApproachTarget {
            target: 5,
            amount: 2,
            every_cycles: 2,
        },
        1,
    );
    let approach_values = (0..=6)
        .map(|cycle| evaluate_at(5, &approach, cycle).value)
        .collect::<Vec<_>>();
    assert_eq!(approach_values, vec![1, 1, 3, 3, 5, 5, 5]);

    let retreat = trajectory_definition(
        EvolutionOperator::RetreatFromTarget {
            target: 4,
            amount: 2,
            every_cycles: 1,
        },
        4,
    );
    let retreat_values = (0..=4)
        .map(|cycle| evaluate_at(5, &retreat, cycle).value)
        .collect::<Vec<_>>();
    assert_eq!(retreat_values, vec![4, 6, 8, 8, 8]);
}

#[test]
fn bounded_oscillation_reflects_without_endpoint_dwell_and_rewinds() {
    let definition = trajectory_definition(
        EvolutionOperator::Oscillate {
            lower: 2,
            upper: 8,
            amount: 3,
            every_cycles: 1,
        },
        2,
    );
    let expected = vec![2, 5, 8, 5, 2, 5, 8];
    let actual = (0..=6)
        .map(|cycle| evaluate_at(77, &definition, cycle).value)
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);

    let mut state = EvolutionState::new(77, &definition);
    state.advance_to(64);
    state.advance_to(6);
    assert_eq!(state.snapshot(), evaluate_at(77, &definition, 6));
}

#[test]
fn rise_then_reset_creates_a_repeatable_saw_trajectory() {
    let definition = trajectory_definition(
        EvolutionOperator::RiseThenReset {
            amount: 2,
            every_cycles: 1,
            reset_at: 8,
            reset_to: 1,
        },
        2,
    );
    let actual = (0..=8)
        .map(|cycle| evaluate_at(99, &definition, cycle).value)
        .collect::<Vec<_>>();
    assert_eq!(actual, vec![2, 4, 6, 1, 3, 5, 7, 1, 3]);
    assert_eq!(
        actual,
        (0..=8)
            .map(|cycle| evaluate_at(99, &definition, cycle).value)
            .collect::<Vec<_>>()
    );
}

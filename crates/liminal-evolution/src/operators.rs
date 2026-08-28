use liminal_core::{EvolutionLane, EvolutionOperator, derive_seed};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OperatorMemory {
    pub(crate) previous_step: i32,
    pub(crate) consecutive_cycles: u16,
    pub(crate) recovery_remaining: u16,
    pub(crate) urn_weights: Vec<u64>,
    oscillation_direction: i8,
}

impl OperatorMemory {
    pub(crate) fn new(operator: &EvolutionOperator) -> Self {
        Self {
            previous_step: 0,
            consecutive_cycles: 0,
            recovery_remaining: 0,
            urn_weights: match operator {
                EvolutionOperator::WeightedUrn { weights, .. } => weights
                    .iter()
                    .map(|weight| u64::from(*weight).saturating_mul(1_000))
                    .collect(),
                _ => Vec::new(),
            },
            oscillation_direction: 1,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OperatorScope<'a> {
    pub(crate) root_seed: u64,
    pub(crate) definition: &'a EvolutionLane,
    pub(crate) cycle_index: u64,
    pub(crate) operator_index: usize,
}

pub(crate) fn apply(
    operator: &EvolutionOperator,
    value: i32,
    memory: &mut OperatorMemory,
    scope: OperatorScope<'_>,
) -> i32 {
    let minimum = scope.definition.minimum;
    let maximum = scope.definition.maximum;
    let next = match operator {
        EvolutionOperator::Accumulate {
            amount,
            every_cycles,
        } if eligible(scope.cycle_index, *every_cycles) => value.saturating_add(*amount),
        EvolutionOperator::SeededRandomWalk {
            maximum_step,
            inertia_milli,
            home,
            home_pull_milli,
            seed_offset,
        } => seeded_random_walk(
            value,
            memory,
            scope,
            *maximum_step,
            *inertia_milli,
            *home,
            *home_pull_milli,
            *seed_offset,
        ),
        EvolutionOperator::WeightedUrn {
            values,
            weights,
            fatigue_milli,
            recovery_milli,
            seed_offset,
        } => weighted_urn(
            value,
            memory,
            scope,
            values,
            weights,
            *fatigue_milli,
            *recovery_milli,
            *seed_offset,
        ),
        EvolutionOperator::ApproachTarget {
            target,
            amount,
            every_cycles,
        } if eligible(scope.cycle_index, *every_cycles) => {
            move_toward(value, *target, i32::from(*amount))
        }
        EvolutionOperator::RetreatFromTarget {
            target,
            amount,
            every_cycles,
        } if eligible(scope.cycle_index, *every_cycles) => {
            move_away(value, *target, i32::from(*amount), minimum, maximum)
        }
        EvolutionOperator::Oscillate {
            lower,
            upper,
            amount,
            every_cycles,
        } if eligible(scope.cycle_index, *every_cycles) => {
            oscillate(value, memory, *lower, *upper, i32::from(*amount))
        }
        EvolutionOperator::RiseThenReset {
            amount,
            every_cycles,
            reset_at,
            reset_to,
        } if eligible(scope.cycle_index, *every_cycles) => {
            let risen = value.saturating_add(i32::from(*amount));
            if risen >= *reset_at { *reset_to } else { risen }
        }
        _ => value,
    }
    .clamp(minimum, maximum);

    memory.previous_step = next.saturating_sub(value);
    next
}

fn eligible(cycle_index: u64, every_cycles: u16) -> bool {
    cycle_index.is_multiple_of(u64::from(every_cycles))
}

fn move_toward(value: i32, target: i32, amount: i32) -> i32 {
    match value.cmp(&target) {
        std::cmp::Ordering::Less => value.saturating_add(amount).min(target),
        std::cmp::Ordering::Greater => value.saturating_sub(amount).max(target),
        std::cmp::Ordering::Equal => value,
    }
}

fn move_away(value: i32, target: i32, amount: i32, minimum: i32, maximum: i32) -> i32 {
    match value.cmp(&target) {
        std::cmp::Ordering::Less => value.saturating_sub(amount),
        std::cmp::Ordering::Greater => value.saturating_add(amount),
        std::cmp::Ordering::Equal => {
            if target.saturating_sub(minimum) > maximum.saturating_sub(target) {
                value.saturating_sub(amount)
            } else {
                value.saturating_add(amount)
            }
        }
    }
}

fn oscillate(value: i32, memory: &mut OperatorMemory, lower: i32, upper: i32, amount: i32) -> i32 {
    let value = value.clamp(lower, upper);
    let direction = if value >= upper {
        -1
    } else if value <= lower {
        1
    } else {
        memory.oscillation_direction
    };
    let mut next = value.saturating_add(amount.saturating_mul(i32::from(direction)));
    if next >= upper {
        next = upper.saturating_sub(next.saturating_sub(upper));
        memory.oscillation_direction = -1;
    } else if next <= lower {
        next = lower.saturating_add(lower.saturating_sub(next));
        memory.oscillation_direction = 1;
    } else {
        memory.oscillation_direction = direction;
    }
    next.clamp(lower, upper)
}

#[allow(clippy::too_many_arguments)]
fn seeded_random_walk(
    value: i32,
    memory: &OperatorMemory,
    scope: OperatorScope<'_>,
    maximum_step: u16,
    inertia_milli: u16,
    home: i32,
    home_pull_milli: u16,
    seed_offset: u64,
) -> i32 {
    let inertia_roll = random(scope, seed_offset, b"inertia") % 1_000;
    let home_roll = random(scope, seed_offset, b"home") % 1_000;
    let mut delta = if memory.previous_step != 0 && inertia_roll < u64::from(inertia_milli) {
        memory.previous_step
    } else {
        let width = u64::from(maximum_step).saturating_mul(2).saturating_add(1);
        i32::try_from(random(scope, seed_offset, b"step") % width).unwrap_or(0)
            - i32::from(maximum_step)
    };
    if home_roll < u64::from(home_pull_milli) {
        delta = match value.cmp(&home) {
            std::cmp::Ordering::Less => delta.abs().max(1),
            std::cmp::Ordering::Greater => -delta.abs().max(1),
            std::cmp::Ordering::Equal => delta,
        };
    }
    value.saturating_add(delta)
}

#[allow(clippy::too_many_arguments)]
fn weighted_urn(
    value: i32,
    memory: &mut OperatorMemory,
    scope: OperatorScope<'_>,
    values: &[i32],
    weights: &[u16],
    fatigue_milli: u16,
    recovery_milli: u16,
    seed_offset: u64,
) -> i32 {
    let roll = random(scope, seed_offset, b"weighted-urn");
    for (current, base) in memory.urn_weights.iter_mut().zip(weights) {
        let base = u64::from(*base).saturating_mul(1_000);
        let distance = base.saturating_sub(*current);
        let recovered = distance
            .saturating_mul(u64::from(recovery_milli))
            .saturating_add(999)
            / 1_000;
        *current = current.saturating_add(recovered).min(base);
    }
    let total = memory
        .urn_weights
        .iter()
        .fold(0_u64, |sum, weight| sum.saturating_add(*weight));
    if total == 0 || values.len() != memory.urn_weights.len() {
        return value;
    }
    let mut ticket = roll % total;
    let mut selected = 0;
    for (index, weight) in memory.urn_weights.iter().enumerate() {
        if ticket < *weight {
            selected = index;
            break;
        }
        ticket = ticket.saturating_sub(*weight);
    }
    memory.urn_weights[selected] = memory.urn_weights[selected]
        .saturating_mul(u64::from(1_000_u16.saturating_sub(fatigue_milli)))
        / 1_000;
    memory.urn_weights[selected] = memory.urn_weights[selected].max(1);
    values[selected]
}

fn random(scope: OperatorScope<'_>, seed_offset: u64, domain: &[u8]) -> u64 {
    derive_seed(
        scope.root_seed,
        &[
            b"evolution",
            &scope.definition.id.0.to_le_bytes(),
            &scope.definition.procedural_lane_id.0.to_le_bytes(),
            &scope.cycle_index.to_le_bytes(),
            &u64::try_from(scope.operator_index)
                .unwrap_or(u64::MAX)
                .to_le_bytes(),
            &seed_offset.to_le_bytes(),
            domain,
        ],
    )
}

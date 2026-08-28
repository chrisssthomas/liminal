use std::collections::VecDeque;

use liminal_core::{
    EvolutionLane, EvolutionLaneId, EvolutionOperator, EvolutionTarget, ProceduralLaneId,
};

use crate::operators::{self, OperatorMemory, OperatorScope};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvolutionSnapshot {
    pub evolution_lane_id: EvolutionLaneId,
    pub cycle_index: u64,
    pub value: i32,
    pub previous_step: i32,
    pub consecutive_high_cycles: u16,
    pub recovery_remaining: u16,
    pub recent_values: Vec<i32>,
    pub urn_effective_weights: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvolutionState {
    root_seed: u64,
    definition: EvolutionLane,
    cycle_index: u64,
    value: i32,
    operator_memory: Vec<OperatorMemory>,
    recent_values: VecDeque<i32>,
}

impl EvolutionState {
    pub fn new(root_seed: u64, definition: &EvolutionLane) -> Self {
        let mut state = Self {
            root_seed,
            definition: definition.clone(),
            cycle_index: 0,
            value: definition.initial_value,
            operator_memory: definition
                .operators
                .iter()
                .map(OperatorMemory::new)
                .collect(),
            recent_values: VecDeque::with_capacity(usize::from(definition.history_capacity)),
        };
        state.remember();
        state
    }

    pub fn advance_to(&mut self, cycle_index: u64) {
        if cycle_index < self.cycle_index {
            *self = Self::new(self.root_seed, &self.definition);
        }
        while self.cycle_index < cycle_index {
            self.step();
        }
    }

    pub fn snapshot(&self) -> EvolutionSnapshot {
        EvolutionSnapshot {
            evolution_lane_id: self.definition.id,
            cycle_index: self.cycle_index,
            value: self.value,
            previous_step: self
                .operator_memory
                .iter()
                .map(|memory| memory.previous_step)
                .find(|step| *step != 0)
                .unwrap_or(0),
            consecutive_high_cycles: self
                .operator_memory
                .iter()
                .map(|memory| memory.consecutive_cycles)
                .max()
                .unwrap_or(0),
            recovery_remaining: self
                .operator_memory
                .iter()
                .map(|memory| memory.recovery_remaining)
                .max()
                .unwrap_or(0),
            recent_values: self.recent_values.iter().copied().collect(),
            urn_effective_weights: self
                .operator_memory
                .iter()
                .find(|memory| !memory.urn_weights.is_empty())
                .map_or_else(Vec::new, |memory| memory.urn_weights.clone()),
        }
    }

    fn step(&mut self) {
        self.cycle_index = self.cycle_index.saturating_add(1);
        if self.apply_active_recovery() {
            self.remember();
            return;
        }

        for (operator_index, operator) in self.definition.operators.iter().enumerate() {
            self.value = operators::apply(
                operator,
                self.value,
                &mut self.operator_memory[operator_index],
                OperatorScope {
                    root_seed: self.root_seed,
                    definition: &self.definition,
                    cycle_index: self.cycle_index,
                    operator_index,
                },
            );
        }
        for (operator_index, operator) in self.definition.operators.iter().enumerate() {
            let EvolutionOperator::SparseRecovery {
                threshold,
                consecutive_cycles,
                recovery_value,
                recovery_cycles,
            } = operator
            else {
                continue;
            };
            let memory = &mut self.operator_memory[operator_index];
            if self.value >= *threshold {
                memory.consecutive_cycles = memory.consecutive_cycles.saturating_add(1);
            } else {
                memory.consecutive_cycles = 0;
            }
            if memory.consecutive_cycles >= *consecutive_cycles {
                self.value = *recovery_value;
                memory.consecutive_cycles = 0;
                memory.recovery_remaining = recovery_cycles.saturating_sub(1);
            }
        }
        self.remember();
    }

    fn apply_active_recovery(&mut self) -> bool {
        let recovery_value = self
            .definition
            .operators
            .iter()
            .enumerate()
            .find_map(|(index, operator)| {
                (self.operator_memory[index].recovery_remaining > 0).then_some(operator)
            })
            .and_then(|operator| match operator {
                EvolutionOperator::SparseRecovery { recovery_value, .. } => Some(*recovery_value),
                _ => None,
            });
        let Some(recovery_value) = recovery_value else {
            return false;
        };
        self.value = recovery_value;
        for memory in &mut self.operator_memory {
            memory.recovery_remaining = memory.recovery_remaining.saturating_sub(1);
        }
        true
    }

    fn remember(&mut self) {
        let capacity = usize::from(self.definition.history_capacity);
        if self.recent_values.len() == capacity {
            self.recent_values.pop_front();
        }
        self.recent_values.push_back(self.value);
    }
}

pub fn evaluate_at(
    root_seed: u64,
    definition: &EvolutionLane,
    global_cycle: u64,
) -> EvolutionSnapshot {
    let mut state = EvolutionState::new(root_seed, definition);
    state.advance_to(global_cycle.saturating_sub(definition.phase_offset_cycles));
    state.snapshot()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EvolutionValues {
    pub pulse_count: Option<u16>,
    pub probability_milli: Option<u16>,
    pub ratchet_count: Option<u8>,
}

pub struct EvolutionRuntime {
    entries: Vec<(EvolutionLane, EvolutionState)>,
}

impl EvolutionRuntime {
    pub fn new<'a>(
        root_seed: u64,
        definitions: impl IntoIterator<Item = &'a EvolutionLane>,
    ) -> Self {
        Self {
            entries: definitions
                .into_iter()
                .filter(|definition| definition.enabled)
                .map(|definition| {
                    (
                        definition.clone(),
                        EvolutionState::new(root_seed, definition),
                    )
                })
                .collect(),
        }
    }

    pub fn resolve_lane(
        &mut self,
        procedural_lane_id: ProceduralLaneId,
        global_cycle: u64,
    ) -> EvolutionValues {
        let mut values = EvolutionValues::default();
        for (definition, state) in &mut self.entries {
            if definition.procedural_lane_id != procedural_lane_id {
                continue;
            }
            state.advance_to(global_cycle.saturating_sub(definition.phase_offset_cycles));
            match definition.target {
                EvolutionTarget::PulseCount => {
                    values.pulse_count = u16::try_from(state.value).ok();
                }
                EvolutionTarget::ProbabilityMilli => {
                    values.probability_milli = u16::try_from(state.value).ok();
                }
                EvolutionTarget::RatchetCount => {
                    values.ratchet_count = u8::try_from(state.value).ok();
                }
            }
        }
        values
    }
}

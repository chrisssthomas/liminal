use super::*;

fn require_evolution_editable(state: &AppState) -> Result<(), String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before editing evolution".into());
    }
    if state
        .recording
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop MIDI recording before editing evolution".into());
    }
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct DensityEvolutionUpdate {
    lane_id: u64,
    increment: i32,
    every_cycles: u16,
    maximum_pulses: i32,
    high_threshold: i32,
    high_cycles: u16,
    sparse_pulses: i32,
    sparse_cycles: u16,
    history_capacity: u16,
}
#[derive(Deserialize)]
pub(super) struct WeightedUrnEvolutionUpdate {
    lane_id: u64,
    values: Vec<i32>,
    weights: Vec<u16>,
    fatigue_milli: u16,
    recovery_milli: u16,
    seed_offset: String,
    history_capacity: u16,
}
#[derive(Deserialize)]
pub(super) struct TrajectoryEvolutionUpdate {
    lane_id: u64,
    mode: String,
    initial_value: i32,
    target_value: i32,
    amount: u16,
    every_cycles: u16,
    lower: i32,
    upper: i32,
    reset_at: i32,
    reset_to: i32,
    history_capacity: u16,
}

fn apply_trajectory_evolution(
    project: &Project,
    update: TrajectoryEvolutionUpdate,
) -> Result<Project, String> {
    let mut candidate = project.clone();
    let lane_id = ProceduralLaneId(update.lane_id);
    let procedural = candidate
        .procedural_lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .ok_or_else(|| format!("procedural lane {} does not exist", update.lane_id))?;
    let ProceduralGenerator::Euclidean { steps, .. } = procedural.generator;
    let operator = match update.mode.as_str() {
        "approach_target" => EvolutionOperator::ApproachTarget {
            target: update.target_value,
            amount: update.amount,
            every_cycles: update.every_cycles,
        },
        "retreat_from_target" => EvolutionOperator::RetreatFromTarget {
            target: update.target_value,
            amount: update.amount,
            every_cycles: update.every_cycles,
        },
        "oscillate" => EvolutionOperator::Oscillate {
            lower: update.lower,
            upper: update.upper,
            amount: update.amount,
            every_cycles: update.every_cycles,
        },
        "rise_then_reset" => EvolutionOperator::RiseThenReset {
            amount: update.amount,
            every_cycles: update.every_cycles,
            reset_at: update.reset_at,
            reset_to: update.reset_to,
        },
        _ => {
            return Err(format!(
                "unknown trajectory evolution mode: {}",
                update.mode
            ));
        }
    };
    let next_id = candidate
        .evolution_lanes
        .iter()
        .map(|lane| lane.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "evolution lane ID space is exhausted".to_owned())?;
    let existing = candidate
        .evolution_lanes
        .iter()
        .find(|lane| {
            lane.procedural_lane_id == lane_id && lane.target == EvolutionTarget::PulseCount
        })
        .cloned();
    let evolution = EvolutionLane {
        id: existing
            .as_ref()
            .map_or(EvolutionLaneId(next_id), |lane| lane.id),
        name: match update.mode.as_str() {
            "approach_target" => "Approach target",
            "retreat_from_target" => "Retreat from target",
            "oscillate" => "Bounded oscillation",
            "rise_then_reset" => "Rise then reset",
            _ => unreachable!(),
        }
        .into(),
        procedural_lane_id: lane_id,
        target: EvolutionTarget::PulseCount,
        initial_value: update.initial_value,
        minimum: 0,
        maximum: i32::from(steps),
        history_capacity: update.history_capacity,
        phase_offset_cycles: existing.as_ref().map_or(0, |lane| lane.phase_offset_cycles),
        operators: vec![operator],
        enabled: existing.as_ref().is_none_or(|lane| lane.enabled),
    };
    if let Some(existing) = candidate.evolution_lanes.iter_mut().find(|lane| {
        lane.procedural_lane_id == lane_id && lane.target == EvolutionTarget::PulseCount
    }) {
        *existing = evolution;
    } else {
        candidate.evolution_lanes.push(evolution);
    }
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

fn apply_weighted_urn_evolution(
    project: &Project,
    update: WeightedUrnEvolutionUpdate,
) -> Result<Project, String> {
    let mut candidate = project.clone();
    let lane_id = ProceduralLaneId(update.lane_id);
    let procedural = candidate
        .procedural_lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .ok_or_else(|| format!("procedural lane {} does not exist", update.lane_id))?;
    let ProceduralGenerator::Euclidean { steps, .. } = procedural.generator;
    let initial_value = *update
        .values
        .first()
        .ok_or_else(|| "weighted urn requires at least two values".to_owned())?;
    let seed_offset = update.seed_offset.parse::<u64>().map_err(|_| {
        "urn seed offset must be a decimal integer from 0 to 18446744073709551615".to_owned()
    })?;
    let next_id = candidate
        .evolution_lanes
        .iter()
        .map(|lane| lane.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "evolution lane ID space is exhausted".to_owned())?;
    let existing = candidate
        .evolution_lanes
        .iter()
        .find(|lane| {
            lane.procedural_lane_id == lane_id && lane.target == EvolutionTarget::PulseCount
        })
        .cloned();
    let evolution = EvolutionLane {
        id: existing
            .as_ref()
            .map_or(EvolutionLaneId(next_id), |lane| lane.id),
        name: "Weighted density urn".into(),
        procedural_lane_id: lane_id,
        target: EvolutionTarget::PulseCount,
        initial_value,
        minimum: 0,
        maximum: i32::from(steps),
        history_capacity: update.history_capacity,
        phase_offset_cycles: existing.as_ref().map_or(0, |lane| lane.phase_offset_cycles),
        operators: vec![EvolutionOperator::WeightedUrn {
            values: update.values,
            weights: update.weights,
            fatigue_milli: update.fatigue_milli,
            recovery_milli: update.recovery_milli,
            seed_offset,
        }],
        enabled: existing.as_ref().is_none_or(|lane| lane.enabled),
    };
    if let Some(existing) = candidate.evolution_lanes.iter_mut().find(|lane| {
        lane.procedural_lane_id == lane_id && lane.target == EvolutionTarget::PulseCount
    }) {
        *existing = evolution;
    } else {
        candidate.evolution_lanes.push(evolution);
    }
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

fn ui_evolution_state(snapshot: liminal_evolution::EvolutionSnapshot) -> UiEvolutionState {
    UiEvolutionState {
        evolution_lane_id: snapshot.evolution_lane_id.0,
        cycle_index: snapshot.cycle_index,
        value: snapshot.value,
        previous_step: snapshot.previous_step,
        consecutive_high_cycles: snapshot.consecutive_high_cycles,
        recovery_remaining: snapshot.recovery_remaining,
        recent_values: snapshot.recent_values,
        urn_effective_weights: snapshot.urn_effective_weights,
    }
}

#[tauri::command]
pub(super) fn upsert_density_evolution(
    state: tauri::State<AppState>,
    update: DensityEvolutionUpdate,
) -> Result<UiProject, String> {
    require_evolution_editable(&state)?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let lane_id = ProceduralLaneId(update.lane_id);
    let procedural = candidate
        .procedural_lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .ok_or_else(|| format!("procedural lane {} does not exist", update.lane_id))?;
    let ProceduralGenerator::Euclidean { pulses, steps, .. } = procedural.generator;
    if update.maximum_pulses > i32::from(steps) {
        return Err(format!(
            "maximum pulses cannot exceed the procedural lane's {steps} steps"
        ));
    }
    let next_id = candidate
        .evolution_lanes
        .iter()
        .map(|lane| lane.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "evolution lane ID space is exhausted".to_owned())?;
    let existing = candidate
        .evolution_lanes
        .iter()
        .find(|lane| {
            lane.procedural_lane_id == lane_id && lane.target == EvolutionTarget::PulseCount
        })
        .cloned();
    let evolution = EvolutionLane {
        id: existing
            .as_ref()
            .map_or(EvolutionLaneId(next_id), |lane| lane.id),
        name: "Density memory".into(),
        procedural_lane_id: lane_id,
        target: EvolutionTarget::PulseCount,
        initial_value: i32::from(pulses).min(update.maximum_pulses),
        minimum: 0,
        maximum: update.maximum_pulses,
        history_capacity: update.history_capacity,
        phase_offset_cycles: existing.as_ref().map_or(0, |lane| lane.phase_offset_cycles),
        operators: vec![
            EvolutionOperator::Accumulate {
                amount: update.increment,
                every_cycles: update.every_cycles,
            },
            EvolutionOperator::SparseRecovery {
                threshold: update.high_threshold,
                consecutive_cycles: update.high_cycles,
                recovery_value: update.sparse_pulses,
                recovery_cycles: update.sparse_cycles,
            },
        ],
        enabled: existing.as_ref().is_none_or(|lane| lane.enabled),
    };
    if let Some(existing) = candidate.evolution_lanes.iter_mut().find(|lane| {
        lane.procedural_lane_id == lane_id && lane.target == EvolutionTarget::PulseCount
    }) {
        *existing = evolution;
    } else {
        candidate.evolution_lanes.push(evolution);
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn upsert_trajectory_evolution(
    state: tauri::State<AppState>,
    update: TrajectoryEvolutionUpdate,
) -> Result<UiProject, String> {
    require_evolution_editable(&state)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = apply_trajectory_evolution(&project, update)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn upsert_weighted_urn_evolution(
    state: tauri::State<AppState>,
    update: WeightedUrnEvolutionUpdate,
) -> Result<UiProject, String> {
    require_evolution_editable(&state)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = apply_weighted_urn_evolution(&project, update)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn set_evolution_enabled(
    state: tauri::State<AppState>,
    evolution_lane_id: u64,
    enabled: bool,
) -> Result<UiProject, String> {
    require_evolution_editable(&state)?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let evolution = candidate
        .evolution_lanes
        .iter_mut()
        .find(|lane| lane.id == EvolutionLaneId(evolution_lane_id))
        .ok_or_else(|| format!("evolution lane {evolution_lane_id} does not exist"))?;
    evolution.enabled = enabled;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn reset_evolution_phase(
    state: tauri::State<AppState>,
    evolution_lane_id: u64,
    cycle: u64,
) -> Result<UiProject, String> {
    require_evolution_editable(&state)?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let evolution = candidate
        .evolution_lanes
        .iter_mut()
        .find(|lane| lane.id == EvolutionLaneId(evolution_lane_id))
        .ok_or_else(|| format!("evolution lane {evolution_lane_id} does not exist"))?;
    evolution.phase_offset_cycles = cycle;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn evolution_state(
    state: tauri::State<AppState>,
    evolution_lane_id: u64,
    cycle: u64,
) -> Result<UiEvolutionState, String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let evolution = project
        .evolution_lanes
        .iter()
        .find(|lane| lane.id == EvolutionLaneId(evolution_lane_id))
        .ok_or_else(|| format!("evolution lane {evolution_lane_id} does not exist"))?;
    Ok(ui_evolution_state(liminal_evolution::evaluate_at(
        project.root_seed,
        evolution,
        cycle,
    )))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weighted_urn_update_is_transactional_and_projects_every_parameter() {
        let project = foundation_project();
        let before = project.clone();
        let updated = apply_weighted_urn_evolution(
            &project,
            WeightedUrnEvolutionUpdate {
                lane_id: 1,
                values: vec![2, 7, 13],
                weights: vec![8, 3, 1],
                fatigue_milli: 875,
                recovery_milli: 125,
                seed_offset: u64::MAX.to_string(),
                history_capacity: 24,
            },
        )
        .unwrap();
        assert_eq!(project, before);
        assert_eq!(updated.evolution_lanes[0].id, EvolutionLaneId(1));
        assert!(matches!(
            &updated.evolution_lanes[0].operators[0],
            EvolutionOperator::WeightedUrn {
                values,
                weights,
                fatigue_milli: 875,
                recovery_milli: 125,
                seed_offset: u64::MAX,
            } if values == &[2, 7, 13] && weights == &[8, 3, 1]
        ));
        let projected = ui_project(&updated);
        assert_eq!(projected.evolution_lanes[0].mode, "weighted_urn");
        assert_eq!(projected.evolution_lanes[0].urn_values, vec![2, 7, 13]);
        assert_eq!(projected.evolution_lanes[0].urn_weights, vec![8, 3, 1]);
        assert_eq!(
            projected.evolution_lanes[0].urn_seed_offset,
            u64::MAX.to_string()
        );
    }

    #[test]
    fn invalid_weighted_urn_update_rolls_back_without_touching_the_source() {
        let project = foundation_project();
        let before = project.clone();
        let result = apply_weighted_urn_evolution(
            &project,
            WeightedUrnEvolutionUpdate {
                lane_id: 1,
                values: vec![4, 4],
                weights: vec![1, 1],
                fatigue_milli: 500,
                recovery_milli: 100,
                seed_offset: "9".into(),
                history_capacity: 16,
            },
        );
        assert!(result.is_err());
        assert_eq!(project, before);
    }

    #[test]
    fn trajectory_update_is_transactional_projected_and_replayable() {
        let project = foundation_project();
        let before = project.clone();
        let updated = apply_trajectory_evolution(
            &project,
            TrajectoryEvolutionUpdate {
                lane_id: 1,
                mode: "oscillate".into(),
                initial_value: 1,
                target_value: 5,
                amount: 3,
                every_cycles: 1,
                lower: 1,
                upper: 13,
                reset_at: 12,
                reset_to: 2,
                history_capacity: 24,
            },
        )
        .unwrap();
        assert_eq!(project, before);
        let projected = ui_project(&updated);
        let lane = &projected.evolution_lanes[0];
        assert_eq!(lane.mode, "oscillate");
        assert_eq!(lane.trajectory_lower, 1);
        assert_eq!(lane.trajectory_upper, 13);
        assert_eq!(lane.trajectory_amount, 3);
        assert_eq!(lane.every_cycles, 1);
        let first = liminal_evolution::evaluate_at(7, &updated.evolution_lanes[0], 32);
        let second = liminal_evolution::evaluate_at(7, &updated.evolution_lanes[0], 32);
        assert_eq!(first, second);

        let invalid = apply_trajectory_evolution(
            &project,
            TrajectoryEvolutionUpdate {
                lane_id: 1,
                mode: "oscillate".into(),
                initial_value: 1,
                target_value: 5,
                amount: 3,
                every_cycles: 1,
                lower: 9,
                upper: 3,
                reset_at: 12,
                reset_to: 2,
                history_capacity: 24,
            },
        );
        assert!(invalid.is_err());
        assert_eq!(project, before);
    }
}

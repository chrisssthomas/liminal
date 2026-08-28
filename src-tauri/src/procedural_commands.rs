use std::collections::BTreeMap;

use super::*;

pub(super) fn freeze_lane(
    project: &mut Project,
    lane_id: ProceduralLaneId,
) -> Result<usize, String> {
    let lane = project
        .procedural_lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .cloned()
        .ok_or_else(|| format!("procedural lane {} does not exist", lane_id.0))?;
    let mut isolated = project.clone();
    isolated.procedural_lanes.retain(|item| item.id == lane_id);
    isolated
        .evolution_lanes
        .retain(|item| item.procedural_lane_id == lane_id);
    for track in &mut isolated.tracks {
        for pattern in &mut track.patterns {
            pattern.events.clear();
        }
        if track.id == lane.track_id {
            track.active_pattern = lane.pattern_id;
        } else {
            track.muted = true;
        }
    }
    let pattern_length = isolated
        .tracks
        .iter()
        .find(|track| track.id == lane.track_id)
        .and_then(|track| {
            track
                .patterns
                .iter()
                .find(|pattern| pattern.id == lane.pattern_id)
        })
        .map(|pattern| pattern.length)
        .ok_or_else(|| "procedural lane target does not exist".to_owned())?;
    let rendered =
        render(&isolated, MusicalTime::ZERO, pattern_length).map_err(|error| error.to_string())?;
    let mut active = BTreeMap::<EventId, (MusicalTime, u8, u8, u8)>::new();
    let mut frozen = Vec::<(MusicalTime, MusicalTime, u8, u8, u8)>::new();
    for event in rendered {
        match event.kind {
            MessageKind::NoteOn if event.data2 > 0 => {
                active.insert(
                    event.source_event,
                    (event.time, event.data1, event.data2, event.channel),
                );
            }
            MessageKind::NoteOn | MessageKind::NoteOff => {
                if let Some((start, pitch, velocity, channel)) = active.remove(&event.source_event)
                {
                    frozen.push((
                        start,
                        event
                            .time
                            .checked_sub(start)
                            .map_err(|error| error.to_string())?,
                        pitch,
                        velocity,
                        channel,
                    ));
                }
            }
            _ => {}
        }
    }
    if !active.is_empty() {
        return Err("cannot freeze a lane with unmatched note-ons".into());
    }
    let mut next_id = project
        .tracks
        .iter()
        .flat_map(|track| &track.patterns)
        .flat_map(|pattern| &pattern.events)
        .map(Event::id)
        .map(|id| id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "event ID space is exhausted".to_owned())?;
    let pattern = project
        .tracks
        .iter_mut()
        .find(|track| track.id == lane.track_id)
        .and_then(|track| {
            track
                .patterns
                .iter_mut()
                .find(|pattern| pattern.id == lane.pattern_id)
        })
        .ok_or_else(|| "procedural lane target does not exist".to_owned())?;
    let count = frozen.len();
    for (start, duration, pitch, velocity, channel) in frozen {
        pattern.events.push(Event::Note(NoteEvent {
            id: EventId(next_id),
            start,
            duration,
            pitch,
            velocity,
            release_velocity: None,
            channel,
            timing_offset_micros: 0,
            provenance: Provenance::Frozen,
        }));
        next_id = next_id
            .checked_add(1)
            .ok_or_else(|| "event ID space is exhausted".to_owned())?;
    }
    pattern.canonicalize();
    project
        .procedural_lanes
        .iter_mut()
        .find(|item| item.id == lane_id)
        .expect("validated lane exists")
        .enabled = false;
    Ok(count)
}

#[tauri::command]
pub(super) fn freeze_procedural_lane(
    state: tauri::State<AppState>,
    lane_id: u64,
) -> Result<UiProject, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before freezing a procedural lane".into());
    }
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    freeze_lane(&mut candidate, ProceduralLaneId(lane_id))?;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

fn set_probability_on_lane(lane: &mut ProceduralLane, probability_milli: u16) {
    if let Some(value) = lane
        .transforms
        .iter_mut()
        .find_map(|transform| match transform {
            ProceduralTransform::SeededProbability {
                probability_milli, ..
            } => Some(probability_milli),
            _ => None,
        })
    {
        *value = probability_milli;
    } else {
        lane.transforms
            .push(ProceduralTransform::SeededProbability {
                probability_milli,
                seed_offset: 0,
            });
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) fn upsert_euclidean_lane(
    state: tauri::State<AppState>,
    track_id: u64,
    pulses: u16,
    steps: u16,
    rotation: i16,
    pitch: u8,
    velocity: u8,
    probability_milli: u16,
    ratchet_base: u8,
    ratchet_increment: u8,
    ratchet_every_cycles: u16,
    ratchet_maximum: u8,
) -> Result<UiProject, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let track = candidate
        .tracks
        .iter()
        .find(|track| track.id == TrackId(track_id))
        .ok_or_else(|| format!("track {track_id} does not exist"))?;
    let pattern_id = track.active_pattern;
    let next_id = candidate
        .procedural_lanes
        .iter()
        .map(|lane| lane.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "procedural lane ID space is exhausted".to_owned())?;
    let lane = ProceduralLane {
        id: ProceduralLaneId(next_id),
        name: "Euclidean lane".into(),
        track_id: TrackId(track_id),
        pattern_id,
        generator: ProceduralGenerator::Euclidean {
            pulses,
            steps,
            rotation,
            pitch,
            velocity,
            channel: 9,
            gate_milli: 500,
        },
        transforms: vec![
            ProceduralTransform::SeededProbability {
                probability_milli,
                seed_offset: next_id,
            },
            ProceduralTransform::RatchetAccumulator {
                base: ratchet_base,
                increment: ratchet_increment,
                every_cycles: ratchet_every_cycles,
                maximum: ratchet_maximum,
            },
        ],
        enabled: true,
    };
    if let Some(existing) = candidate.procedural_lanes.iter_mut().find(|existing| {
        existing.track_id == TrackId(track_id) && existing.pattern_id == pattern_id
    }) {
        let existing_id = existing.id;
        *existing = ProceduralLane {
            id: existing_id,
            ..lane
        };
    } else {
        candidate.procedural_lanes.push(lane);
    }
    let target_lane_id = candidate
        .procedural_lanes
        .iter()
        .find(|lane| lane.track_id == TrackId(track_id) && lane.pattern_id == pattern_id)
        .expect("upserted procedural lane exists")
        .id;
    for evolution in candidate.evolution_lanes.iter_mut().filter(|evolution| {
        evolution.procedural_lane_id == target_lane_id
            && evolution.target == EvolutionTarget::PulseCount
    }) {
        evolution.maximum = evolution.maximum.min(i32::from(steps));
        evolution.minimum = evolution.minimum.min(evolution.maximum);
        evolution.initial_value = i32::from(pulses).clamp(evolution.minimum, evolution.maximum);
        for operator in &mut evolution.operators {
            if let EvolutionOperator::SparseRecovery {
                threshold,
                recovery_value,
                ..
            } = operator
            {
                *threshold = (*threshold).clamp(evolution.minimum, evolution.maximum);
                *recovery_value = (*recovery_value).clamp(evolution.minimum, evolution.maximum);
            }
        }
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn set_lane_probability(
    state: tauri::State<AppState>,
    lane_id: u64,
    probability_milli: u16,
) -> Result<UiProject, String> {
    if probability_milli > 1_000 {
        return Err("probability must be between 0 and 1000".into());
    }
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let lane_id = ProceduralLaneId(lane_id);
    let lane = candidate
        .procedural_lanes
        .iter_mut()
        .find(|lane| lane.id == lane_id)
        .ok_or_else(|| format!("procedural lane {} does not exist", lane_id.0))?;
    set_probability_on_lane(lane, probability_milli);
    candidate.validate().map_err(|error| error.to_string())?;
    let playing = {
        let playback = state.playback.lock().map_err(|error| error.to_string())?;
        if let Some(session) = playback.as_ref() {
            session
                .set_probability(lane_id, probability_milli)
                .map_err(|error| error.to_string())?;
            true
        } else {
            false
        }
    };
    if !playing {
        candidate.performance.push(PerformanceEvent {
            time: MusicalTime::ZERO,
            action: PerformanceAction::MacroMovement {
                lane_id,
                probability_milli,
            },
        });
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

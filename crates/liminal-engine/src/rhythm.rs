use liminal_core::{
    DrumRoleLane, DrumRoleLaneId, Event, EventId, NoteEvent, Project, Provenance, derive_seed,
};
use liminal_music::{DrumRoleCycle, evaluate_drum_role_cycle};
use liminal_time::MusicalTime;

use crate::{EngineError, time_math::scale_time};

fn drum_event_id(
    project_seed: u64,
    lane_id: DrumRoleLaneId,
    cycle: u64,
    onset: u16,
    ratchet: u8,
) -> EventId {
    EventId(derive_seed(
        project_seed,
        &[
            b"drum-role-event",
            &lane_id.0.to_le_bytes(),
            &cycle.to_le_bytes(),
            &onset.to_le_bytes(),
            &[ratchet],
        ],
    ))
}

fn target(
    project: &Project,
    lane_id: DrumRoleLaneId,
) -> Result<(&DrumRoleLane, MusicalTime), EngineError> {
    let lane = project
        .drum_role_lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .ok_or(EngineError::MissingDrumRoleLane(lane_id.0))?;
    let pattern_length = project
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
        .ok_or(EngineError::MissingDrumRolePattern)?;
    Ok((lane, pattern_length))
}

fn cycle_notes(
    project_seed: u64,
    lane: &DrumRoleLane,
    cycle: u64,
    generated: &DrumRoleCycle,
) -> Result<Vec<NoteEvent>, EngineError> {
    let mut notes = Vec::new();
    for hit in &generated.hits {
        let interval = scale_time(hit.duration, 1, u32::from(hit.ratchet_count))?;
        let gate = scale_time(interval, 3, 4)?;
        for ratchet in 0..hit.ratchet_count {
            notes.push(NoteEvent {
                id: drum_event_id(project_seed, lane.id, cycle, hit.onset, ratchet),
                start: hit
                    .start
                    .checked_add(interval.checked_mul_i64(i64::from(ratchet))?)?,
                duration: gate,
                pitch: hit.pitch,
                velocity: hit
                    .velocity
                    .saturating_sub(ratchet.saturating_mul(3))
                    .max(1),
                release_velocity: None,
                channel: hit.channel,
                timing_offset_micros: 0,
                provenance: Provenance::Generated,
            });
        }
    }
    Ok(notes)
}

pub fn evaluate_drum_role_lane_cycle(
    project: &Project,
    lane_id: DrumRoleLaneId,
    cycle: i64,
) -> Result<DrumRoleCycle, EngineError> {
    project.validate()?;
    let cycle = u64::try_from(cycle).map_err(|_| EngineError::InvalidDrumRoleCycle)?;
    let (lane, pattern_length) = target(project, lane_id)?;
    evaluate_drum_role_cycle(project.root_seed, lane, pattern_length, cycle)
        .map_err(|error| EngineError::Rhythm(error.to_string()))
}

pub(crate) fn resolve_drum_role_cycle_notes(
    project_seed: u64,
    lane: &DrumRoleLane,
    pattern_length: MusicalTime,
    cycle: u64,
) -> Result<(DrumRoleCycle, Vec<NoteEvent>), EngineError> {
    let generated = evaluate_drum_role_cycle(project_seed, lane, pattern_length, cycle)
        .map_err(|error| EngineError::Rhythm(error.to_string()))?;
    let notes = cycle_notes(project_seed, lane, cycle, &generated)?;
    Ok((generated, notes))
}

pub fn freeze_drum_role_lane_cycle(
    project: &mut Project,
    lane_id: DrumRoleLaneId,
    cycle: i64,
) -> Result<usize, EngineError> {
    project.validate()?;
    let cycle = u64::try_from(cycle).map_err(|_| EngineError::InvalidDrumRoleCycle)?;
    let lane_index = project
        .drum_role_lanes
        .iter()
        .position(|lane| lane.id == lane_id)
        .ok_or(EngineError::MissingDrumRoleLane(lane_id.0))?;
    let lane = project.drum_role_lanes[lane_index].clone();
    let (_, pattern_length) = target(project, lane_id)?;
    let generated = evaluate_drum_role_cycle(project.root_seed, &lane, pattern_length, cycle)
        .map_err(|error| EngineError::Rhythm(error.to_string()))?;
    let mut notes = cycle_notes(project.root_seed, &lane, cycle, &generated)?;
    for note in &mut notes {
        note.provenance = Provenance::Frozen;
    }
    let count = notes.len();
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
        .ok_or(EngineError::MissingDrumRolePattern)?;
    pattern.events.extend(notes.into_iter().map(Event::Note));
    pattern.canonicalize();
    project.drum_role_lanes[lane_index].enabled = false;
    project.validate()?;
    Ok(count)
}

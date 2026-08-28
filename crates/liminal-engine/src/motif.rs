use liminal_core::{
    Event, EventId, MotifLane, MotifLaneId, NoteEvent, Project, Provenance, derive_seed,
};
use liminal_music::{MotifCycle, MotifRuntime};
use liminal_time::MusicalTime;

use crate::EngineError;

fn motif_event_id(
    project_seed: u64,
    lane_id: MotifLaneId,
    cycle: u64,
    variation_id: u64,
    attack: u8,
) -> EventId {
    EventId(derive_seed(
        project_seed,
        &[
            b"motif-event",
            &lane_id.0.to_le_bytes(),
            &cycle.to_le_bytes(),
            &variation_id.to_le_bytes(),
            &[attack],
        ],
    ))
}

fn cycle_notes(
    project_seed: u64,
    lane: &MotifLane,
    cycle: u64,
    generated: &MotifCycle,
) -> Vec<NoteEvent> {
    generated
        .attacks
        .iter()
        .map(|attack| NoteEvent {
            id: motif_event_id(
                project_seed,
                lane.id,
                cycle,
                generated.selected_variation_id,
                attack.attack,
            ),
            start: attack.start,
            duration: attack.duration,
            pitch: attack.pitch,
            velocity: attack.velocity,
            release_velocity: None,
            channel: lane.channel,
            timing_offset_micros: 0,
            provenance: Provenance::Generated,
        })
        .collect()
}

fn target(
    project: &Project,
    lane_id: MotifLaneId,
) -> Result<(&MotifLane, MusicalTime), EngineError> {
    let lane = project
        .motif_lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .ok_or(EngineError::MissingMotifLane(lane_id.0))?;
    let length = project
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
        .ok_or(EngineError::MissingMotifPattern)?;
    Ok((lane, length))
}

pub fn evaluate_motif_cycle(
    project: &Project,
    lane_id: MotifLaneId,
    cycle: i64,
) -> Result<MotifCycle, EngineError> {
    project.validate()?;
    let cycle = u64::try_from(cycle).map_err(|_| EngineError::InvalidMotifCycle)?;
    let (lane, pattern_length) = target(project, lane_id)?;
    MotifRuntime::new(project.root_seed, lane)
        .resolve_cycle(lane, pattern_length, cycle)
        .map_err(|error| EngineError::Motif(error.to_string()))
}

pub(crate) fn resolve_motif_cycle_notes(
    project_seed: u64,
    lane: &MotifLane,
    pattern_length: MusicalTime,
    cycle: u64,
    runtime: &mut MotifRuntime,
) -> Result<(MotifCycle, Vec<NoteEvent>), EngineError> {
    let generated = runtime
        .resolve_cycle(lane, pattern_length, cycle)
        .map_err(|error| EngineError::Motif(error.to_string()))?;
    let notes = cycle_notes(project_seed, lane, cycle, &generated);
    Ok((generated, notes))
}

pub fn freeze_motif_lane_cycle(
    project: &mut Project,
    lane_id: MotifLaneId,
    cycle: i64,
) -> Result<usize, EngineError> {
    project.validate()?;
    let cycle = u64::try_from(cycle).map_err(|_| EngineError::InvalidMotifCycle)?;
    let lane_index = project
        .motif_lanes
        .iter()
        .position(|lane| lane.id == lane_id)
        .ok_or(EngineError::MissingMotifLane(lane_id.0))?;
    let lane = project.motif_lanes[lane_index].clone();
    let (_, pattern_length) = target(project, lane_id)?;
    let generated = MotifRuntime::new(project.root_seed, &lane)
        .resolve_cycle(&lane, pattern_length, cycle)
        .map_err(|error| EngineError::Motif(error.to_string()))?;
    let mut notes = cycle_notes(project.root_seed, &lane, cycle, &generated);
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
        .ok_or(EngineError::MissingMotifPattern)?;
    pattern.events.extend(notes.into_iter().map(Event::Note));
    pattern.canonicalize();
    project.motif_lanes[lane_index].enabled = false;
    project.validate()?;
    Ok(count)
}

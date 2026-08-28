use liminal_core::{Project, TrackId};
use liminal_music::{
    TensionAnalysisInput, TensionAttack, TensionInputError, TensionMaterial, TensionReport,
    analyze_tension_material,
};
use liminal_time::{MusicalTime, TimeError};
use thiserror::Error;

use crate::{EngineError, MessageKind, RenderedEvent, render_untuned};

#[derive(Debug, Error)]
pub enum TensionAnalysisError {
    #[error("tension analysis cycle cannot be negative")]
    NegativeCycle,
    #[error("track {0} does not exist")]
    MissingTrack(u64),
    #[error("track {0} has no active pattern")]
    MissingActivePattern(u64),
    #[error(transparent)]
    Time(#[from] TimeError),
    #[error(transparent)]
    Engine(#[from] EngineError),
    #[error(transparent)]
    Input(#[from] TensionInputError),
}

fn controller_value(event: &RenderedEvent) -> Option<u16> {
    match event.kind {
        MessageKind::ControlChange | MessageKind::PolyPressure => Some(u16::from(event.data2)),
        MessageKind::ChannelPressure => Some(u16::from(event.data1)),
        MessageKind::PitchBend => {
            let value = u16::from(event.data1) | (u16::from(event.data2) << 7);
            let distance = value.abs_diff(8_192);
            Some(u16::try_from(u32::from(distance) * 127 / 8_192).unwrap_or(127))
        }
        MessageKind::NoteOff | MessageKind::NoteOn | MessageKind::ProgramChange => None,
    }
}

fn material_for_range(
    events: &[RenderedEvent],
    track_index: usize,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<TensionMaterial, TimeError> {
    let mut material = TensionMaterial::default();
    for event in events
        .iter()
        .filter(|event| event.track_index == track_index && event.time >= start && event.time < end)
    {
        if event.kind == MessageKind::NoteOn && event.data2 > 0 {
            material.attacks.push(TensionAttack {
                position: event.time.checked_sub(start)?,
                pitch: event.data1,
                velocity: event.data2,
            });
        }
        if let Some(value) = controller_value(event) {
            material.controller_values.push(value);
        }
    }
    Ok(material)
}

pub(crate) fn analyze_rendered_tension(
    project: &Project,
    events: &[RenderedEvent],
    track_id: TrackId,
    cycle: u64,
    start: MusicalTime,
    length: MusicalTime,
) -> Result<TensionReport, TensionAnalysisError> {
    let track_index = project
        .tracks
        .iter()
        .position(|track| track.id == track_id)
        .ok_or(TensionAnalysisError::MissingTrack(track_id.0))?;
    let end = start.checked_add(length)?;
    let current = material_for_range(events, track_index, start, end)?;
    let previous_attack_count = if cycle > 0 {
        let previous_start = start.checked_sub(length)?;
        material_for_range(events, track_index, previous_start, start)?
            .attacks
            .len()
    } else {
        0
    };
    let phrase_reference = if cycle >= u64::from(project.tension.phrase_cycles) {
        let phrase_length = length.checked_mul_i64(i64::from(project.tension.phrase_cycles))?;
        let reference_start = start.checked_sub(phrase_length)?;
        Some(
            material_for_range(
                events,
                track_index,
                reference_start,
                reference_start.checked_add(length)?,
            )?
            .attacks,
        )
    } else {
        None
    };
    analyze_tension_material(
        &project.tension,
        TensionAnalysisInput {
            track_id: track_id.0,
            cycle,
            current,
            previous_attack_count,
            phrase_reference,
        },
    )
    .map_err(TensionAnalysisError::from)
}
/// Renders and analyzes one active-pattern cycle without changing project or runtime state.
pub fn analyze_track_tension(
    project: &Project,
    track_id: TrackId,
    cycle: i64,
) -> Result<TensionReport, TensionAnalysisError> {
    if cycle < 0 {
        return Err(TensionAnalysisError::NegativeCycle);
    }
    let track_index = project
        .tracks
        .iter()
        .position(|track| track.id == track_id)
        .ok_or(TensionAnalysisError::MissingTrack(track_id.0))?;
    let track = &project.tracks[track_index];
    let pattern = track
        .patterns
        .iter()
        .find(|pattern| pattern.id == track.active_pattern)
        .ok_or(TensionAnalysisError::MissingActivePattern(track_id.0))?;
    let cycle_u64 = u64::try_from(cycle).map_err(|_| TensionAnalysisError::NegativeCycle)?;
    let phrase_offset = u64::from(project.tension.phrase_cycles);
    let earliest_cycle = if cycle_u64 >= phrase_offset {
        cycle_u64 - phrase_offset
    } else {
        cycle_u64.saturating_sub(1)
    };
    let analysis_start = pattern
        .length
        .checked_mul_i64(i64::try_from(earliest_cycle).map_err(|_| TimeError::Overflow)?)?;
    let cycle_start = pattern.length.checked_mul_i64(cycle)?;
    let cycle_end = cycle_start.checked_add(pattern.length)?;
    let events = render_untuned(project, analysis_start, cycle_end)?;
    let current = material_for_range(&events, track_index, cycle_start, cycle_end)?;

    let previous_attack_count = if cycle_u64 > 0 {
        let start = pattern.length.checked_mul_i64(cycle - 1)?;
        material_for_range(
            &events,
            track_index,
            start,
            start.checked_add(pattern.length)?,
        )?
        .attacks
        .len()
    } else {
        0
    };
    let phrase_reference = if cycle_u64 >= phrase_offset {
        let reference_cycle = cycle_u64 - phrase_offset;
        let start = pattern
            .length
            .checked_mul_i64(i64::try_from(reference_cycle).map_err(|_| TimeError::Overflow)?)?;
        Some(
            material_for_range(
                &events,
                track_index,
                start,
                start.checked_add(pattern.length)?,
            )?
            .attacks,
        )
    } else {
        None
    };

    analyze_tension_material(
        &project.tension,
        TensionAnalysisInput {
            track_id: track_id.0,
            cycle: cycle_u64,
            current,
            previous_attack_count,
            phrase_reference,
        },
    )
    .map_err(TensionAnalysisError::from)
}

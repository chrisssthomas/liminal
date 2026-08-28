use std::collections::BTreeMap;

use liminal_core::{EventId, NoteEvent, PatternTransformGraph, derive_seed};
use liminal_time::MusicalTime;

use crate::{EngineError, time_math::scale_time};

use super::wrap_pattern_time;

pub(super) fn derived_event_id(
    project_seed: u64,
    graph: &PatternTransformGraph,
    node_id: u64,
    source_id: u64,
    cycle: i64,
    copy: u8,
) -> EventId {
    EventId(derive_seed(
        project_seed,
        &[
            b"transform-derived-event",
            &graph.track_id.0.to_le_bytes(),
            &graph.pattern_id.0.to_le_bytes(),
            &node_id.to_le_bytes(),
            &source_id.to_le_bytes(),
            &cycle.to_le_bytes(),
            &[copy],
        ],
    ))
}

pub(super) fn stretch(
    notes: &mut [NoteEvent],
    pattern_length: MusicalTime,
    factor_milli: u16,
) -> Result<(), EngineError> {
    if !(1_001..=4_000).contains(&factor_milli) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    scale_notes(notes, pattern_length, factor_milli)
}

pub(super) fn compress(
    notes: &mut [NoteEvent],
    pattern_length: MusicalTime,
    factor_milli: u16,
) -> Result<(), EngineError> {
    if !(1..=1_000).contains(&factor_milli) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    scale_notes(notes, pattern_length, factor_milli)
}

fn scale_notes(
    notes: &mut [NoteEvent],
    pattern_length: MusicalTime,
    factor_milli: u16,
) -> Result<(), EngineError> {
    for note in notes {
        note.start = wrap_pattern_time(
            scale_time(note.start, u32::from(factor_milli), 1_000)?,
            pattern_length,
        )?;
        note.duration = scale_time(note.duration, u32::from(factor_milli), 1_000)?;
    }
    Ok(())
}

pub(super) fn mask(
    notes: &mut Vec<NoteEvent>,
    pattern_length: MusicalTime,
    steps: u8,
    step_mask: u32,
) -> Result<(), EngineError> {
    if steps == 0
        || steps > 32
        || step_mask == 0
        || (steps < 32 && step_mask >> u32::from(steps) != 0)
    {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let mut kept = Vec::with_capacity(notes.len());
    for note in notes.drain(..) {
        let numerator = i128::from(note.start.numerator())
            * i128::from(pattern_length.denominator())
            * i128::from(steps);
        let denominator =
            i128::from(note.start.denominator()) * i128::from(pattern_length.numerator());
        let step = u32::try_from(numerator.div_euclid(denominator))
            .map_err(|_| EngineError::TransformParameterOutOfRange)?
            .min(u32::from(steps) - 1);
        if step_mask & (1_u32 << step) != 0 {
            kept.push(note);
        }
    }
    *notes = kept;
    Ok(())
}

pub(super) fn crop(
    notes: &mut Vec<NoteEvent>,
    pattern_length: MusicalTime,
    parts: u8,
    index: u8,
) -> Result<(), EngineError> {
    if parts == 0 || parts > 64 || index >= parts {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let start = scale_time(pattern_length, u32::from(index), u32::from(parts))?;
    let end = scale_time(pattern_length, u32::from(index) + 1, u32::from(parts))?;
    notes.retain(|note| note.start >= start && note.start < end);
    Ok(())
}

pub(super) fn polymetric_remap(
    notes: &mut [NoteEvent],
    pattern_length: MusicalTime,
    source_steps: u8,
    target_steps: u8,
) -> Result<(), EngineError> {
    if !(1..=64).contains(&source_steps) || !(1..=64).contains(&target_steps) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    for note in notes {
        note.start = wrap_pattern_time(
            scale_time(note.start, u32::from(target_steps), u32::from(source_steps))?,
            pattern_length,
        )?;
        note.duration = scale_time(
            note.duration,
            u32::from(target_steps),
            u32::from(source_steps),
        )?;
    }
    Ok(())
}

pub(super) fn event_redistribute(
    notes: &mut [NoteEvent],
    pattern_length: MusicalTime,
) -> Result<(), EngineError> {
    notes.sort_by_key(|note| (note.start, note.id));
    let count =
        u32::try_from(notes.len()).map_err(|_| EngineError::TransformParameterOutOfRange)?;
    if count == 0 {
        return Ok(());
    }
    for (index, note) in notes.iter_mut().enumerate() {
        let index = u32::try_from(index).map_err(|_| EngineError::TransformParameterOutOfRange)?;
        note.start = scale_time(pattern_length, index, count)?;
    }
    Ok(())
}

pub(super) fn interlocking_complement(
    notes: &mut Vec<NoteEvent>,
    pattern_length: MusicalTime,
    steps: u8,
    step_mask: u32,
) -> Result<(), EngineError> {
    if steps == 0
        || steps > 32
        || step_mask == 0
        || (steps < 32 && step_mask >> u32::from(steps) != 0)
    {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let mut kept = Vec::with_capacity(notes.len());
    for note in notes.drain(..) {
        let numerator = i128::from(note.start.numerator())
            * i128::from(pattern_length.denominator())
            * i128::from(steps);
        let denominator =
            i128::from(note.start.denominator()) * i128::from(pattern_length.numerator());
        let step = u32::try_from(numerator.div_euclid(denominator))
            .map_err(|_| EngineError::TransformParameterOutOfRange)?
            .min(u32::from(steps) - 1);
        if step_mask & (1_u32 << step) == 0 {
            kept.push(note);
        }
    }
    *notes = kept;
    Ok(())
}
pub(super) fn flam(
    notes: &[NoteEvent],
    project_seed: u64,
    graph: &PatternTransformGraph,
    node_id: u64,
    cycle: i64,
    delay_micros: u32,
    velocity_milli: u16,
) -> Result<Vec<NoteEvent>, EngineError> {
    if !(1..=250_000).contains(&delay_micros) || !(1..=1_000).contains(&velocity_milli) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let delay =
        i32::try_from(delay_micros).map_err(|_| EngineError::TransformParameterOutOfRange)?;
    let mut result = Vec::with_capacity(notes.len() * 2);
    for note in notes {
        result.push(note.clone());
        let mut grace = note.clone();
        grace.id = derived_event_id(project_seed, graph, node_id, note.id.0, cycle, 1);
        grace.timing_offset_micros = grace
            .timing_offset_micros
            .checked_add(delay)
            .ok_or(EngineError::TransformTimingOutOfRange)?;
        let velocity = (u32::from(grace.velocity) * u32::from(velocity_milli) + 500) / 1_000;
        grace.velocity = u8::try_from(velocity.clamp(1, 127)).unwrap_or(127);
        result.push(grace);
    }
    Ok(result)
}

pub(super) fn repetition_velocity(
    notes: &mut [NoteEvent],
    amount_milli: u16,
) -> Result<(), EngineError> {
    if !(1..=2_000).contains(&amount_milli) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    notes.sort_by_key(|note| (note.start, note.id));
    let mut previous_by_pitch = BTreeMap::new();
    for note in notes {
        if let Some(previous_velocity) = previous_by_pitch.get(&note.pitch).copied() {
            let velocity = (u32::from(previous_velocity) * u32::from(amount_milli) + 500) / 1_000;
            note.velocity = u8::try_from(velocity.clamp(1, 127)).unwrap_or(127);
        }
        previous_by_pitch.insert(note.pitch, note.velocity);
    }
    Ok(())
}

pub(super) fn octave_displace(notes: &mut [NoteEvent], octaves: i8) -> Result<(), EngineError> {
    if !(-10..=10).contains(&octaves) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    for note in notes {
        let pitch = i16::from(note.pitch) + i16::from(octaves) * 12;
        note.pitch = u8::try_from(pitch).map_err(|_| EngineError::TransformPitchOutOfRange)?;
    }
    Ok(())
}

pub(super) fn pedal_tone(notes: &mut [NoteEvent], pitch: u8) -> Result<(), EngineError> {
    if pitch > 127 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    for note in notes {
        note.pitch = pitch;
    }
    Ok(())
}

pub(super) fn pitch_class_mask(
    notes: &mut Vec<NoteEvent>,
    root: u8,
    pitch_class_mask: u16,
) -> Result<(), EngineError> {
    if root > 11 || pitch_class_mask == 0 || pitch_class_mask & !0x0fff != 0 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    notes.retain(|note| {
        let relative = (i16::from(note.pitch % 12) - i16::from(root)).rem_euclid(12);
        let bit = u32::try_from(relative).unwrap_or(0);
        pitch_class_mask & (1_u16 << bit) != 0
    });
    Ok(())
}

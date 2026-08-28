use std::collections::{BTreeMap, BTreeSet};

use liminal_core::{NoteEvent, PatternTransformGraph, derive_seed};
use liminal_time::MusicalTime;

use crate::{EngineError, time_math::scale_time};

use super::catalog::derived_event_id;

pub(super) struct DerivationScope<'a> {
    pub(super) project_seed: u64,
    pub(super) graph: &'a PatternTransformGraph,
    pub(super) node_id: u64,
    pub(super) cycle: i64,
}

pub(super) fn stutter(
    notes: &[NoteEvent],
    pattern_length: MusicalTime,
    scope: DerivationScope<'_>,
    slices: u8,
    index: u8,
) -> Result<Vec<NoteEvent>, EngineError> {
    if !(2..=32).contains(&slices) || index >= slices {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let segment = scale_time(pattern_length, 1, u32::from(slices))?;
    let source_start = segment.checked_mul_i64(i64::from(index))?;
    let source_end = source_start.checked_add(segment)?;
    let selected = notes
        .iter()
        .filter(|note| note.start >= source_start && note.start < source_end);
    let mut result = Vec::new();
    for note in selected {
        let relative = note.start.checked_sub(source_start)?;
        for copy in 0..slices {
            let mut repeated = note.clone();
            repeated.start = relative.checked_add(segment.checked_mul_i64(i64::from(copy))?)?;
            if copy > 0 {
                repeated.id = derived_event_id(
                    scope.project_seed,
                    scope.graph,
                    scope.node_id,
                    note.id.0,
                    scope.cycle,
                    copy,
                );
            }
            result.push(repeated);
        }
    }
    Ok(result)
}

pub(super) fn swing(
    notes: &mut [NoteEvent],
    pattern_length: MusicalTime,
    steps: u8,
    amount_milli: u16,
) -> Result<(), EngineError> {
    if !(2..=64).contains(&steps) || amount_milli > 1_000 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let step_length = scale_time(pattern_length, 1, u32::from(steps))?;
    let delay = scale_time(step_length, u32::from(amount_milli), 2_000)?;
    for note in notes {
        let numerator = i128::from(note.start.numerator())
            * i128::from(pattern_length.denominator())
            * i128::from(steps);
        let denominator =
            i128::from(note.start.denominator()) * i128::from(pattern_length.numerator());
        if numerator.div_euclid(denominator).rem_euclid(2) == 1 {
            note.start = note.start.checked_add(delay)?;
        }
    }
    Ok(())
}

fn euclidean_step_active(step: u8, pulses: u8, steps: u8) -> bool {
    (u16::from(step) * u16::from(pulses)) % u16::from(steps) < u16::from(pulses)
}

fn validate_euclidean(pulses: u8, steps: u8) -> Result<(), EngineError> {
    if pulses == 0 || steps == 0 || steps > 64 || pulses > steps {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    Ok(())
}

pub(super) fn euclidean_redistribute(
    notes: &[NoteEvent],
    pattern_length: MusicalTime,
    scope: DerivationScope<'_>,
    pulses: u8,
    steps: u8,
) -> Result<Vec<NoteEvent>, EngineError> {
    validate_euclidean(pulses, steps)?;
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    let mut ordered = notes.to_vec();
    ordered.sort_by_key(|note| (note.start, note.id));
    let step_length = scale_time(pattern_length, 1, u32::from(steps))?;
    let mut uses = BTreeMap::new();
    let mut result = Vec::with_capacity(usize::from(pulses));
    for (output_index, step) in (0..steps)
        .filter(|step| euclidean_step_active(*step, pulses, steps))
        .enumerate()
    {
        let parent = &ordered[output_index % ordered.len()];
        let use_index = uses.entry(parent.id).or_insert(0_u8);
        let mut redistributed = parent.clone();
        if *use_index > 0 {
            redistributed.id = derived_event_id(
                scope.project_seed,
                scope.graph,
                scope.node_id,
                parent.id.0,
                scope.cycle,
                *use_index,
            );
        }
        *use_index = use_index
            .checked_add(1)
            .ok_or(EngineError::TransformParameterOutOfRange)?;
        redistributed.start = step_length.checked_mul_i64(i64::from(step))?;
        redistributed.duration = redistributed.duration.min(step_length);
        result.push(redistributed);
    }
    Ok(result)
}

pub(super) fn euclidean_accent(
    notes: &mut [NoteEvent],
    pattern_length: MusicalTime,
    pulses: u8,
    steps: u8,
) -> Result<(), EngineError> {
    validate_euclidean(pulses, steps)?;
    for note in notes {
        let step = step_at(note.start, pattern_length, steps);
        if euclidean_step_active(step, pulses, steps) {
            note.velocity = note
                .velocity
                .saturating_add((127 - note.velocity).div_ceil(2));
        }
    }
    Ok(())
}

pub(super) fn tuplet_subdivision(
    notes: &[NoteEvent],
    scope: DerivationScope<'_>,
    tuplet_notes: u8,
    in_space_of: u8,
) -> Result<Vec<NoteEvent>, EngineError> {
    if !(2..=32).contains(&tuplet_notes) || !(1..=32).contains(&in_space_of) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let mut result = Vec::with_capacity(notes.len() * usize::from(tuplet_notes));
    for note in notes {
        let span = scale_time(note.duration, u32::from(in_space_of), 1)?;
        let subdivision = scale_time(span, 1, u32::from(tuplet_notes))?;
        for copy in 0..tuplet_notes {
            let mut tuplet = note.clone();
            if copy > 0 {
                tuplet.id = derived_event_id(
                    scope.project_seed,
                    scope.graph,
                    scope.node_id,
                    note.id.0,
                    scope.cycle,
                    copy,
                );
            }
            tuplet.start = note
                .start
                .checked_add(subdivision.checked_mul_i64(i64::from(copy))?)?;
            tuplet.duration = subdivision;
            result.push(tuplet);
        }
    }
    Ok(result)
}

pub(super) fn phrase_boundary_fill(
    notes: &[NoteEvent],
    pattern_length: MusicalTime,
    scope: DerivationScope<'_>,
    steps: u8,
    count: u8,
) -> Result<Vec<NoteEvent>, EngineError> {
    if steps == 0 || steps > 64 || count == 0 || count > steps {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    let step_length = scale_time(pattern_length, 1, u32::from(steps))?;
    let occupied = notes
        .iter()
        .map(|note| step_at(note.start, pattern_length, steps))
        .collect::<BTreeSet<_>>();
    let mut ordered = notes.to_vec();
    ordered.sort_by_key(|note| (note.start, note.id));
    let mut result = ordered.clone();
    for step in (steps - count)..steps {
        if occupied.contains(&step) {
            continue;
        }
        let start = step_length.checked_mul_i64(i64::from(step))?;
        let parent = ordered
            .iter()
            .rev()
            .find(|note| note.start <= start)
            .unwrap_or_else(|| ordered.last().expect("non-empty source"));
        let mut fill = parent.clone();
        fill.id = derived_event_id(
            scope.project_seed,
            scope.graph,
            scope.node_id,
            parent.id.0,
            scope.cycle,
            step.saturating_add(1),
        );
        fill.start = start;
        fill.duration = fill.duration.min(step_length);
        fill.velocity = u8::try_from((u16::from(fill.velocity) * 4 / 5).max(1)).unwrap_or(127);
        result.push(fill);
    }
    Ok(result)
}
pub(super) fn density_fill(
    notes: &[NoteEvent],
    pattern_length: MusicalTime,
    scope: DerivationScope<'_>,
    steps: u8,
    probability_milli: u16,
    seed_offset: u64,
) -> Result<Vec<NoteEvent>, EngineError> {
    if !(1..=32).contains(&steps) || probability_milli > 1_000 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    let step_length = scale_time(pattern_length, 1, u32::from(steps))?;
    let occupied = notes
        .iter()
        .map(|note| step_at(note.start, pattern_length, steps))
        .collect::<BTreeSet<_>>();
    let mut ordered = notes.to_vec();
    ordered.sort_by_key(|note| (note.start, note.id));
    let mut result = ordered.clone();
    for step in 0..steps {
        if occupied.contains(&step)
            || derive_seed(
                scope.project_seed,
                &[
                    b"pattern-transform-density-fill",
                    &scope.graph.track_id.0.to_le_bytes(),
                    &scope.graph.pattern_id.0.to_le_bytes(),
                    &scope.node_id.to_le_bytes(),
                    &scope.cycle.to_le_bytes(),
                    &[step],
                    &seed_offset.to_le_bytes(),
                ],
            ) % 1_000
                >= u64::from(probability_milli)
        {
            continue;
        }
        let start = step_length.checked_mul_i64(i64::from(step))?;
        let parent = ordered
            .iter()
            .rev()
            .find(|note| note.start <= start)
            .unwrap_or_else(|| ordered.last().expect("non-empty source"));
        let mut fill = parent.clone();
        fill.id = derived_event_id(
            scope.project_seed,
            scope.graph,
            scope.node_id,
            parent.id.0,
            scope.cycle,
            step.saturating_add(1),
        );
        fill.start = start;
        fill.duration = fill.duration.min(step_length);
        fill.velocity = u8::try_from((u16::from(fill.velocity) * 3 / 4).max(1)).unwrap_or(127);
        result.push(fill);
    }
    Ok(result)
}

fn step_at(start: MusicalTime, pattern_length: MusicalTime, steps: u8) -> u8 {
    let numerator = i128::from(start.numerator())
        * i128::from(pattern_length.denominator())
        * i128::from(steps);
    let denominator = i128::from(start.denominator()) * i128::from(pattern_length.numerator());
    u8::try_from(numerator.div_euclid(denominator))
        .unwrap_or(steps - 1)
        .min(steps - 1)
}

pub(super) fn accent_map(
    notes: &mut [NoteEvent],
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
    for note in notes {
        let step = step_at(note.start, pattern_length, steps);
        if step_mask & (1_u32 << u32::from(step)) != 0 {
            note.velocity = note
                .velocity
                .saturating_add((127 - note.velocity).div_ceil(2));
        }
    }
    Ok(())
}

pub(super) fn ghost_derive(
    notes: &[NoteEvent],
    scope: DerivationScope<'_>,
    probability_milli: u16,
    velocity_milli: u16,
    seed_offset: u64,
) -> Result<Vec<NoteEvent>, EngineError> {
    if probability_milli > 1_000 || !(1..=1_000).contains(&velocity_milli) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let mut result = Vec::with_capacity(notes.len() * 2);
    for note in notes {
        result.push(note.clone());
        if derive_seed(
            scope.project_seed,
            &[
                b"pattern-transform-ghost-derive",
                &scope.graph.track_id.0.to_le_bytes(),
                &scope.graph.pattern_id.0.to_le_bytes(),
                &scope.node_id.to_le_bytes(),
                &scope.cycle.to_le_bytes(),
                &note.id.0.to_le_bytes(),
                &seed_offset.to_le_bytes(),
            ],
        ) % 1_000
            >= u64::from(probability_milli)
        {
            continue;
        }
        let mut ghost = note.clone();
        ghost.id = derived_event_id(
            scope.project_seed,
            scope.graph,
            scope.node_id,
            note.id.0,
            scope.cycle,
            1,
        );
        ghost.duration = scale_time(note.duration, 1, 2)?;
        ghost.velocity =
            u8::try_from((u32::from(note.velocity) * u32::from(velocity_milli) + 500) / 1_000)
                .unwrap_or(127)
                .clamp(1, 127);
        ghost.timing_offset_micros = ghost
            .timing_offset_micros
            .checked_sub(20_000)
            .ok_or(EngineError::TransformTimingOutOfRange)?;
        result.push(ghost);
    }
    Ok(result)
}

pub(super) fn tie_adjacent(
    notes: &[NoteEvent],
    pattern_length: MusicalTime,
    maximum_gap_milli: u16,
) -> Result<Vec<NoteEvent>, EngineError> {
    if maximum_gap_milli > 1_000 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    let maximum_gap = scale_time(pattern_length, u32::from(maximum_gap_milli), 1_000)?;
    let mut ordered = notes.to_vec();
    ordered.sort_by_key(|note| (note.pitch, note.start, note.id));
    let mut tied: Vec<NoteEvent> = Vec::with_capacity(ordered.len());
    for note in ordered {
        let note_end = note.start.checked_add(note.duration)?;
        if let Some(previous) = tied.last_mut()
            && previous.pitch == note.pitch
        {
            let previous_end = previous.start.checked_add(previous.duration)?;
            let allowed_end = previous_end.checked_add(maximum_gap)?;
            if note.start <= allowed_end {
                let combined_end = previous_end.max(note_end);
                previous.duration = combined_end.checked_sub(previous.start)?;
                continue;
            }
        }
        tied.push(note);
    }
    Ok(tied)
}

pub(super) fn release_shape(notes: &mut [NoteEvent], amount_milli: u16) -> Result<(), EngineError> {
    if amount_milli > 1_000 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    for note in notes {
        let release = (u32::from(note.velocity) * u32::from(amount_milli) + 500) / 1_000;
        note.release_velocity = Some(u8::try_from(release.min(127)).unwrap_or(127));
    }
    Ok(())
}

pub(super) fn velocity_articulation(
    notes: &mut [NoteEvent],
    threshold: u8,
    gate_milli: u16,
) -> Result<(), EngineError> {
    if threshold == 0 || threshold > 127 || !(1..=1_000).contains(&gate_milli) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    for note in notes {
        if note.velocity < threshold {
            note.duration = scale_time(note.duration, u32::from(gate_milli), 1_000)?;
        }
    }
    Ok(())
}
pub(super) fn velocity_curve(notes: &mut [NoteEvent], midpoint: u8) -> Result<(), EngineError> {
    if !(1..=126).contains(&midpoint) {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    for note in notes {
        let velocity = u16::from(note.velocity);
        let mapped = if velocity <= 64 {
            (velocity * u16::from(midpoint) + 32) / 64
        } else {
            u16::from(midpoint) + ((velocity - 64) * u16::from(127 - midpoint) + 31) / 63
        };
        note.velocity = u8::try_from(mapped.min(127)).unwrap_or(127);
    }
    Ok(())
}

pub(super) fn legato(notes: &mut [NoteEvent], overlap_milli: u16) -> Result<(), EngineError> {
    if overlap_milli > 1_000 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    notes.sort_by_key(|note| (note.pitch, note.start, note.id));
    for index in 0..notes.len().saturating_sub(1) {
        if notes[index].pitch == notes[index + 1].pitch
            && notes[index + 1].start > notes[index].start
        {
            let gap = notes[index + 1].start.checked_sub(notes[index].start)?;
            notes[index].duration = scale_time(gap, 1_000_u32 + u32::from(overlap_milli), 1_000)?;
        }
    }
    Ok(())
}

pub(super) fn interval_remap(
    notes: &mut [NoteEvent],
    source_semitones: u8,
    target_semitones: u8,
) -> Result<(), EngineError> {
    if source_semitones == 0 || target_semitones == 0 {
        return Err(EngineError::TransformParameterOutOfRange);
    }
    notes.sort_by_key(|note| (note.start, note.id));
    let Some(first) = notes.first() else {
        return Ok(());
    };
    let mut previous_source = i16::from(first.pitch);
    let mut previous_output = previous_source;
    for note in notes.iter_mut().skip(1) {
        let source_pitch = i16::from(note.pitch);
        let interval = source_pitch - previous_source;
        let mapped = if interval.unsigned_abs() == u16::from(source_semitones) {
            interval.signum() * i16::from(target_semitones)
        } else {
            interval
        };
        let output = previous_output + mapped;
        note.pitch = u8::try_from(output).map_err(|_| EngineError::TransformPitchOutOfRange)?;
        previous_source = source_pitch;
        previous_output = output;
    }
    Ok(())
}

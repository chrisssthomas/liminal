use thiserror::Error;

use crate::model::{
    A4_FREQUENCY_MICROHERTZ, MICROCENTS_PER_SEMITONE, TuningDefinition, TuningOutputMode,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPitch {
    pub input_note: u8,
    pub scale_degree: i32,
    pub target_frequency_microhertz: u64,
    pub midi_note: u8,
    pub pitch_bend: u16,
    pub error_microcents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PitchResolutionError {
    #[error("tuning scale has no usable period")]
    MissingScalePeriod,
    #[error("tuning reference MIDI note {0} is outside the map or disabled")]
    ReferenceNoteUnmapped(u8),
    #[error("pitch bend range must be between 1 and 96 semitones")]
    InvalidBendRange,
    #[error("resolved pitch frequency is outside the supported range")]
    FrequencyOutOfRange,
}

pub fn resolve_pitch(
    input_note: u8,
    tuning: &TuningDefinition,
    mode: &TuningOutputMode,
) -> Result<Option<ResolvedPitch>, PitchResolutionError> {
    let mapping = &tuning.keyboard_mapping;
    let Some(scale_degree) = mapping.degree_for_midi(input_note, tuning.scale.pitches.len() as u16)
    else {
        return Ok(None);
    };
    let reference_degree = mapping
        .degree_for_midi(mapping.reference_note, tuning.scale.pitches.len() as u16)
        .ok_or(PitchResolutionError::ReferenceNoteUnmapped(
            mapping.reference_note,
        ))?;
    let target_degree_cents = tuning
        .scale
        .degree_microcents(scale_degree)
        .ok_or(PitchResolutionError::MissingScalePeriod)?;
    let reference_degree_cents = tuning
        .scale
        .degree_microcents(reference_degree)
        .ok_or(PitchResolutionError::MissingScalePeriod)?;
    let reference_offset = frequency_offset_microcents(mapping.reference_frequency_microhertz)?;
    let target_from_a4 = reference_offset
        .saturating_add(target_degree_cents)
        .saturating_sub(reference_degree_cents);
    let ideal_note_offset = div_round(target_from_a4, MICROCENTS_PER_SEMITONE);
    let midi_note = (69_i64.saturating_add(ideal_note_offset)).clamp(0, 127) as u8;
    let base_from_a4 = (i64::from(midi_note) - 69).saturating_mul(MICROCENTS_PER_SEMITONE);
    let deviation = target_from_a4.saturating_sub(base_from_a4);

    let (pitch_bend, represented_deviation) = match mode.bend_range_semitones() {
        None => (8_192, 0),
        Some(range) if (1..=96).contains(&range) => {
            let range_microcents = i64::from(range).saturating_mul(MICROCENTS_PER_SEMITONE);
            let bend_delta = div_round(deviation.saturating_mul(8_192), range_microcents);
            let bend = 8_192_i64.saturating_add(bend_delta).clamp(0, 16_383);
            let represented = div_round(
                bend.saturating_sub(8_192).saturating_mul(range_microcents),
                8_192,
            );
            (bend as u16, represented)
        }
        Some(_) => return Err(PitchResolutionError::InvalidBendRange),
    };
    let frequency = (A4_FREQUENCY_MICROHERTZ as f64
        * 2.0_f64.powf(target_from_a4 as f64 / 1_200_000_000.0))
    .round();
    if !frequency.is_finite() || frequency <= 0.0 || frequency > u64::MAX as f64 {
        return Err(PitchResolutionError::FrequencyOutOfRange);
    }
    Ok(Some(ResolvedPitch {
        input_note,
        scale_degree,
        target_frequency_microhertz: frequency as u64,
        midi_note,
        pitch_bend,
        error_microcents: deviation.saturating_sub(represented_deviation),
    }))
}

fn frequency_offset_microcents(frequency_microhertz: u64) -> Result<i64, PitchResolutionError> {
    if frequency_microhertz == 0 {
        return Err(PitchResolutionError::FrequencyOutOfRange);
    }
    let offset =
        1_200_000_000.0 * ((frequency_microhertz as f64) / (A4_FREQUENCY_MICROHERTZ as f64)).log2();
    if !offset.is_finite() || offset < i64::MIN as f64 || offset > i64::MAX as f64 {
        return Err(PitchResolutionError::FrequencyOutOfRange);
    }
    Ok(offset.round() as i64)
}

fn div_round(numerator: i64, denominator: i64) -> i64 {
    if numerator >= 0 {
        numerator.saturating_add(denominator / 2) / denominator
    } else {
        numerator.saturating_sub(denominator / 2) / denominator
    }
}

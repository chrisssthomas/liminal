use std::collections::BTreeSet;

use liminal_core::{TensionSettings, TensionWeights};
use liminal_time::MusicalTime;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TensionInputError {
    #[error("tension settings contain an invalid weight, harmony mask, or analysis bound")]
    InvalidSettings,
    #[error("tension input contains a MIDI value outside 0..127")]
    InvalidMidiValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TensionAttack {
    pub position: MusicalTime,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TensionMaterial {
    pub attacks: Vec<TensionAttack>,
    pub controller_values: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TensionAnalysisInput {
    pub track_id: u64,
    pub cycle: u64,
    pub current: TensionMaterial,
    pub previous_attack_count: usize,
    pub phrase_reference: Option<Vec<TensionAttack>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TensionFeature {
    Density,
    Syncopation,
    AverageVelocity,
    Register,
    Dissonance,
    ChromaticAlteration,
    IntervalSize,
    EventRateAcceleration,
    PhraseInstability,
    ControllerIntensity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TensionFeatureReport {
    pub feature: TensionFeature,
    pub value_milli: u16,
    pub weight_milli: u16,
    pub contribution_milli: u16,
    pub sample_count: u32,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TensionReport {
    pub track_id: u64,
    pub cycle: u64,
    pub enabled: bool,
    pub score_milli: u16,
    pub total_weight: u32,
    pub harmony_root: u8,
    pub harmony_pitch_class_mask: u16,
    pub features: Vec<TensionFeatureReport>,
}

fn settings_valid(settings: &TensionSettings) -> bool {
    let weights = [
        settings.weights.density,
        settings.weights.syncopation,
        settings.weights.average_velocity,
        settings.weights.register,
        settings.weights.dissonance,
        settings.weights.chromatic_alteration,
        settings.weights.interval_size,
        settings.weights.event_rate_acceleration,
        settings.weights.phrase_instability,
        settings.weights.controller_intensity,
    ];
    settings.harmony_root <= 11
        && settings.harmony_pitch_class_mask > 0
        && settings.harmony_pitch_class_mask <= 0x0fff
        && (1..=256).contains(&settings.density_reference)
        && (1..=256).contains(&settings.phrase_cycles)
        && weights.iter().all(|weight| *weight <= 1_000)
        && weights.iter().any(|weight| *weight > 0)
}

fn ratio_milli(numerator: u128, denominator: u128) -> u16 {
    if denominator == 0 {
        return 0;
    }
    u16::try_from(
        numerator
            .saturating_mul(1_000)
            .checked_div(denominator)
            .unwrap_or(0)
            .min(1_000),
    )
    .unwrap_or(1_000)
}

fn mean_milli(sum: u128, count: usize, maximum: u128) -> u16 {
    ratio_milli(sum, (count as u128).saturating_mul(maximum))
}

fn is_grid_position(position: MusicalTime, divisions_per_beat: i128) -> bool {
    let scaled = i128::from(position.numerator()).saturating_mul(divisions_per_beat);
    scaled.rem_euclid(i128::from(position.denominator())) == 0
}

fn syncopation_value(attacks: &[TensionAttack]) -> u16 {
    if attacks.is_empty() {
        return 0;
    }
    let sum = attacks
        .iter()
        .map(|attack| {
            if is_grid_position(attack.position, 1) {
                0_u128
            } else if is_grid_position(attack.position, 2) {
                500
            } else if is_grid_position(attack.position, 4) {
                750
            } else {
                1_000
            }
        })
        .sum::<u128>();
    u16::try_from(sum / attacks.len() as u128).unwrap_or(1_000)
}

fn relative_pitch_class(settings: &TensionSettings, pitch: u8) -> u8 {
    (pitch + 12 - settings.harmony_root) % 12
}

fn pitch_class_allowed(settings: &TensionSettings, pitch: u8) -> bool {
    settings.harmony_pitch_class_mask & (1_u16 << relative_pitch_class(settings, pitch)) != 0
}

fn nearest_harmony_distance(settings: &TensionSettings, pitch: u8) -> u8 {
    let pitch_class = relative_pitch_class(settings, pitch);
    (0_u8..12)
        .filter(|candidate| settings.harmony_pitch_class_mask & (1_u16 << candidate) != 0)
        .map(|candidate| {
            let direct = pitch_class.abs_diff(candidate);
            direct.min(12 - direct)
        })
        .min()
        .unwrap_or(6)
}

fn feature_weight(weights: &TensionWeights, feature: TensionFeature) -> u16 {
    match feature {
        TensionFeature::Density => weights.density,
        TensionFeature::Syncopation => weights.syncopation,
        TensionFeature::AverageVelocity => weights.average_velocity,
        TensionFeature::Register => weights.register,
        TensionFeature::Dissonance => weights.dissonance,
        TensionFeature::ChromaticAlteration => weights.chromatic_alteration,
        TensionFeature::IntervalSize => weights.interval_size,
        TensionFeature::EventRateAcceleration => weights.event_rate_acceleration,
        TensionFeature::PhraseInstability => weights.phrase_instability,
        TensionFeature::ControllerIntensity => weights.controller_intensity,
    }
}

fn signature_distance(current: &[TensionAttack], reference: &[TensionAttack]) -> u16 {
    if current.is_empty() && reference.is_empty() {
        return 0;
    }
    let current = current
        .iter()
        .map(|attack| (attack.position, attack.pitch))
        .collect::<BTreeSet<_>>();
    let reference = reference
        .iter()
        .map(|attack| (attack.position, attack.pitch))
        .collect::<BTreeSet<_>>();
    let intersection = current.intersection(&reference).count();
    let union = current.union(&reference).count();
    ratio_milli((union - intersection) as u128, union as u128)
}

/// Computes a transparent fixed-point score from already evaluated cycle material.
///
/// The caller owns rendering and cycle selection. This function performs no I/O, scheduling,
/// random generation, mutation, or project traversal.
pub fn analyze_tension_material(
    settings: &TensionSettings,
    mut input: TensionAnalysisInput,
) -> Result<TensionReport, TensionInputError> {
    if !settings_valid(settings) {
        return Err(TensionInputError::InvalidSettings);
    }
    if input
        .current
        .attacks
        .iter()
        .chain(input.phrase_reference.iter().flatten())
        .any(|attack| attack.pitch > 127 || attack.velocity > 127)
        || input
            .current
            .controller_values
            .iter()
            .any(|value| *value > 127)
    {
        return Err(TensionInputError::InvalidMidiValue);
    }
    input.current.attacks.sort();
    if let Some(reference) = &mut input.phrase_reference {
        reference.sort();
    }

    let attack_count = input.current.attacks.len();
    let density = ratio_milli(attack_count as u128, u128::from(settings.density_reference));
    let syncopation = syncopation_value(&input.current.attacks);
    let velocity = mean_milli(
        input
            .current
            .attacks
            .iter()
            .map(|attack| u128::from(attack.velocity))
            .sum(),
        attack_count,
        127,
    );
    let register = mean_milli(
        input
            .current
            .attacks
            .iter()
            .map(|attack| u128::from(attack.pitch))
            .sum(),
        attack_count,
        127,
    );
    let dissonance = mean_milli(
        input
            .current
            .attacks
            .iter()
            .map(|attack| u128::from(nearest_harmony_distance(settings, attack.pitch)))
            .sum(),
        attack_count,
        6,
    );
    let chromatic_count = input
        .current
        .attacks
        .iter()
        .filter(|attack| !pitch_class_allowed(settings, attack.pitch))
        .count();
    let chromatic = ratio_milli(chromatic_count as u128, attack_count as u128);
    let interval_sum = input
        .current
        .attacks
        .windows(2)
        .map(|pair| u128::from(pair[0].pitch.abs_diff(pair[1].pitch).min(12)))
        .sum();
    let interval_count = attack_count.saturating_sub(1);
    let interval = mean_milli(interval_sum, interval_count, 12);
    let acceleration = ratio_milli(
        attack_count.abs_diff(input.previous_attack_count) as u128,
        u128::from(settings.density_reference),
    );
    let instability = input.phrase_reference.as_deref().map_or(0, |reference| {
        signature_distance(&input.current.attacks, reference)
    });
    let controller = mean_milli(
        input
            .current
            .controller_values
            .iter()
            .map(|value| u128::from(*value))
            .sum(),
        input.current.controller_values.len(),
        127,
    );

    let values = [
        (
            TensionFeature::Density,
            density,
            attack_count,
            format!(
                "{attack_count} attacks against a {}-attack saturation reference",
                settings.density_reference
            ),
        ),
        (
            TensionFeature::Syncopation,
            syncopation,
            attack_count,
            "mean metrical displacement: beat=0, eighth=500, sixteenth=750, off-grid=1000"
                .to_owned(),
        ),
        (
            TensionFeature::AverageVelocity,
            velocity,
            attack_count,
            "mean note-on velocity normalized to MIDI 127".to_owned(),
        ),
        (
            TensionFeature::Register,
            register,
            attack_count,
            "mean MIDI register normalized across notes 0..127".to_owned(),
        ),
        (
            TensionFeature::Dissonance,
            dissonance,
            attack_count,
            "mean circular semitone distance to the configured harmony pitch classes".to_owned(),
        ),
        (
            TensionFeature::ChromaticAlteration,
            chromatic,
            attack_count,
            format!("{chromatic_count} attacks outside the configured harmony pitch classes"),
        ),
        (
            TensionFeature::IntervalSize,
            interval,
            interval_count,
            "mean successive attack interval, saturated at 12 semitones".to_owned(),
        ),
        (
            TensionFeature::EventRateAcceleration,
            acceleration,
            1,
            format!(
                "attack-count change from previous cycle: {} -> {attack_count}",
                input.previous_attack_count
            ),
        ),
        (
            TensionFeature::PhraseInstability,
            instability,
            attack_count,
            format!(
                "pitch/onset signature distance from the same position {} cycles earlier",
                settings.phrase_cycles
            ),
        ),
        (
            TensionFeature::ControllerIntensity,
            controller,
            input.current.controller_values.len(),
            "mean authored CC, pressure, and bend distance normalized to MIDI 127".to_owned(),
        ),
    ];
    let total_weight = values
        .iter()
        .map(|(feature, ..)| u32::from(feature_weight(&settings.weights, *feature)))
        .sum::<u32>();
    let weighted_sum = values
        .iter()
        .map(|(feature, value, ..)| {
            u64::from(*value) * u64::from(feature_weight(&settings.weights, *feature))
        })
        .sum::<u64>();
    let score_milli = u16::try_from(weighted_sum / u64::from(total_weight)).unwrap_or(1_000);
    let features = values
        .into_iter()
        .map(|(feature, value_milli, sample_count, detail)| {
            let weight_milli = feature_weight(&settings.weights, feature);
            let contribution_milli = u16::try_from(
                u64::from(value_milli) * u64::from(weight_milli) / u64::from(total_weight),
            )
            .unwrap_or(1_000);
            TensionFeatureReport {
                feature,
                value_milli,
                weight_milli,
                contribution_milli,
                sample_count: u32::try_from(sample_count).unwrap_or(u32::MAX),
                detail,
            }
        })
        .collect();

    Ok(TensionReport {
        track_id: input.track_id,
        cycle: input.cycle,
        enabled: settings.enabled,
        score_milli,
        total_weight,
        harmony_root: settings.harmony_root,
        harmony_pitch_class_mask: settings.harmony_pitch_class_mask,
        features,
    })
}

use std::collections::VecDeque;

use liminal_core::{
    MotifLane, MotifLaneId, MotifVariation, MotifVariationId, MotifVariationKind, derive_seed,
};
use liminal_time::{MusicalTime, TimeError};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MotifError {
    #[error("motif variation produced no attacks above the configured identity threshold")]
    NoEligibleVariation,
    #[error("motif pitch cannot fit the configured scale, range, and maximum leap")]
    NoConstrainedPitch,
    #[error("motif cycle arithmetic overflowed")]
    CycleOverflow,
    #[error(transparent)]
    Time(#[from] TimeError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotifAttack {
    pub attack: u8,
    pub source_attack: Option<u8>,
    pub start: MusicalTime,
    pub duration: MusicalTime,
    pub pitch: u8,
    pub velocity: u8,
    pub ornamental: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotifCandidateDiagnostic {
    pub variation_id: u64,
    pub name: String,
    pub kind: String,
    pub base_weight: u64,
    pub effective_weight: u64,
    pub identity_milli: u16,
    pub recent_occurrences: u8,
    pub attack_count: u8,
    pub pitches: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotifCycle {
    pub lane_id: u64,
    pub cycle: u64,
    pub selected_variation_id: u64,
    pub selected_name: String,
    pub identity_milli: u16,
    pub attacks: Vec<MotifAttack>,
    pub candidates: Vec<MotifCandidateDiagnostic>,
}

#[derive(Debug, Clone)]
struct WorkingAttack {
    source_attack: Option<u8>,
    start: MusicalTime,
    duration: MusicalTime,
    pitch: i16,
    velocity: u8,
    ornamental: bool,
}

fn kind_name(kind: &MotifVariationKind) -> &'static str {
    match kind {
        MotifVariationKind::ExactRepeat => "exact_repeat",
        MotifVariationKind::Transpose { .. } => "transpose",
        MotifVariationKind::RhythmicDisplacement { .. } => "rhythmic_displacement",
        MotifVariationKind::IntervalScale { .. } => "interval_scale",
        MotifVariationKind::ContourRemap { .. } => "contour_remap",
        MotifVariationKind::Fragment { .. } => "fragment",
        MotifVariationKind::Completion { .. } => "completion",
        MotifVariationKind::Answer { .. } => "answer",
        MotifVariationKind::OrnamentInsertion { .. } => "ornament_insertion",
        MotifVariationKind::CadenceAdjustment { .. } => "cadence_adjustment",
    }
}

fn base_attacks(lane: &MotifLane) -> Vec<WorkingAttack> {
    let mut pitch = i16::from(lane.anchor_pitch);
    let mut pitches = vec![pitch];
    for interval in &lane.intervals {
        pitch = pitch.saturating_add(i16::from(*interval));
        pitches.push(pitch);
    }
    lane.rhythm
        .iter()
        .enumerate()
        .map(|(index, start)| WorkingAttack {
            source_attack: u8::try_from(index).ok(),
            start: *start,
            duration: lane.durations[index % lane.durations.len()],
            pitch: pitches[index],
            velocity: lane.accents[index],
            ornamental: false,
        })
        .collect()
}

fn wrap_time(value: MusicalTime, pattern_length: MusicalTime) -> Result<MusicalTime, TimeError> {
    let mut wrapped = value;
    while wrapped < MusicalTime::ZERO {
        wrapped = wrapped.checked_add(pattern_length)?;
    }
    while wrapped >= pattern_length {
        wrapped = wrapped.checked_sub(pattern_length)?;
    }
    Ok(wrapped)
}

fn scale_interval(delta: i16, numerator: u8, denominator: u8) -> i16 {
    let value = i32::from(delta) * i32::from(numerator);
    let half = i32::from(denominator) / 2;
    let rounded = if value >= 0 {
        (value + half) / i32::from(denominator)
    } else {
        (value - half) / i32::from(denominator)
    };
    i16::try_from(rounded).unwrap_or(if rounded < 0 { i16::MIN } else { i16::MAX })
}

fn apply_variation(
    lane: &MotifLane,
    variation: &MotifVariation,
    pattern_length: MusicalTime,
) -> Result<Vec<WorkingAttack>, MotifError> {
    let mut attacks = base_attacks(lane);
    match variation.kind {
        MotifVariationKind::ExactRepeat => {}
        MotifVariationKind::Transpose { semitones } => {
            for attack in &mut attacks {
                attack.pitch = attack.pitch.saturating_add(i16::from(semitones));
            }
        }
        MotifVariationKind::RhythmicDisplacement { offset } => {
            for attack in &mut attacks {
                attack.start = wrap_time(attack.start.checked_add(offset)?, pattern_length)?;
            }
            attacks.sort_by_key(|attack| (attack.start, attack.source_attack));
        }
        MotifVariationKind::IntervalScale {
            numerator,
            denominator,
        } => {
            let anchor = attacks[0].pitch;
            for attack in &mut attacks {
                attack.pitch = anchor.saturating_add(scale_interval(
                    attack.pitch.saturating_sub(anchor),
                    numerator,
                    denominator,
                ));
            }
        }
        MotifVariationKind::ContourRemap { span_semitones } => {
            let minimum = attacks.iter().map(|attack| attack.pitch).min().unwrap_or(0);
            let maximum = attacks
                .iter()
                .map(|attack| attack.pitch)
                .max()
                .unwrap_or(minimum);
            let range = maximum.saturating_sub(minimum);
            if range > 0 {
                for attack in &mut attacks {
                    attack.pitch = minimum.saturating_add(scale_interval(
                        attack.pitch.saturating_sub(minimum),
                        span_semitones,
                        u8::try_from(range).unwrap_or(u8::MAX),
                    ));
                }
            }
        }
        MotifVariationKind::Fragment {
            start_attack,
            attack_count,
        } => {
            let end = usize::from(start_attack) + usize::from(attack_count);
            attacks = attacks[usize::from(start_attack)..end].to_vec();
        }
        MotifVariationKind::Completion { attack_count } => {
            attacks.truncate(usize::from(attack_count));
        }
        MotifVariationKind::Answer {
            transpose,
            invert_contour,
        } => {
            let original = attacks
                .iter()
                .map(|attack| attack.pitch)
                .collect::<Vec<_>>();
            let anchor = original[0];
            for (index, attack) in attacks.iter_mut().enumerate() {
                let source = original[original.len() - 1 - index];
                let contour = source.saturating_sub(anchor);
                attack.pitch = anchor
                    .saturating_add(if invert_contour {
                        contour.saturating_neg()
                    } else {
                        contour
                    })
                    .saturating_add(i16::from(transpose));
                attack.source_attack = u8::try_from(original.len() - 1 - index).ok();
            }
        }
        MotifVariationKind::OrnamentInsertion {
            every_attacks,
            interval,
        } => {
            let mut output = Vec::with_capacity(attacks.len() * 2);
            for (index, attack) in attacks.iter().cloned().enumerate() {
                output.push(attack.clone());
                if (index + 1) % usize::from(every_attacks) == 0 {
                    let next = attacks.get(index + 1).map_or_else(
                        || attack.start.checked_add(attack.duration),
                        |following| Ok(following.start),
                    )?;
                    let distance = next.checked_sub(attack.start)?;
                    let start = wrap_time(
                        attack.start.checked_add(MusicalTime::new(
                            distance.numerator(),
                            distance.denominator().saturating_mul(2),
                        )?)?,
                        pattern_length,
                    )?;
                    output.push(WorkingAttack {
                        source_attack: None,
                        start,
                        duration: MusicalTime::new(
                            attack.duration.numerator(),
                            attack.duration.denominator().saturating_mul(2),
                        )?,
                        pitch: attack.pitch.saturating_add(i16::from(interval)),
                        velocity: attack.velocity.saturating_mul(3) / 4,
                        ornamental: true,
                    });
                }
            }
            attacks = output;
            attacks.sort_by_key(|attack| (attack.start, attack.source_attack));
        }
        MotifVariationKind::CadenceAdjustment { target_pitch_class } => {
            if let Some(last) = attacks.last_mut() {
                let mut best = last.pitch;
                let mut distance = i16::MAX;
                for pitch in i16::from(lane.lowest_note)..=i16::from(lane.highest_note) {
                    if pitch.rem_euclid(12) == i16::from(target_pitch_class) {
                        let candidate_distance = pitch.abs_diff(last.pitch);
                        if candidate_distance < distance.unsigned_abs() {
                            best = pitch;
                            distance = i16::try_from(candidate_distance).unwrap_or(i16::MAX);
                        }
                    }
                }
                last.pitch = best;
            }
        }
    }
    Ok(attacks)
}

fn pitch_allowed(lane: &MotifLane, pitch: u8) -> bool {
    lane.scale_pitch_class_mask & (1_u16 << (pitch % 12)) != 0
}

fn constrain_pitches(lane: &MotifLane, attacks: &mut [WorkingAttack]) -> Result<(), MotifError> {
    let mut previous = None;
    for attack in attacks {
        let candidate = (lane.lowest_note..=lane.highest_note)
            .filter(|pitch| pitch_allowed(lane, *pitch))
            .filter(|pitch| {
                previous.is_none_or(|prior: u8| pitch.abs_diff(prior) <= lane.maximum_leap)
            })
            .min_by_key(|pitch| (i16::from(*pitch).abs_diff(attack.pitch), *pitch))
            .ok_or(MotifError::NoConstrainedPitch)?;
        attack.pitch = i16::from(candidate);
        previous = Some(candidate);
    }
    Ok(())
}

fn identity_milli(base_count: usize, attacks: &[WorkingAttack]) -> u16 {
    let represented = attacks
        .iter()
        .filter_map(|attack| attack.source_attack)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let coverage = u16::try_from(represented.saturating_mul(600) / base_count).unwrap_or(600);
    let source_order = attacks
        .iter()
        .filter_map(|attack| attack.source_attack)
        .collect::<Vec<_>>();
    let ordered_pairs = source_order
        .windows(2)
        .filter(|pair| pair[0] < pair[1])
        .count();
    let order = if source_order.len() < 2 {
        0
    } else {
        u16::try_from(ordered_pairs.saturating_mul(200) / (source_order.len() - 1)).unwrap_or(200)
    };
    let non_ornamental = attacks.iter().filter(|attack| !attack.ornamental).count();
    let purity =
        u16::try_from(non_ornamental.saturating_mul(200) / attacks.len().max(1)).unwrap_or(200);
    coverage
        .saturating_add(order)
        .saturating_add(purity)
        .min(1_000)
}

fn recent_occurrences(recent: &VecDeque<MotifVariationId>, id: MotifVariationId) -> u8 {
    u8::try_from(recent.iter().filter(|entry| **entry == id).count()).unwrap_or(u8::MAX)
}

pub fn evaluate_motif_variation(
    lane: &MotifLane,
    variation_id: MotifVariationId,
    pattern_length: MusicalTime,
) -> Result<(Vec<MotifAttack>, u16), MotifError> {
    let variation = lane
        .variations
        .iter()
        .find(|variation| variation.id == variation_id)
        .ok_or(MotifError::NoEligibleVariation)?;
    let mut attacks = apply_variation(lane, variation, pattern_length)?;
    constrain_pitches(lane, &mut attacks)?;
    let identity = identity_milli(lane.intervals.len() + 1, &attacks);
    let output = attacks
        .into_iter()
        .enumerate()
        .map(|(index, attack)| {
            Ok(MotifAttack {
                attack: u8::try_from(index).map_err(|_| MotifError::CycleOverflow)?,
                source_attack: attack.source_attack,
                start: attack.start,
                duration: attack.duration,
                pitch: u8::try_from(attack.pitch).map_err(|_| MotifError::NoConstrainedPitch)?,
                velocity: attack.velocity,
                ornamental: attack.ornamental,
            })
        })
        .collect::<Result<Vec<_>, MotifError>>()?;
    Ok((output, identity))
}

#[derive(Debug, Clone)]
pub struct MotifRuntime {
    root_seed: u64,
    lane_id: MotifLaneId,
    next_cycle: u64,
    recent: VecDeque<MotifVariationId>,
}

impl MotifRuntime {
    pub fn new(root_seed: u64, lane: &MotifLane) -> Self {
        Self {
            root_seed,
            lane_id: lane.id,
            next_cycle: 0,
            recent: VecDeque::with_capacity(usize::from(lane.recent_history_capacity)),
        }
    }

    fn generate_cycle(
        &mut self,
        lane: &MotifLane,
        pattern_length: MusicalTime,
        cycle: u64,
    ) -> Result<MotifCycle, MotifError> {
        let mut resolved = Vec::<(MotifVariationId, Vec<WorkingAttack>, u16)>::new();
        let mut diagnostics = Vec::new();
        for variation in &lane.variations {
            let mut attacks = apply_variation(lane, variation, pattern_length)?;
            constrain_pitches(lane, &mut attacks)?;
            let identity = identity_milli(lane.intervals.len() + 1, &attacks);
            if identity < lane.minimum_identity_milli {
                continue;
            }
            let recent = recent_occurrences(&self.recent, variation.id);
            let reduction = u16::from(recent)
                .saturating_mul(lane.recent_history_penalty)
                .min(999);
            let effective = u64::from(variation.weight)
                .saturating_mul(u64::from(identity))
                .saturating_mul(u64::from(1_000_u16.saturating_sub(reduction)))
                / 1_000_000;
            let pitches = attacks
                .iter()
                .map(|attack| u8::try_from(attack.pitch).unwrap_or(0))
                .collect::<Vec<_>>();
            diagnostics.push(MotifCandidateDiagnostic {
                variation_id: variation.id.0,
                name: variation.name.clone(),
                kind: kind_name(&variation.kind).into(),
                base_weight: u64::from(variation.weight),
                effective_weight: effective.max(1),
                identity_milli: identity,
                recent_occurrences: recent,
                attack_count: u8::try_from(attacks.len()).unwrap_or(u8::MAX),
                pitches,
            });
            resolved.push((variation.id, attacks, identity));
        }
        if diagnostics.is_empty() {
            return Err(MotifError::NoEligibleVariation);
        }
        diagnostics.sort_by_key(|candidate| candidate.variation_id);
        resolved.sort_by_key(|candidate| candidate.0);
        let total = diagnostics
            .iter()
            .map(|candidate| candidate.effective_weight)
            .fold(0_u64, u64::saturating_add);
        let roll = derive_seed(
            self.root_seed,
            &[
                b"motif-variation",
                &lane.id.0.to_le_bytes(),
                &cycle.to_le_bytes(),
                &lane.seed_offset.to_le_bytes(),
            ],
        ) % total;
        let mut cursor = 0_u64;
        let index = diagnostics
            .iter()
            .position(|candidate| {
                cursor = cursor.saturating_add(candidate.effective_weight);
                roll < cursor
            })
            .unwrap_or(diagnostics.len() - 1);
        let selected_id = MotifVariationId(diagnostics[index].variation_id);
        let selected_name = diagnostics[index].name.clone();
        let (_, attacks, identity) = resolved
            .into_iter()
            .find(|candidate| candidate.0 == selected_id)
            .ok_or(MotifError::NoEligibleVariation)?;
        self.recent.push_back(selected_id);
        while self.recent.len() > usize::from(lane.recent_history_capacity) {
            self.recent.pop_front();
        }
        let attacks = attacks
            .into_iter()
            .enumerate()
            .map(|(index, attack)| {
                Ok(MotifAttack {
                    attack: u8::try_from(index).map_err(|_| MotifError::CycleOverflow)?,
                    source_attack: attack.source_attack,
                    start: attack.start,
                    duration: attack.duration,
                    pitch: u8::try_from(attack.pitch)
                        .map_err(|_| MotifError::NoConstrainedPitch)?,
                    velocity: attack.velocity,
                    ornamental: attack.ornamental,
                })
            })
            .collect::<Result<Vec<_>, MotifError>>()?;
        Ok(MotifCycle {
            lane_id: lane.id.0,
            cycle,
            selected_variation_id: selected_id.0,
            selected_name,
            identity_milli: identity,
            attacks,
            candidates: diagnostics,
        })
    }

    pub fn resolve_cycle(
        &mut self,
        lane: &MotifLane,
        pattern_length: MusicalTime,
        cycle: u64,
    ) -> Result<MotifCycle, MotifError> {
        if lane.id != self.lane_id || cycle < self.next_cycle {
            *self = Self::new(self.root_seed, lane);
        }
        loop {
            let current = self.next_cycle;
            let generated = self.generate_cycle(lane, pattern_length, current)?;
            self.next_cycle = self
                .next_cycle
                .checked_add(1)
                .ok_or(MotifError::CycleOverflow)?;
            if current == cycle {
                return Ok(generated);
            }
        }
    }
}

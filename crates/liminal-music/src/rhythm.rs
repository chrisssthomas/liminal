use std::collections::BTreeMap;

use liminal_core::{DrumRoleLane, DrumRoleProfile, derive_seed};
use liminal_time::{MusicalTime, TimeError};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum RhythmError {
    #[error("drum-role lane has no candidate positions")]
    NoCandidates,
    #[error("drum-role arithmetic overflowed")]
    Overflow,
    #[error(transparent)]
    Time(#[from] TimeError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumCandidateDiagnostic {
    pub position: MusicalTime,
    pub phase_milli: u16,
    pub metrical_strength_milli: u16,
    pub syncopation_fit_milli: u16,
    pub role_fit_milli: u16,
    pub spacing_fit_milli: u16,
    pub burst_fit_milli: u16,
    pub seeded_detail_milli: u16,
    pub total_score: u64,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumHit {
    pub onset: u16,
    pub start: MusicalTime,
    pub duration: MusicalTime,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub ratchet_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumRoleCycle {
    pub lane_id: u64,
    pub cycle: u64,
    pub role: String,
    pub phrase_position: u16,
    pub requested_onsets: u16,
    pub actual_onsets: u16,
    pub actual_density_milli: u16,
    pub confidence_milli: u16,
    pub hits: Vec<DrumHit>,
    pub candidates: Vec<DrumCandidateDiagnostic>,
}

#[derive(Debug, Clone)]
struct Candidate {
    diagnostic: DrumCandidateDiagnostic,
    random: u16,
}

fn role_name(role: DrumRoleProfile) -> &'static str {
    match role {
        DrumRoleProfile::Anchor => "anchor",
        DrumRoleProfile::Backbeat => "backbeat",
        DrumRoleProfile::Subdivision => "subdivision",
        DrumRoleProfile::Ghost => "ghost",
        DrumRoleProfile::Ornament => "ornament",
        DrumRoleProfile::Fill => "fill",
        DrumRoleProfile::CounterRhythm => "counter_rhythm",
        DrumRoleProfile::Texture => "texture",
    }
}

fn scale_time(
    length: MusicalTime,
    numerator: u16,
    denominator: u16,
) -> Result<MusicalTime, RhythmError> {
    let scaled_numerator = i128::from(length.numerator())
        .checked_mul(i128::from(numerator))
        .ok_or(RhythmError::Overflow)?;
    let scaled_denominator = u64::from(length.denominator())
        .checked_mul(u64::from(denominator))
        .ok_or(RhythmError::Overflow)?;
    MusicalTime::new(
        i64::try_from(scaled_numerator).map_err(|_| RhythmError::Overflow)?,
        u32::try_from(scaled_denominator).map_err(|_| RhythmError::Overflow)?,
    )
    .map_err(Into::into)
}

fn phase_milli(position: MusicalTime, length: MusicalTime) -> Result<u16, RhythmError> {
    let numerator = i128::from(position.numerator())
        .checked_mul(i128::from(length.denominator()))
        .and_then(|value| value.checked_mul(1_000))
        .ok_or(RhythmError::Overflow)?;
    let denominator = i128::from(position.denominator())
        .checked_mul(i128::from(length.numerator()))
        .ok_or(RhythmError::Overflow)?;
    if denominator <= 0 {
        return Err(RhythmError::Overflow);
    }
    u16::try_from((numerator / denominator).clamp(0, 999)).map_err(|_| RhythmError::Overflow)
}

fn circular_distance(left: u16, right: u16) -> u16 {
    let direct = left.abs_diff(right);
    direct.min(1_000_u16.saturating_sub(direct))
}

fn derived_meter(phase: u16) -> u16 {
    if phase == 0 {
        1_000
    } else {
        let quarter_distance = [0_u16, 250, 500, 750]
            .into_iter()
            .map(|target| circular_distance(phase, target))
            .min()
            .unwrap_or(500);
        let eighth_distance = [125_u16, 375, 625, 875]
            .into_iter()
            .map(|target| circular_distance(phase, target))
            .min()
            .unwrap_or(500);
        if quarter_distance <= 8 {
            760
        } else if eighth_distance <= 8 {
            500
        } else {
            260
        }
    }
}

fn metrical_strength(lane: &DrumRoleLane, position: MusicalTime, phase: u16) -> u16 {
    lane.metrical_accents
        .iter()
        .find(|accent| accent.position == position)
        .map_or_else(|| derived_meter(phase), |accent| accent.strength_milli)
}

fn proximity(phase: u16, targets: &[u16], width: u16) -> u16 {
    let distance = targets
        .iter()
        .map(|target| circular_distance(phase, *target))
        .min()
        .unwrap_or(500);
    1_000_u16.saturating_sub(
        u16::try_from((u32::from(distance) * 1_000 / u32::from(width.max(1))).min(1_000))
            .unwrap_or(1_000),
    )
}

fn role_fit(role: DrumRoleProfile, phase: u16, meter: u16, phrase_end: bool, random: u16) -> u16 {
    match role {
        DrumRoleProfile::Anchor => meter,
        DrumRoleProfile::Backbeat => proximity(phase, &[250, 750], 180),
        DrumRoleProfile::Subdivision => 850_u16.saturating_sub(meter.abs_diff(500) / 2),
        DrumRoleProfile::Ghost => {
            let near_backbeat = proximity(phase, &[220, 280, 720, 780], 120);
            u16::try_from(
                u32::from(near_backbeat) * u32::from(1_000_u16.saturating_sub(meter)) / 1_000,
            )
            .unwrap_or(0)
        }
        DrumRoleProfile::Ornament => {
            proximity(phase, &[110, 235, 360, 485, 610, 735, 860, 985], 90)
        }
        DrumRoleProfile::Fill => {
            if phrase_end {
                350_u16.saturating_add(u16::try_from(u32::from(phase) * 650 / 1_000).unwrap_or(0))
            } else {
                u16::try_from(u32::from(phase) * 350 / 1_000).unwrap_or(0)
            }
        }
        DrumRoleProfile::CounterRhythm => 1_000_u16.saturating_sub(meter),
        DrumRoleProfile::Texture => random,
    }
}

fn seeded_detail(project_seed: u64, lane: &DrumRoleLane, cycle: u64, position: MusicalTime) -> u16 {
    u16::try_from(
        derive_seed(
            project_seed,
            &[
                b"drum-role-candidate",
                &lane.id.0.to_le_bytes(),
                &cycle.to_le_bytes(),
                &lane.seed_offset.to_le_bytes(),
                &position.numerator().to_le_bytes(),
                &position.denominator().to_le_bytes(),
            ],
        ) % 1_001,
    )
    .unwrap_or(0)
}

fn target_onsets(lane: &DrumRoleLane, candidates: usize, cycle: u64) -> u16 {
    let rest_adjusted = u32::from(lane.desired_density_milli)
        * (1_000_u32.saturating_sub(u32::from(lane.rest_preference_milli) / 2))
        / 1_000;
    let mut target = u16::try_from(
        (u32::try_from(candidates).unwrap_or(u32::MAX) * rest_adjusted + 500) / 1_000,
    )
    .unwrap_or(u16::MAX)
    .clamp(lane.minimum_onsets, lane.maximum_onsets);
    if lane.role == DrumRoleProfile::Fill {
        let phrase_end = (cycle + 1).is_multiple_of(u64::from(lane.phrase_cycles));
        target = if phrase_end {
            lane.maximum_onsets
        } else {
            target.min(lane.minimum_onsets.saturating_add(1))
        };
    }
    target
}

fn spatial_fits(phase: u16, selected: &[u16]) -> (u16, u16) {
    if selected.is_empty() {
        return (500, 500);
    }
    let nearest = selected
        .iter()
        .map(|other| circular_distance(phase, *other))
        .min()
        .unwrap_or(250);
    let spacing = nearest.saturating_mul(2).min(1_000);
    (spacing, 1_000_u16.saturating_sub(spacing))
}

fn score(lane: &DrumRoleLane, candidate: &mut Candidate, selected: &[u16]) -> u64 {
    let (spacing, burst) = spatial_fits(candidate.diagnostic.phase_milli, selected);
    candidate.diagnostic.spacing_fit_milli = spacing;
    candidate.diagnostic.burst_fit_milli = burst;
    let detail_weight = 1_000_u64.saturating_sub(u64::from(lane.regularity_milli));
    let score = u64::from(candidate.diagnostic.syncopation_fit_milli) * 260
        + u64::from(candidate.diagnostic.role_fit_milli) * 420
        + u64::from(spacing) * u64::from(lane.regularity_milli) * 180 / 1_000
        + u64::from(burst) * u64::from(lane.burstiness_milli) * 180 / 1_000
        + u64::from(candidate.random) * detail_weight * 140 / 1_000;
    candidate.diagnostic.total_score = score;
    score
}

fn ratchet_count(lane: &DrumRoleLane, phase: u16, random: u16, phrase_end: bool) -> u8 {
    if lane.ratchet_maximum == 1 {
        return 1;
    }
    let eligible = match lane.role {
        DrumRoleProfile::Fill => phrase_end && phase >= 500,
        DrumRoleProfile::Ornament | DrumRoleProfile::Texture => random < lane.burstiness_milli,
        _ => lane.burstiness_milli >= 750 && random < lane.burstiness_milli / 3,
    };
    if !eligible {
        return 1;
    }
    1 + u8::try_from(u64::from(random) % u64::from(lane.ratchet_maximum)).unwrap_or(0)
}

pub fn evaluate_drum_role_cycle(
    project_seed: u64,
    lane: &DrumRoleLane,
    pattern_length: MusicalTime,
    cycle: u64,
) -> Result<DrumRoleCycle, RhythmError> {
    let mut positions = BTreeMap::new();
    for subdivision in &lane.allowed_subdivisions {
        for step in 0..*subdivision {
            let position = scale_time(pattern_length, step, *subdivision)?;
            positions.entry(position).or_insert(*subdivision);
        }
    }
    if positions.is_empty() {
        return Err(RhythmError::NoCandidates);
    }
    let phrase_position = u16::try_from(cycle % u64::from(lane.phrase_cycles)).unwrap_or(0);
    let phrase_end = phrase_position + 1 == lane.phrase_cycles;
    let mut candidates = positions
        .keys()
        .copied()
        .map(|position| {
            let phase = phase_milli(position, pattern_length)?;
            let meter = metrical_strength(lane, position, phase);
            let random = seeded_detail(project_seed, lane, cycle, position);
            let sync = u16::try_from(
                (u32::from(meter) * u32::from(1_000 - lane.syncopation_milli)
                    + u32::from(1_000 - meter) * u32::from(lane.syncopation_milli))
                    / 1_000,
            )
            .unwrap_or(0);
            Ok(Candidate {
                diagnostic: DrumCandidateDiagnostic {
                    position,
                    phase_milli: phase,
                    metrical_strength_milli: meter,
                    syncopation_fit_milli: sync,
                    role_fit_milli: role_fit(lane.role, phase, meter, phrase_end, random),
                    spacing_fit_milli: 500,
                    burst_fit_milli: 500,
                    seeded_detail_milli: random,
                    total_score: 0,
                    selected: false,
                },
                random,
            })
        })
        .collect::<Result<Vec<_>, RhythmError>>()?;
    let requested = target_onsets(lane, candidates.len(), cycle);
    let mut selected_phases = Vec::with_capacity(usize::from(requested));
    for _ in 0..requested {
        let next = candidates
            .iter_mut()
            .enumerate()
            .filter(|(_, candidate)| !candidate.diagnostic.selected)
            .map(|(index, candidate)| {
                let candidate_score = score(lane, candidate, &selected_phases);
                (
                    candidate_score,
                    std::cmp::Reverse(candidate.diagnostic.position),
                    index,
                )
            })
            .max();
        let Some((_, _, index)) = next else {
            break;
        };
        candidates[index].diagnostic.selected = true;
        selected_phases.push(candidates[index].diagnostic.phase_milli);
    }
    let selected_score_sum = candidates
        .iter()
        .filter(|candidate| candidate.diagnostic.selected)
        .map(|candidate| candidate.diagnostic.total_score)
        .sum::<u64>();
    let selected_count = candidates
        .iter()
        .filter(|candidate| candidate.diagnostic.selected)
        .count();
    let maximum_score = 1_000_u64 * (260 + 420 + 180 + 180 + 140);
    let confidence = if selected_count == 0 {
        0
    } else {
        u16::try_from(
            (selected_score_sum * 1_000
                / u64::try_from(selected_count).unwrap_or(1)
                / maximum_score)
                .min(1_000),
        )
        .unwrap_or(0)
    };
    let velocity_span = lane.maximum_velocity - lane.minimum_velocity;
    let mut hits = candidates
        .iter()
        .filter(|candidate| candidate.diagnostic.selected)
        .map(|candidate| {
            let expression = (u32::from(candidate.diagnostic.metrical_strength_milli) * 2
                + u32::from(candidate.diagnostic.role_fit_milli)
                + u32::from(candidate.random))
                / 4;
            let mut velocity = lane.minimum_velocity.saturating_add(
                u8::try_from(u32::from(velocity_span) * expression / 1_000)
                    .unwrap_or(velocity_span),
            );
            if lane.role == DrumRoleProfile::Ghost {
                velocity = velocity.min(lane.minimum_velocity.saturating_add(velocity_span / 2));
            }
            DrumHit {
                onset: 0,
                start: candidate.diagnostic.position,
                duration: lane.duration,
                pitch: lane.pitch,
                velocity,
                channel: lane.channel,
                ratchet_count: ratchet_count(
                    lane,
                    candidate.diagnostic.phase_milli,
                    candidate.random,
                    phrase_end,
                ),
            }
        })
        .collect::<Vec<_>>();
    hits.sort_by_key(|hit| hit.start);
    for (index, hit) in hits.iter_mut().enumerate() {
        hit.onset = u16::try_from(index).unwrap_or(u16::MAX);
    }
    candidates.sort_by_key(|candidate| candidate.diagnostic.position);
    let actual_onsets = u16::try_from(hits.len()).unwrap_or(u16::MAX);
    let actual_density_milli = u16::try_from(
        u32::from(actual_onsets) * 1_000 / u32::try_from(candidates.len()).unwrap_or(1),
    )
    .unwrap_or(1_000);
    Ok(DrumRoleCycle {
        lane_id: lane.id.0,
        cycle,
        role: role_name(lane.role).into(),
        phrase_position,
        requested_onsets: requested,
        actual_onsets,
        actual_density_milli,
        confidence_milli: confidence,
        hits,
        candidates: candidates
            .into_iter()
            .map(|candidate| candidate.diagnostic)
            .collect(),
    })
}

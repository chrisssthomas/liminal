use std::collections::{BTreeMap, VecDeque};

use liminal_core::{
    HarmonyChord, HarmonyChordId, HarmonyLane, HarmonyLaneId, VoiceLeadingSettings, derive_seed,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const VOICING_BEAM_WIDTH: usize = 128;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HarmonyError {
    #[error("harmony lane initial chord does not exist")]
    MissingInitialChord,
    #[error("harmony chord {0} does not exist")]
    MissingChord(u64),
    #[error("harmony chord {chord_id} has no eligible transition at tension {tension_milli}")]
    NoEligibleTransition { chord_id: u64, tension_milli: u16 },
    #[error("harmony chord {0} has no voicing within the configured range, spacing, and pins")]
    NoVoicing(u64),
    #[error("harmony cycle or step arithmetic overflowed")]
    CycleOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyCandidateDiagnostic {
    pub chord_id: u64,
    pub symbol: String,
    pub base_weight: u64,
    pub effective_weight: u64,
    pub tension_distance_milli: u16,
    pub common_pitch_classes: u8,
    pub recent_occurrences: u8,
    pub voice_leading_cost: u64,
    pub pitches: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyStep {
    pub step: u8,
    pub global_step: u64,
    pub desired_tension_milli: u16,
    pub selected_chord_id: u64,
    pub selected_symbol: String,
    pub pitches: Vec<u8>,
    pub candidates: Vec<HarmonyCandidateDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyCycle {
    pub lane_id: u64,
    pub cycle: u64,
    pub steps: Vec<HarmonyStep>,
}

#[derive(Debug, Clone)]
struct VoicingCandidate {
    pitches: Vec<u8>,
    cost: i64,
}

fn chord_by_id(lane: &HarmonyLane, id: HarmonyChordId) -> Result<&HarmonyChord, HarmonyError> {
    lane.chords
        .iter()
        .find(|chord| chord.id == id)
        .ok_or(HarmonyError::MissingChord(id.0))
}

fn pitch_class_allowed(mask: u16, pitch: u8) -> bool {
    mask & (1_u16 << (pitch % 12)) != 0
}

fn voice_anchor(settings: &VoiceLeadingSettings, index: usize) -> u8 {
    let span = u16::from(settings.highest_note - settings.lowest_note);
    let offset = span.saturating_mul(u16::try_from(index + 1).unwrap_or(u16::MAX))
        / u16::from(settings.voice_count + 1);
    settings
        .lowest_note
        .saturating_add(u8::try_from(offset).unwrap_or(u8::MAX))
}

fn movement_cost(settings: &VoiceLeadingSettings, previous: &[u8], index: usize, pitch: u8) -> i64 {
    let reference = previous
        .get(index)
        .copied()
        .unwrap_or_else(|| voice_anchor(settings, index));
    let movement = u64::from(pitch.abs_diff(reference));
    let mut cost = movement.saturating_mul(u64::from(settings.movement_weight));
    if index == 0 {
        cost =
            cost.saturating_add(movement.saturating_mul(u64::from(settings.bass_movement_weight)));
    }
    let excess = pitch
        .abs_diff(reference)
        .saturating_sub(settings.maximum_voice_leap);
    cost = cost.saturating_add(u64::from(excess).saturating_mul(u64::from(settings.leap_penalty)));
    let reward = if pitch == reference {
        u64::from(settings.common_tone_reward)
    } else {
        0
    };
    i64::try_from(cost).unwrap_or(i64::MAX) - i64::try_from(reward).unwrap_or(i64::MAX)
}

fn parallel_motion_cost(settings: &VoiceLeadingSettings, previous: &[u8], next: &[u8]) -> i64 {
    if previous.len() != next.len() {
        return 0;
    }
    let count = previous
        .windows(2)
        .zip(next.windows(2))
        .filter(|(before, after)| {
            let before_interval = before[1].abs_diff(before[0]) % 12;
            let after_interval = after[1].abs_diff(after[0]) % 12;
            let lower_motion = i16::from(after[0]) - i16::from(before[0]);
            let upper_motion = i16::from(after[1]) - i16::from(before[1]);
            matches!(before_interval, 0 | 7)
                && before_interval == after_interval
                && lower_motion != 0
                && lower_motion.signum() == upper_motion.signum()
        })
        .count();
    i64::try_from(count)
        .unwrap_or(i64::MAX)
        .saturating_mul(i64::from(settings.parallel_motion_penalty))
}

fn best_voicing(
    chord: &HarmonyChord,
    settings: &VoiceLeadingSettings,
    previous: &[u8],
) -> Result<(Vec<u8>, u64), HarmonyError> {
    let mut beam = vec![VoicingCandidate {
        pitches: Vec::new(),
        cost: 0,
    }];
    for index in 0..usize::from(settings.voice_count) {
        let mut next = Vec::new();
        for partial in &beam {
            let minimum = partial.pitches.last().map_or(settings.lowest_note, |last| {
                last.saturating_add(settings.minimum_spacing)
            });
            let maximum = partial
                .pitches
                .last()
                .map_or(settings.highest_note, |last| {
                    last.saturating_add(settings.maximum_spacing)
                        .min(settings.highest_note)
                });
            let pitches = if let Some(pinned) = settings.pinned_voices[index] {
                vec![pinned]
            } else {
                (minimum..=maximum).collect::<Vec<_>>()
            };
            for pitch in pitches {
                if pitch < minimum || pitch > maximum {
                    continue;
                }
                let allowed = if index == 0 {
                    chord.bass_pitch_class.map_or_else(
                        || pitch_class_allowed(chord.pitch_class_mask, pitch),
                        |bass| pitch % 12 == bass,
                    )
                } else {
                    pitch_class_allowed(chord.pitch_class_mask, pitch)
                };
                if !allowed {
                    continue;
                }
                let remaining = usize::from(settings.voice_count).saturating_sub(index + 1);
                let required = u16::from(pitch).saturating_add(
                    u16::from(settings.minimum_spacing)
                        .saturating_mul(u16::try_from(remaining).unwrap_or(u16::MAX)),
                );
                if required > u16::from(settings.highest_note) {
                    continue;
                }
                let mut candidate = partial.clone();
                candidate.cost = candidate
                    .cost
                    .saturating_add(movement_cost(settings, previous, index, pitch));
                if pitch % 12 == chord.root_pitch_class
                    && candidate
                        .pitches
                        .iter()
                        .any(|existing| existing % 12 == chord.root_pitch_class)
                {
                    candidate.cost = candidate
                        .cost
                        .saturating_sub(i64::from(settings.root_doubling_reward));
                }
                candidate.pitches.push(pitch);
                next.push(candidate);
            }
        }
        next.sort_by(|left, right| (left.cost, &left.pitches).cmp(&(right.cost, &right.pitches)));
        next.truncate(VOICING_BEAM_WIDTH);
        if next.is_empty() {
            return Err(HarmonyError::NoVoicing(chord.id.0));
        }
        beam = next;
    }
    let mut completed = beam
        .into_iter()
        .map(|mut candidate| {
            candidate.cost = candidate.cost.saturating_add(parallel_motion_cost(
                settings,
                previous,
                &candidate.pitches,
            ));
            candidate
        })
        .collect::<Vec<_>>();
    completed.sort_by(|left, right| (left.cost, &left.pitches).cmp(&(right.cost, &right.pitches)));
    let best = completed
        .into_iter()
        .next()
        .ok_or(HarmonyError::NoVoicing(chord.id.0))?;
    Ok((
        best.pitches,
        u64::try_from(best.cost.max(0)).unwrap_or(u64::MAX),
    ))
}

fn common_pitch_classes(left: &HarmonyChord, right: &HarmonyChord) -> u8 {
    u8::try_from((left.pitch_class_mask & right.pitch_class_mask).count_ones()).unwrap_or(12)
}

fn recent_occurrences(history: &VecDeque<HarmonyChordId>, id: HarmonyChordId) -> u8 {
    u8::try_from(history.iter().filter(|recent| **recent == id).count()).unwrap_or(u8::MAX)
}

fn effective_weight(
    lane: &HarmonyLane,
    base_weight: u64,
    tension_distance: u16,
    common: u8,
    recent: u8,
    voice_cost: u64,
) -> u64 {
    let tension_factor = u128::from(1_001_u16.saturating_sub(tension_distance));
    let common_factor = 1_000_u128.saturating_add(
        u128::from(common).saturating_mul(u128::from(lane.voice_leading.common_tone_reward)),
    );
    let recent_reduction = u16::from(recent)
        .saturating_mul(lane.recent_history_penalty)
        .min(999);
    let recent_factor = u128::from(1_000_u16.saturating_sub(recent_reduction));
    let numerator = u128::from(base_weight)
        .saturating_mul(tension_factor)
        .saturating_mul(common_factor)
        .saturating_mul(recent_factor);
    let denominator = 1_000_u128
        .saturating_mul(1_000)
        .saturating_mul(1_000_u128.saturating_add(u128::from(voice_cost)));
    u64::try_from((numerator / denominator).max(1)).unwrap_or(u64::MAX)
}

#[derive(Debug, Clone)]
pub struct HarmonyRuntime {
    root_seed: u64,
    lane_id: HarmonyLaneId,
    next_cycle: u64,
    current_chord: Option<HarmonyChordId>,
    current_voicing: Vec<u8>,
    recent: VecDeque<HarmonyChordId>,
}

impl HarmonyRuntime {
    pub fn new(root_seed: u64, lane: &HarmonyLane) -> Self {
        Self {
            root_seed,
            lane_id: lane.id,
            next_cycle: 0,
            current_chord: None,
            current_voicing: Vec::new(),
            recent: VecDeque::with_capacity(usize::from(lane.recent_history_capacity)),
        }
    }

    fn reset(&mut self, lane: &HarmonyLane) {
        *self = Self::new(self.root_seed, lane);
    }

    fn remember(&mut self, lane: &HarmonyLane, chord: HarmonyChordId) {
        self.recent.push_back(chord);
        while self.recent.len() > usize::from(lane.recent_history_capacity) {
            self.recent.pop_front();
        }
    }

    fn generate_cycle(
        &mut self,
        lane: &HarmonyLane,
        cycle: u64,
    ) -> Result<HarmonyCycle, HarmonyError> {
        let mut steps = Vec::with_capacity(usize::from(lane.steps_per_cycle));
        for step in 0..lane.steps_per_cycle {
            let global_step = cycle
                .checked_mul(u64::from(lane.steps_per_cycle))
                .and_then(|value| value.checked_add(u64::from(step)))
                .ok_or(HarmonyError::CycleOverflow)?;
            let desired = lane.tension_curve[usize::from(step) % lane.tension_curve.len()];
            let (selected, pitches, diagnostics) = if let Some(current_id) = self.current_chord {
                let current = chord_by_id(lane, current_id)?;
                let mut bases = BTreeMap::<HarmonyChordId, u64>::new();
                for transition in lane.transitions.iter().filter(|transition| {
                    transition.from == current_id
                        && transition.minimum_tension_milli <= desired
                        && desired <= transition.maximum_tension_milli
                }) {
                    let entry = bases.entry(transition.to).or_default();
                    *entry = entry.saturating_add(u64::from(transition.weight));
                }
                if bases.is_empty() {
                    return Err(HarmonyError::NoEligibleTransition {
                        chord_id: current_id.0,
                        tension_milli: desired,
                    });
                }
                let mut candidates = Vec::with_capacity(bases.len());
                for (id, base_weight) in bases {
                    let chord = chord_by_id(lane, id)?;
                    let (voicing, voice_cost) =
                        best_voicing(chord, &lane.voice_leading, &self.current_voicing)?;
                    let tension_distance = chord.tension_milli.abs_diff(desired);
                    let common = common_pitch_classes(current, chord);
                    let recent = recent_occurrences(&self.recent, id);
                    candidates.push(HarmonyCandidateDiagnostic {
                        chord_id: id.0,
                        symbol: chord.symbol.clone(),
                        base_weight,
                        effective_weight: effective_weight(
                            lane,
                            base_weight,
                            tension_distance,
                            common,
                            recent,
                            voice_cost,
                        ),
                        tension_distance_milli: tension_distance,
                        common_pitch_classes: common,
                        recent_occurrences: recent,
                        voice_leading_cost: voice_cost,
                        pitches: voicing,
                    });
                }
                candidates.sort_by_key(|candidate| candidate.chord_id);
                let total = candidates.iter().fold(0_u64, |sum, candidate| {
                    sum.saturating_add(candidate.effective_weight)
                });
                let roll = derive_seed(
                    self.root_seed,
                    &[
                        b"harmony-transition",
                        &self.lane_id.0.to_le_bytes(),
                        &global_step.to_le_bytes(),
                        &current_id.0.to_le_bytes(),
                        &lane.seed_offset.to_le_bytes(),
                    ],
                ) % total;
                let mut cursor = 0_u64;
                let selected_index = candidates
                    .iter()
                    .position(|candidate| {
                        cursor = cursor.saturating_add(candidate.effective_weight);
                        roll < cursor
                    })
                    .unwrap_or(candidates.len() - 1);
                let selected = HarmonyChordId(candidates[selected_index].chord_id);
                let pitches = candidates[selected_index].pitches.clone();
                (selected, pitches, candidates)
            } else {
                let chord = lane
                    .chords
                    .iter()
                    .find(|chord| chord.id == lane.initial_chord)
                    .ok_or(HarmonyError::MissingInitialChord)?;
                let (pitches, voice_cost) =
                    best_voicing(chord, &lane.voice_leading, &self.current_voicing)?;
                (
                    chord.id,
                    pitches.clone(),
                    vec![HarmonyCandidateDiagnostic {
                        chord_id: chord.id.0,
                        symbol: chord.symbol.clone(),
                        base_weight: 1,
                        effective_weight: 1,
                        tension_distance_milli: chord.tension_milli.abs_diff(desired),
                        common_pitch_classes: 0,
                        recent_occurrences: 0,
                        voice_leading_cost: voice_cost,
                        pitches,
                    }],
                )
            };
            let chord = chord_by_id(lane, selected)?;
            self.current_chord = Some(selected);
            self.current_voicing.clone_from(&pitches);
            self.remember(lane, selected);
            steps.push(HarmonyStep {
                step,
                global_step,
                desired_tension_milli: desired,
                selected_chord_id: selected.0,
                selected_symbol: chord.symbol.clone(),
                pitches,
                candidates: diagnostics,
            });
        }
        Ok(HarmonyCycle {
            lane_id: lane.id.0,
            cycle,
            steps,
        })
    }

    pub fn resolve_cycle(
        &mut self,
        lane: &HarmonyLane,
        cycle: u64,
    ) -> Result<HarmonyCycle, HarmonyError> {
        if lane.id != self.lane_id || cycle < self.next_cycle {
            self.reset(lane);
        }
        loop {
            let current = self.next_cycle;
            let generated = self.generate_cycle(lane, current)?;
            self.next_cycle = self
                .next_cycle
                .checked_add(1)
                .ok_or(HarmonyError::CycleOverflow)?;
            if current == cycle {
                return Ok(generated);
            }
        }
    }
}

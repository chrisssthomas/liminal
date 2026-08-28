use liminal_core::{
    MotifLane, MotifLaneId, MotifVariation, MotifVariationId, MotifVariationKind, PatternId,
    Project, TrackId,
};
use liminal_engine::{evaluate_motif_cycle, freeze_motif_lane_cycle};
use liminal_music::MotifCycle;
use serde::Deserialize;

use crate::project_state::commit_project;
use crate::runtime_state::AppState;
use crate::time_update::TimeUpdate;
use crate::transform_commands::require_stopped;
use crate::ui::ui_project;
use crate::ui_dto::UiProject;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum MotifVariationKindUpdate {
    ExactRepeat,
    Transpose { semitones: i8 },
    RhythmicDisplacement { offset: TimeUpdate },
    IntervalScale { numerator: u8, denominator: u8 },
    ContourRemap { span_semitones: u8 },
    Fragment { start_attack: u8, attack_count: u8 },
    Completion { attack_count: u8 },
    Answer { transpose: i8, invert_contour: bool },
    OrnamentInsertion { every_attacks: u8, interval: i8 },
    CadenceAdjustment { target_pitch_class: u8 },
}

impl TryFrom<MotifVariationKindUpdate> for MotifVariationKind {
    type Error = String;

    fn try_from(value: MotifVariationKindUpdate) -> Result<Self, Self::Error> {
        Ok(match value {
            MotifVariationKindUpdate::ExactRepeat => Self::ExactRepeat,
            MotifVariationKindUpdate::Transpose { semitones } => Self::Transpose { semitones },
            MotifVariationKindUpdate::RhythmicDisplacement { offset } => {
                Self::RhythmicDisplacement {
                    offset: offset.try_into()?,
                }
            }
            MotifVariationKindUpdate::IntervalScale {
                numerator,
                denominator,
            } => Self::IntervalScale {
                numerator,
                denominator,
            },
            MotifVariationKindUpdate::ContourRemap { span_semitones } => {
                Self::ContourRemap { span_semitones }
            }
            MotifVariationKindUpdate::Fragment {
                start_attack,
                attack_count,
            } => Self::Fragment {
                start_attack,
                attack_count,
            },
            MotifVariationKindUpdate::Completion { attack_count } => {
                Self::Completion { attack_count }
            }
            MotifVariationKindUpdate::Answer {
                transpose,
                invert_contour,
            } => Self::Answer {
                transpose,
                invert_contour,
            },
            MotifVariationKindUpdate::OrnamentInsertion {
                every_attacks,
                interval,
            } => Self::OrnamentInsertion {
                every_attacks,
                interval,
            },
            MotifVariationKindUpdate::CadenceAdjustment { target_pitch_class } => {
                Self::CadenceAdjustment { target_pitch_class }
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MotifVariationUpdate {
    id: u64,
    name: String,
    weight: u16,
    variation: MotifVariationKindUpdate,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MotifLaneUpdate {
    lane_id: Option<u64>,
    name: String,
    track_id: u64,
    pattern_id: u64,
    anchor_pitch: u8,
    intervals: Vec<i8>,
    rhythm: Vec<TimeUpdate>,
    durations: Vec<TimeUpdate>,
    accents: Vec<u8>,
    scale_root: u8,
    scale_pitch_class_mask: u16,
    lowest_note: u8,
    highest_note: u8,
    maximum_leap: u8,
    variations: Vec<MotifVariationUpdate>,
    minimum_identity_milli: u16,
    recent_history_capacity: u8,
    recent_history_penalty: u16,
    seed_offset: String,
    channel: u8,
    enabled: bool,
}

fn next_lane_id(project: &Project) -> Result<MotifLaneId, String> {
    project
        .motif_lanes
        .iter()
        .map(|lane| lane.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .map(MotifLaneId)
        .ok_or_else(|| "motif lane identifier space is exhausted".to_owned())
}

fn lane_from_update(project: &Project, update: MotifLaneUpdate) -> Result<MotifLane, String> {
    let id = match update.lane_id {
        Some(id) => MotifLaneId(id),
        None => next_lane_id(project)?,
    };
    Ok(MotifLane {
        id,
        name: update.name,
        track_id: TrackId(update.track_id),
        pattern_id: PatternId(update.pattern_id),
        anchor_pitch: update.anchor_pitch,
        intervals: update.intervals,
        rhythm: update
            .rhythm
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<_, _>>()?,
        durations: update
            .durations
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<_, _>>()?,
        accents: update.accents,
        scale_root: update.scale_root,
        scale_pitch_class_mask: update.scale_pitch_class_mask,
        lowest_note: update.lowest_note,
        highest_note: update.highest_note,
        maximum_leap: update.maximum_leap,
        variations: update
            .variations
            .into_iter()
            .map(|variation| {
                Ok(MotifVariation {
                    id: MotifVariationId(variation.id),
                    name: variation.name,
                    weight: variation.weight,
                    kind: variation.variation.try_into()?,
                })
            })
            .collect::<Result<_, String>>()?,
        minimum_identity_milli: update.minimum_identity_milli,
        recent_history_capacity: update.recent_history_capacity,
        recent_history_penalty: update.recent_history_penalty,
        seed_offset: update
            .seed_offset
            .parse::<u64>()
            .map_err(|_| "motif seed offset must be an unsigned 64-bit integer".to_owned())?,
        channel: update.channel,
        enabled: update.enabled,
    })
}

fn configured_candidate(project: &Project, update: MotifLaneUpdate) -> Result<Project, String> {
    let mut candidate = project.clone();
    let lane = lane_from_update(project, update)?;
    match candidate
        .motif_lanes
        .iter()
        .position(|existing| existing.id == lane.id)
    {
        Some(index) => candidate.motif_lanes[index] = lane,
        None => candidate.motif_lanes.push(lane),
    }
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

#[tauri::command]
pub(super) fn upsert_motif_lane(
    state: tauri::State<AppState>,
    request: MotifLaneUpdate,
) -> Result<UiProject, String> {
    require_stopped(&state, "changing a motif lane")?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = configured_candidate(&project, request)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn preview_motif_cycle(
    state: tauri::State<AppState>,
    lane_id: u64,
    cycle: i64,
) -> Result<MotifCycle, String> {
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    evaluate_motif_cycle(&project, MotifLaneId(lane_id), cycle).map_err(|error| error.to_string())
}

#[tauri::command]
pub(super) fn freeze_motif_cycle(
    state: tauri::State<AppState>,
    lane_id: u64,
    cycle: i64,
) -> Result<UiProject, String> {
    require_stopped(&state, "freezing a motif lane")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    freeze_motif_lane_cycle(&mut candidate, MotifLaneId(lane_id), cycle)
        .map_err(|error| error.to_string())?;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::foundation_project;

    fn update() -> MotifLaneUpdate {
        MotifLaneUpdate {
            lane_id: None,
            name: "Question and answer".into(),
            track_id: 3,
            pattern_id: 1,
            anchor_pitch: 62,
            intervals: vec![2, -1, 4],
            rhythm: vec![
                TimeUpdate {
                    numerator: 0,
                    denominator: 1,
                },
                TimeUpdate {
                    numerator: 1,
                    denominator: 4,
                },
                TimeUpdate {
                    numerator: 1,
                    denominator: 2,
                },
                TimeUpdate {
                    numerator: 3,
                    denominator: 4,
                },
            ],
            durations: vec![TimeUpdate {
                numerator: 1,
                denominator: 8,
            }],
            accents: vec![105, 82, 94, 112],
            scale_root: 2,
            scale_pitch_class_mask: 2_741,
            lowest_note: 50,
            highest_note: 86,
            maximum_leap: 12,
            variations: vec![
                MotifVariationUpdate {
                    id: 1,
                    name: "Statement".into(),
                    weight: 8,
                    variation: MotifVariationKindUpdate::ExactRepeat,
                },
                MotifVariationUpdate {
                    id: 2,
                    name: "Answer".into(),
                    weight: 5,
                    variation: MotifVariationKindUpdate::Answer {
                        transpose: 5,
                        invert_contour: true,
                    },
                },
            ],
            minimum_identity_milli: 500,
            recent_history_capacity: 6,
            recent_history_penalty: 220,
            seed_offset: "77".into(),
            channel: 1,
            enabled: true,
        }
    }

    #[test]
    fn motif_update_is_transactional_validated_and_previewable() {
        let project = foundation_project();
        let candidate = configured_candidate(&project, update()).unwrap();
        assert!(project.motif_lanes.is_empty());
        assert_eq!(candidate.motif_lanes.len(), 1);
        let preview = evaluate_motif_cycle(&candidate, MotifLaneId(1), 0).unwrap();
        assert!(preview.identity_milli >= 500);
        assert!(!preview.attacks.is_empty());

        let mut invalid = update();
        invalid.rhythm.pop();
        assert!(configured_candidate(&project, invalid).is_err());
        assert!(project.motif_lanes.is_empty());
    }

    #[test]
    fn motif_update_preserves_identity_and_freezes_to_editable_notes() {
        let project = configured_candidate(&foundation_project(), update()).unwrap();
        let mut replacement = update();
        replacement.lane_id = Some(1);
        replacement.name = "Renamed".into();
        let mut candidate = configured_candidate(&project, replacement).unwrap();
        assert_eq!(candidate.motif_lanes.len(), 1);
        assert_eq!(candidate.motif_lanes[0].name, "Renamed");
        let count = freeze_motif_lane_cycle(&mut candidate, MotifLaneId(1), 0).unwrap();
        assert!(count >= 2);
        assert!(!candidate.motif_lanes[0].enabled);
    }
}

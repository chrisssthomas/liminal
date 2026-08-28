use liminal_core::{
    DrumRoleLane, DrumRoleLaneId, DrumRoleProfile, MetricalAccent, PatternId, Project, TrackId,
};
use liminal_engine::{evaluate_drum_role_lane_cycle, freeze_drum_role_lane_cycle};
use liminal_music::DrumRoleCycle;
use serde::Deserialize;

use crate::project_state::commit_project;
use crate::runtime_state::AppState;
use crate::time_update::TimeUpdate;
use crate::transform_commands::require_stopped;
use crate::ui::ui_project;
use crate::ui_dto::UiProject;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DrumRoleProfileUpdate {
    Anchor,
    Backbeat,
    Subdivision,
    Ghost,
    Ornament,
    Fill,
    CounterRhythm,
    Texture,
}

impl From<DrumRoleProfileUpdate> for DrumRoleProfile {
    fn from(value: DrumRoleProfileUpdate) -> Self {
        match value {
            DrumRoleProfileUpdate::Anchor => Self::Anchor,
            DrumRoleProfileUpdate::Backbeat => Self::Backbeat,
            DrumRoleProfileUpdate::Subdivision => Self::Subdivision,
            DrumRoleProfileUpdate::Ghost => Self::Ghost,
            DrumRoleProfileUpdate::Ornament => Self::Ornament,
            DrumRoleProfileUpdate::Fill => Self::Fill,
            DrumRoleProfileUpdate::CounterRhythm => Self::CounterRhythm,
            DrumRoleProfileUpdate::Texture => Self::Texture,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MetricalAccentUpdate {
    position: TimeUpdate,
    strength_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DrumRoleLaneUpdate {
    lane_id: Option<u64>,
    name: String,
    track_id: u64,
    pattern_id: u64,
    role: DrumRoleProfileUpdate,
    pitch: u8,
    channel: u8,
    allowed_subdivisions: Vec<u16>,
    metrical_accents: Vec<MetricalAccentUpdate>,
    allow_tuplets: bool,
    minimum_onsets: u16,
    maximum_onsets: u16,
    desired_density_milli: u16,
    syncopation_milli: u16,
    regularity_milli: u16,
    burstiness_milli: u16,
    rest_preference_milli: u16,
    phrase_cycles: u16,
    minimum_velocity: u8,
    maximum_velocity: u8,
    duration: TimeUpdate,
    ratchet_maximum: u8,
    seed_offset: String,
    enabled: bool,
}

fn next_lane_id(project: &Project) -> Result<DrumRoleLaneId, String> {
    project
        .drum_role_lanes
        .iter()
        .map(|lane| lane.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .map(DrumRoleLaneId)
        .ok_or_else(|| "drum-role lane identifier space is exhausted".to_owned())
}

fn lane_from_update(project: &Project, update: DrumRoleLaneUpdate) -> Result<DrumRoleLane, String> {
    let id = match update.lane_id {
        Some(id) => DrumRoleLaneId(id),
        None => next_lane_id(project)?,
    };
    Ok(DrumRoleLane {
        id,
        name: update.name,
        track_id: TrackId(update.track_id),
        pattern_id: PatternId(update.pattern_id),
        role: update.role.into(),
        pitch: update.pitch,
        channel: update.channel,
        allowed_subdivisions: update.allowed_subdivisions,
        metrical_accents: update
            .metrical_accents
            .into_iter()
            .map(|accent| {
                Ok(MetricalAccent {
                    position: accent.position.try_into()?,
                    strength_milli: accent.strength_milli,
                })
            })
            .collect::<Result<_, String>>()?,
        allow_tuplets: update.allow_tuplets,
        minimum_onsets: update.minimum_onsets,
        maximum_onsets: update.maximum_onsets,
        desired_density_milli: update.desired_density_milli,
        syncopation_milli: update.syncopation_milli,
        regularity_milli: update.regularity_milli,
        burstiness_milli: update.burstiness_milli,
        rest_preference_milli: update.rest_preference_milli,
        phrase_cycles: update.phrase_cycles,
        minimum_velocity: update.minimum_velocity,
        maximum_velocity: update.maximum_velocity,
        duration: update.duration.try_into()?,
        ratchet_maximum: update.ratchet_maximum,
        seed_offset: update
            .seed_offset
            .parse::<u64>()
            .map_err(|_| "drum-role seed offset must be an unsigned 64-bit integer".to_owned())?,
        enabled: update.enabled,
    })
}

fn configured_candidate(project: &Project, update: DrumRoleLaneUpdate) -> Result<Project, String> {
    let mut candidate = project.clone();
    let lane = lane_from_update(project, update)?;
    match candidate
        .drum_role_lanes
        .iter()
        .position(|existing| existing.id == lane.id)
    {
        Some(index) => candidate.drum_role_lanes[index] = lane,
        None => candidate.drum_role_lanes.push(lane),
    }
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

#[tauri::command]
pub(super) fn upsert_drum_role_lane(
    state: tauri::State<AppState>,
    request: DrumRoleLaneUpdate,
) -> Result<UiProject, String> {
    require_stopped(&state, "changing a drum-role lane")?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = configured_candidate(&project, request)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn preview_drum_role_cycle(
    state: tauri::State<AppState>,
    lane_id: u64,
    cycle: i64,
) -> Result<DrumRoleCycle, String> {
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    evaluate_drum_role_lane_cycle(&project, DrumRoleLaneId(lane_id), cycle)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(super) fn freeze_drum_role_cycle(
    state: tauri::State<AppState>,
    lane_id: u64,
    cycle: i64,
) -> Result<UiProject, String> {
    require_stopped(&state, "freezing a drum-role lane")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    freeze_drum_role_lane_cycle(&mut candidate, DrumRoleLaneId(lane_id), cycle)
        .map_err(|error| error.to_string())?;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::foundation_project;

    fn update() -> DrumRoleLaneUpdate {
        DrumRoleLaneUpdate {
            lane_id: None,
            name: "Broken anchor".into(),
            track_id: 1,
            pattern_id: 1,
            role: DrumRoleProfileUpdate::Anchor,
            pitch: 36,
            channel: 9,
            allowed_subdivisions: vec![8, 12, 16],
            metrical_accents: vec![
                MetricalAccentUpdate {
                    position: TimeUpdate {
                        numerator: 0,
                        denominator: 1,
                    },
                    strength_milli: 1_000,
                },
                MetricalAccentUpdate {
                    position: TimeUpdate {
                        numerator: 1,
                        denominator: 1,
                    },
                    strength_milli: 700,
                },
                MetricalAccentUpdate {
                    position: TimeUpdate {
                        numerator: 2,
                        denominator: 1,
                    },
                    strength_milli: 850,
                },
                MetricalAccentUpdate {
                    position: TimeUpdate {
                        numerator: 3,
                        denominator: 1,
                    },
                    strength_milli: 700,
                },
            ],
            allow_tuplets: true,
            minimum_onsets: 2,
            maximum_onsets: 10,
            desired_density_milli: 360,
            syncopation_milli: 180,
            regularity_milli: 720,
            burstiness_milli: 120,
            rest_preference_milli: 300,
            phrase_cycles: 4,
            minimum_velocity: 72,
            maximum_velocity: 118,
            duration: TimeUpdate {
                numerator: 1,
                denominator: 8,
            },
            ratchet_maximum: 2,
            seed_offset: "29".into(),
            enabled: true,
        }
    }

    #[test]
    fn drum_role_update_is_transactional_and_previewable() {
        let project = foundation_project();
        let candidate = configured_candidate(&project, update()).unwrap();
        assert!(project.drum_role_lanes.is_empty());
        assert_eq!(candidate.drum_role_lanes.len(), 1);
        let preview = evaluate_drum_role_lane_cycle(&candidate, DrumRoleLaneId(1), 0).unwrap();
        assert!((2..=10).contains(&preview.actual_onsets));
        assert!(!preview.candidates.is_empty());

        let mut invalid = update();
        invalid.allowed_subdivisions = vec![16, 12];
        assert!(configured_candidate(&project, invalid).is_err());
        assert!(project.drum_role_lanes.is_empty());
    }

    #[test]
    fn drum_role_update_preserves_identity_and_freezes() {
        let project = configured_candidate(&foundation_project(), update()).unwrap();
        let mut replacement = update();
        replacement.lane_id = Some(1);
        replacement.name = "Renamed".into();
        let mut candidate = configured_candidate(&project, replacement).unwrap();
        assert_eq!(candidate.drum_role_lanes.len(), 1);
        assert_eq!(candidate.drum_role_lanes[0].name, "Renamed");
        let count = freeze_drum_role_lane_cycle(&mut candidate, DrumRoleLaneId(1), 0).unwrap();
        assert!(count >= 2);
        assert!(!candidate.drum_role_lanes[0].enabled);
    }
}

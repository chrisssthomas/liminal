use liminal_core::{
    CrossTrackRelationship, CrossTrackRelationshipId, CrossTrackRelationshipKind, Project, TrackId,
};
use liminal_engine::{RelationshipDiagnostic, evaluate_cross_track_relationships};
use liminal_time::MusicalTime;
use serde::Deserialize;

use crate::project_state::commit_project;
use crate::runtime_state::AppState;
use crate::time_update::TimeUpdate;
use crate::transform_commands::require_stopped;
use crate::ui::ui_project;
use crate::ui_dto::UiProject;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum CrossTrackRuleUpdate {
    AlignAttacks {
        source_pitches: Vec<u8>,
        maximum_distance: TimeUpdate,
        probability_milli: u16,
    },
    FillGaps {
        source_pitches: Vec<u8>,
        clearance: TimeUpdate,
    },
    AvoidAttacks {
        source_pitches: Vec<u8>,
        clearance: TimeUpdate,
    },
    Answer {
        source_pitches: Vec<u8>,
        delay: TimeUpdate,
        transpose: i8,
        probability_milli: u16,
        maximum_answers: u16,
        channel: u8,
    },
    DensityControl {
        controller: u8,
        minimum: u8,
        maximum: u8,
        reference_attacks: u16,
        sample_step: TimeUpdate,
        channel: u8,
    },
    NearMissGhosts {
        source_pitches: Vec<u8>,
        offset: TimeUpdate,
        pitch: u8,
        velocity: u8,
        duration: TimeUpdate,
        probability_milli: u16,
        channel: u8,
    },
}

impl TryFrom<CrossTrackRuleUpdate> for CrossTrackRelationshipKind {
    type Error = String;

    fn try_from(value: CrossTrackRuleUpdate) -> Result<Self, Self::Error> {
        Ok(match value {
            CrossTrackRuleUpdate::AlignAttacks {
                source_pitches,
                maximum_distance,
                probability_milli,
            } => Self::AlignAttacks {
                source_pitches,
                maximum_distance: maximum_distance.try_into()?,
                probability_milli,
            },
            CrossTrackRuleUpdate::FillGaps {
                source_pitches,
                clearance,
            } => Self::FillGaps {
                source_pitches,
                clearance: clearance.try_into()?,
            },
            CrossTrackRuleUpdate::AvoidAttacks {
                source_pitches,
                clearance,
            } => Self::AvoidAttacks {
                source_pitches,
                clearance: clearance.try_into()?,
            },
            CrossTrackRuleUpdate::Answer {
                source_pitches,
                delay,
                transpose,
                probability_milli,
                maximum_answers,
                channel,
            } => Self::Answer {
                source_pitches,
                delay: delay.try_into()?,
                transpose,
                probability_milli,
                maximum_answers,
                channel,
            },
            CrossTrackRuleUpdate::DensityControl {
                controller,
                minimum,
                maximum,
                reference_attacks,
                sample_step,
                channel,
            } => Self::DensityControl {
                controller,
                minimum,
                maximum,
                reference_attacks,
                sample_step: sample_step.try_into()?,
                channel,
            },
            CrossTrackRuleUpdate::NearMissGhosts {
                source_pitches,
                offset,
                pitch,
                velocity,
                duration,
                probability_milli,
                channel,
            } => Self::NearMissGhosts {
                source_pitches,
                offset: offset.try_into()?,
                pitch,
                velocity,
                duration: duration.try_into()?,
                probability_milli,
                channel,
            },
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CrossTrackRelationshipUpdate {
    relationship_id: Option<u64>,
    name: String,
    source_track_ids: Vec<u64>,
    target_track_id: u64,
    rule: CrossTrackRuleUpdate,
    seed_offset: String,
    enabled: bool,
}

fn next_id(project: &Project) -> Result<CrossTrackRelationshipId, String> {
    project
        .cross_track_relationships
        .iter()
        .map(|relationship| relationship.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .map(CrossTrackRelationshipId)
        .ok_or_else(|| "cross-track relationship identifier space is exhausted".into())
}

fn configured_candidate(
    project: &Project,
    update: CrossTrackRelationshipUpdate,
) -> Result<Project, String> {
    let id = update
        .relationship_id
        .map(CrossTrackRelationshipId)
        .map_or_else(|| next_id(project), Ok)?;
    let relationship = CrossTrackRelationship {
        id,
        name: update.name,
        source_track_ids: update.source_track_ids.into_iter().map(TrackId).collect(),
        target_track_id: TrackId(update.target_track_id),
        kind: update.rule.try_into()?,
        seed_offset: update
            .seed_offset
            .parse::<u64>()
            .map_err(|_| "relationship seed offset must be an unsigned 64-bit integer")?,
        enabled: update.enabled,
    };
    let mut candidate = project.clone();
    match candidate
        .cross_track_relationships
        .iter()
        .position(|existing| existing.id == id)
    {
        Some(index) => candidate.cross_track_relationships[index] = relationship,
        None => candidate.cross_track_relationships.push(relationship),
    }
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

#[tauri::command]
pub(super) fn upsert_cross_track_relationship(
    state: tauri::State<AppState>,
    request: CrossTrackRelationshipUpdate,
) -> Result<UiProject, String> {
    require_stopped(&state, "changing a cross-track relationship")?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = configured_candidate(&project, request)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn preview_cross_track_relationships(
    state: tauri::State<AppState>,
    bars: i64,
) -> Result<Vec<RelationshipDiagnostic>, String> {
    if bars <= 0 || bars > 256 {
        return Err("relationship preview bars must be between 1 and 256".into());
    }
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    evaluate_cross_track_relationships(
        &project,
        MusicalTime::ZERO,
        MusicalTime::new(bars * 4, 1).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::foundation_project;

    fn update() -> CrossTrackRelationshipUpdate {
        CrossTrackRelationshipUpdate {
            relationship_id: None,
            name: "Kick opens bass gap".into(),
            source_track_ids: vec![1],
            target_track_id: 2,
            rule: CrossTrackRuleUpdate::AvoidAttacks {
                source_pitches: vec![36],
                clearance: TimeUpdate {
                    numerator: 1,
                    denominator: 16,
                },
            },
            seed_offset: "17".into(),
            enabled: true,
        }
    }

    #[test]
    fn update_is_transactional_and_rejects_self_dependency() {
        let project = foundation_project();

        let candidate = configured_candidate(&project, update()).unwrap();
        assert_eq!(candidate.cross_track_relationships.len(), 1);
        assert!(project.cross_track_relationships.is_empty());

        let mut invalid = update();
        invalid.target_track_id = 1;
        assert!(configured_candidate(&project, invalid).is_err());
        assert!(project.cross_track_relationships.is_empty());
    }
}

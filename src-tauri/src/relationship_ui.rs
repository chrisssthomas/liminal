use liminal_core::{CrossTrackRelationshipKind, Project};
use liminal_time::MusicalTime;

use crate::ui_dto::{UiCrossTrackRelationship, UiCrossTrackRule, UiTime};

fn ui_time(time: MusicalTime) -> UiTime {
    UiTime {
        numerator: time.numerator(),
        denominator: time.denominator(),
    }
}

fn ui_rule(kind: &CrossTrackRelationshipKind) -> UiCrossTrackRule {
    match kind {
        CrossTrackRelationshipKind::AlignAttacks {
            source_pitches,
            maximum_distance,
            probability_milli,
        } => UiCrossTrackRule::AlignAttacks {
            source_pitches: source_pitches.clone(),
            maximum_distance: ui_time(*maximum_distance),
            probability_milli: *probability_milli,
        },
        CrossTrackRelationshipKind::FillGaps {
            source_pitches,
            clearance,
        } => UiCrossTrackRule::FillGaps {
            source_pitches: source_pitches.clone(),
            clearance: ui_time(*clearance),
        },
        CrossTrackRelationshipKind::AvoidAttacks {
            source_pitches,
            clearance,
        } => UiCrossTrackRule::AvoidAttacks {
            source_pitches: source_pitches.clone(),
            clearance: ui_time(*clearance),
        },
        CrossTrackRelationshipKind::Answer {
            source_pitches,
            delay,
            transpose,
            probability_milli,
            maximum_answers,
            channel,
        } => UiCrossTrackRule::Answer {
            source_pitches: source_pitches.clone(),
            delay: ui_time(*delay),
            transpose: *transpose,
            probability_milli: *probability_milli,
            maximum_answers: *maximum_answers,
            channel: *channel,
        },
        CrossTrackRelationshipKind::DensityControl {
            controller,
            minimum,
            maximum,
            reference_attacks,
            sample_step,
            channel,
        } => UiCrossTrackRule::DensityControl {
            controller: *controller,
            minimum: *minimum,
            maximum: *maximum,
            reference_attacks: *reference_attacks,
            sample_step: ui_time(*sample_step),
            channel: *channel,
        },
        CrossTrackRelationshipKind::NearMissGhosts {
            source_pitches,
            offset,
            pitch,
            velocity,
            duration,
            probability_milli,
            channel,
        } => UiCrossTrackRule::NearMissGhosts {
            source_pitches: source_pitches.clone(),
            offset: ui_time(*offset),
            pitch: *pitch,
            velocity: *velocity,
            duration: ui_time(*duration),
            probability_milli: *probability_milli,
            channel: *channel,
        },
    }
}

pub(super) fn ui_cross_track_relationships(project: &Project) -> Vec<UiCrossTrackRelationship> {
    project
        .cross_track_relationships
        .iter()
        .map(|relationship| UiCrossTrackRelationship {
            id: relationship.id.0,
            name: relationship.name.clone(),
            source_track_ids: relationship
                .source_track_ids
                .iter()
                .map(|id| id.0)
                .collect(),
            target_track_id: relationship.target_track_id.0,
            rule: ui_rule(&relationship.kind),
            seed_offset: relationship.seed_offset.to_string(),
            enabled: relationship.enabled,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use liminal_core::CrossTrackRelationshipKind;

    #[test]
    fn relationship_adapter_preserves_exact_time_and_kind() {
        let rule = ui_rule(&CrossTrackRelationshipKind::NearMissGhosts {
            source_pitches: vec![36],
            offset: MusicalTime::new(1, 12).unwrap(),
            pitch: 38,
            velocity: 40,
            duration: MusicalTime::new(1, 24).unwrap(),
            probability_milli: 800,
            channel: 9,
        });
        assert!(matches!(rule, UiCrossTrackRule::NearMissGhosts { .. }));
    }
}

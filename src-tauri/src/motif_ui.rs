use liminal_core::{MotifVariation, MotifVariationKind, Project};
use liminal_time::MusicalTime;

use crate::ui_dto::{UiMotifLane, UiMotifVariation, UiTime};

fn ui_time(time: MusicalTime) -> UiTime {
    UiTime {
        numerator: time.numerator(),
        denominator: time.denominator(),
    }
}

fn ui_variation(variation: &MotifVariation) -> UiMotifVariation {
    let mut result = UiMotifVariation {
        id: variation.id.0,
        name: variation.name.clone(),
        weight: variation.weight,
        kind: "exact_repeat",
        semitones: None,
        offset: None,
        numerator: None,
        denominator: None,
        span_semitones: None,
        start_attack: None,
        attack_count: None,
        transpose: None,
        invert_contour: None,
        every_attacks: None,
        interval: None,
        target_pitch_class: None,
    };
    match variation.kind {
        MotifVariationKind::ExactRepeat => {}
        MotifVariationKind::Transpose { semitones } => {
            result.kind = "transpose";
            result.semitones = Some(semitones);
        }
        MotifVariationKind::RhythmicDisplacement { offset } => {
            result.kind = "rhythmic_displacement";
            result.offset = Some(ui_time(offset));
        }
        MotifVariationKind::IntervalScale {
            numerator,
            denominator,
        } => {
            result.kind = "interval_scale";
            result.numerator = Some(numerator);
            result.denominator = Some(denominator);
        }
        MotifVariationKind::ContourRemap { span_semitones } => {
            result.kind = "contour_remap";
            result.span_semitones = Some(span_semitones);
        }
        MotifVariationKind::Fragment {
            start_attack,
            attack_count,
        } => {
            result.kind = "fragment";
            result.start_attack = Some(start_attack);
            result.attack_count = Some(attack_count);
        }
        MotifVariationKind::Completion { attack_count } => {
            result.kind = "completion";
            result.attack_count = Some(attack_count);
        }
        MotifVariationKind::Answer {
            transpose,
            invert_contour,
        } => {
            result.kind = "answer";
            result.transpose = Some(transpose);
            result.invert_contour = Some(invert_contour);
        }
        MotifVariationKind::OrnamentInsertion {
            every_attacks,
            interval,
        } => {
            result.kind = "ornament_insertion";
            result.every_attacks = Some(every_attacks);
            result.interval = Some(interval);
        }
        MotifVariationKind::CadenceAdjustment { target_pitch_class } => {
            result.kind = "cadence_adjustment";
            result.target_pitch_class = Some(target_pitch_class);
        }
    }
    result
}

pub(super) fn ui_motif_lanes(project: &Project) -> Vec<UiMotifLane> {
    project
        .motif_lanes
        .iter()
        .map(|lane| UiMotifLane {
            id: lane.id.0,
            name: lane.name.clone(),
            track_id: lane.track_id.0,
            pattern_id: lane.pattern_id.0,
            anchor_pitch: lane.anchor_pitch,
            intervals: lane.intervals.clone(),
            rhythm: lane.rhythm.iter().copied().map(ui_time).collect(),
            durations: lane.durations.iter().copied().map(ui_time).collect(),
            accents: lane.accents.clone(),
            scale_root: lane.scale_root,
            scale_pitch_class_mask: lane.scale_pitch_class_mask,
            lowest_note: lane.lowest_note,
            highest_note: lane.highest_note,
            maximum_leap: lane.maximum_leap,
            variations: lane.variations.iter().map(ui_variation).collect(),
            minimum_identity_milli: lane.minimum_identity_milli,
            recent_history_capacity: lane.recent_history_capacity,
            recent_history_penalty: lane.recent_history_penalty,
            seed_offset: lane.seed_offset.to_string(),
            channel: lane.channel,
            enabled: lane.enabled,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use liminal_core::MotifVariationId;

    #[test]
    fn variation_mapping_names_operations_and_preserves_parameters() {
        let variation = MotifVariation {
            id: MotifVariationId(1),
            name: "Answer".into(),
            weight: 4,
            kind: MotifVariationKind::Answer {
                transpose: 7,
                invert_contour: true,
            },
        };
        let mapped = ui_variation(&variation);
        assert_eq!(mapped.kind, "answer");
        assert_eq!(mapped.transpose, Some(7));
        assert_eq!(mapped.invert_contour, Some(true));
        assert_eq!(mapped.id, 1);
        assert_eq!(mapped.weight, 4);
    }
}

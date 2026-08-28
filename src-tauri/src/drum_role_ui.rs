use liminal_core::{DrumRoleProfile, Project};
use liminal_time::MusicalTime;

use crate::ui_dto::{UiDrumRoleLane, UiMetricalAccent, UiTime};

fn ui_time(time: MusicalTime) -> UiTime {
    UiTime {
        numerator: time.numerator(),
        denominator: time.denominator(),
    }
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

pub(super) fn ui_drum_role_lanes(project: &Project) -> Vec<UiDrumRoleLane> {
    project
        .drum_role_lanes
        .iter()
        .map(|lane| UiDrumRoleLane {
            id: lane.id.0,
            name: lane.name.clone(),
            track_id: lane.track_id.0,
            pattern_id: lane.pattern_id.0,
            role: role_name(lane.role),
            pitch: lane.pitch,
            channel: lane.channel,
            allowed_subdivisions: lane.allowed_subdivisions.clone(),
            metrical_accents: lane
                .metrical_accents
                .iter()
                .map(|accent| UiMetricalAccent {
                    position: ui_time(accent.position),
                    strength_milli: accent.strength_milli,
                })
                .collect(),
            allow_tuplets: lane.allow_tuplets,
            minimum_onsets: lane.minimum_onsets,
            maximum_onsets: lane.maximum_onsets,
            desired_density_milli: lane.desired_density_milli,
            syncopation_milli: lane.syncopation_milli,
            regularity_milli: lane.regularity_milli,
            burstiness_milli: lane.burstiness_milli,
            rest_preference_milli: lane.rest_preference_milli,
            phrase_cycles: lane.phrase_cycles,
            minimum_velocity: lane.minimum_velocity,
            maximum_velocity: lane.maximum_velocity,
            duration: ui_time(lane.duration),
            ratchet_maximum: lane.ratchet_maximum,
            seed_offset: lane.seed_offset.to_string(),
            enabled: lane.enabled,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_has_a_stable_adapter_name() {
        assert_eq!(role_name(DrumRoleProfile::Anchor), "anchor");
        assert_eq!(role_name(DrumRoleProfile::Backbeat), "backbeat");
        assert_eq!(role_name(DrumRoleProfile::Subdivision), "subdivision");
        assert_eq!(role_name(DrumRoleProfile::Ghost), "ghost");
        assert_eq!(role_name(DrumRoleProfile::Ornament), "ornament");
        assert_eq!(role_name(DrumRoleProfile::Fill), "fill");
        assert_eq!(role_name(DrumRoleProfile::CounterRhythm), "counter_rhythm");
        assert_eq!(role_name(DrumRoleProfile::Texture), "texture");
    }
}

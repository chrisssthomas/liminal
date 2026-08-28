use serde::Deserialize;

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TensionSettingsUpdate {
    enabled: bool,
    harmony_root: u8,
    harmony_pitch_class_mask: u16,
    density_reference: u16,
    phrase_cycles: u16,
    density_weight: u16,
    syncopation_weight: u16,
    average_velocity_weight: u16,
    register_weight: u16,
    dissonance_weight: u16,
    chromatic_alteration_weight: u16,
    interval_size_weight: u16,
    event_rate_acceleration_weight: u16,
    phrase_instability_weight: u16,
    controller_intensity_weight: u16,
}

fn configured_candidate(
    project: &Project,
    update: TensionSettingsUpdate,
) -> Result<Project, String> {
    let mut candidate = project.clone();
    candidate.tension = TensionSettings {
        enabled: update.enabled,
        harmony_root: update.harmony_root,
        harmony_pitch_class_mask: update.harmony_pitch_class_mask,
        density_reference: update.density_reference,
        phrase_cycles: update.phrase_cycles,
        weights: TensionWeights {
            density: update.density_weight,
            syncopation: update.syncopation_weight,
            average_velocity: update.average_velocity_weight,
            register: update.register_weight,
            dissonance: update.dissonance_weight,
            chromatic_alteration: update.chromatic_alteration_weight,
            interval_size: update.interval_size_weight,
            event_rate_acceleration: update.event_rate_acceleration_weight,
            phrase_instability: update.phrase_instability_weight,
            controller_intensity: update.controller_intensity_weight,
        },
    };
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

#[tauri::command]
pub(super) fn set_tension_settings(
    state: tauri::State<AppState>,
    request: TensionSettingsUpdate,
) -> Result<UiProject, String> {
    transform_commands::require_stopped(&state, "changing tension analysis settings")?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = configured_candidate(&project, request)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn analyze_tension(
    state: tauri::State<AppState>,
    track_id: u64,
    cycle: i64,
) -> Result<liminal_music::TensionReport, String> {
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    liminal_engine::analyze_track_tension(&project, TrackId(track_id), cycle)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> TensionSettingsUpdate {
        TensionSettingsUpdate {
            enabled: true,
            harmony_root: 2,
            harmony_pitch_class_mask: 0b1010_1101_0101,
            density_reference: 24,
            phrase_cycles: 8,
            density_weight: 200,
            syncopation_weight: 120,
            average_velocity_weight: 80,
            register_weight: 60,
            dissonance_weight: 200,
            chromatic_alteration_weight: 100,
            interval_size_weight: 80,
            event_rate_acceleration_weight: 60,
            phrase_instability_weight: 60,
            controller_intensity_weight: 40,
        }
    }

    #[test]
    fn update_is_transactional_validated_and_fully_projected() {
        let project = foundation_project();
        let before = project.clone();
        let candidate = configured_candidate(&project, request()).unwrap();
        assert_eq!(project, before);
        assert!(candidate.tension.enabled);
        assert_eq!(candidate.tension.harmony_root, 2);
        assert_eq!(candidate.tension.density_reference, 24);
        assert_eq!(candidate.tension.weights.dissonance, 200);
        let summary = ui_project(&candidate);
        assert_eq!(summary.tension.phrase_cycles, 8);
        assert_eq!(summary.tension.controller_intensity_weight, 40);
    }

    #[test]
    fn invalid_update_rolls_back_and_cycle_analysis_is_read_only() {
        let project = foundation_project();
        let before = project.clone();
        let mut invalid = request();
        invalid.harmony_pitch_class_mask = 0;
        assert!(configured_candidate(&project, invalid).is_err());
        assert_eq!(project, before);

        let report = liminal_engine::analyze_track_tension(&project, TrackId(1), 3).unwrap();
        assert_eq!(report.features.len(), 10);
        assert_eq!(project, before);
    }
}

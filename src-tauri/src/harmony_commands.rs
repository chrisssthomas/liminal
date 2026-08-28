use liminal_core::{
    HarmonyChord, HarmonyChordId, HarmonyLane, HarmonyLaneId, HarmonyTensionFeedback,
    HarmonyTransition, PatternId, Project, TrackId, VoiceLeadingSettings,
};
use liminal_engine::{evaluate_harmony_cycle, freeze_harmony_lane_cycle};
use liminal_music::HarmonyCycle;
use serde::Deserialize;

use crate::project_state::commit_project;
use crate::runtime_state::AppState;
use crate::transform_commands::require_stopped;
use crate::ui::ui_project;
use crate::ui_dto::UiProject;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HarmonyChordUpdate {
    id: u64,
    symbol: String,
    root_pitch_class: u8,
    pitch_class_mask: u16,
    bass_pitch_class: Option<u8>,
    tension_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HarmonyTransitionUpdate {
    from: u64,
    to: u64,
    weight: u16,
    minimum_tension_milli: u16,
    maximum_tension_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoiceLeadingUpdate {
    voice_count: u8,
    lowest_note: u8,
    highest_note: u8,
    minimum_spacing: u8,
    maximum_spacing: u8,
    maximum_voice_leap: u8,
    movement_weight: u16,
    leap_penalty: u16,
    common_tone_reward: u16,
    parallel_motion_penalty: u16,
    root_doubling_reward: u16,
    bass_movement_weight: u16,
    pinned_voices: Vec<Option<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HarmonyLaneUpdate {
    lane_id: Option<u64>,
    name: String,
    track_id: u64,
    pattern_id: u64,
    initial_chord: u64,
    chords: Vec<HarmonyChordUpdate>,
    transitions: Vec<HarmonyTransitionUpdate>,
    steps_per_cycle: u8,
    tension_curve: Vec<u16>,
    feedback_source_track_id: Option<u64>,
    feedback_influence_milli: u16,
    recent_history_capacity: u8,
    recent_history_penalty: u16,
    seed_offset: String,
    velocity: u8,
    channel: u8,
    gate_milli: u16,
    lock_to_project_key: bool,
    voice_leading: VoiceLeadingUpdate,
    enabled: bool,
}

fn next_lane_id(project: &Project) -> Result<HarmonyLaneId, String> {
    project
        .harmony_lanes
        .iter()
        .map(|lane| lane.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .map(HarmonyLaneId)
        .ok_or_else(|| "harmony lane identifier space is exhausted".to_owned())
}

fn lane_from_update(project: &Project, update: HarmonyLaneUpdate) -> Result<HarmonyLane, String> {
    let id = match update.lane_id {
        Some(id) => HarmonyLaneId(id),
        None => next_lane_id(project)?,
    };
    Ok(HarmonyLane {
        id,
        name: update.name,
        track_id: TrackId(update.track_id),
        pattern_id: PatternId(update.pattern_id),
        initial_chord: HarmonyChordId(update.initial_chord),
        chords: update
            .chords
            .into_iter()
            .map(|chord| HarmonyChord {
                id: HarmonyChordId(chord.id),
                symbol: chord.symbol,
                root_pitch_class: chord.root_pitch_class,
                pitch_class_mask: chord.pitch_class_mask,
                bass_pitch_class: chord.bass_pitch_class,
                tension_milli: chord.tension_milli,
            })
            .collect(),
        transitions: update
            .transitions
            .into_iter()
            .map(|transition| HarmonyTransition {
                from: HarmonyChordId(transition.from),
                to: HarmonyChordId(transition.to),
                weight: transition.weight,
                minimum_tension_milli: transition.minimum_tension_milli,
                maximum_tension_milli: transition.maximum_tension_milli,
            })
            .collect(),
        steps_per_cycle: update.steps_per_cycle,
        tension_curve: update.tension_curve,
        tension_feedback: update.feedback_source_track_id.map_or(
            HarmonyTensionFeedback::Disabled,
            |source_track_id| HarmonyTensionFeedback::Track {
                source_track_id: TrackId(source_track_id),
                influence_milli: update.feedback_influence_milli,
            },
        ),
        recent_history_capacity: update.recent_history_capacity,
        recent_history_penalty: update.recent_history_penalty,
        seed_offset: update
            .seed_offset
            .parse::<u64>()
            .map_err(|_| "harmony seed offset must be an unsigned 64-bit integer".to_owned())?,
        velocity: update.velocity,
        channel: update.channel,
        gate_milli: update.gate_milli,
        lock_to_project_key: update.lock_to_project_key,
        voice_leading: VoiceLeadingSettings {
            voice_count: update.voice_leading.voice_count,
            lowest_note: update.voice_leading.lowest_note,
            highest_note: update.voice_leading.highest_note,
            minimum_spacing: update.voice_leading.minimum_spacing,
            maximum_spacing: update.voice_leading.maximum_spacing,
            maximum_voice_leap: update.voice_leading.maximum_voice_leap,
            movement_weight: update.voice_leading.movement_weight,
            leap_penalty: update.voice_leading.leap_penalty,
            common_tone_reward: update.voice_leading.common_tone_reward,
            parallel_motion_penalty: update.voice_leading.parallel_motion_penalty,
            root_doubling_reward: update.voice_leading.root_doubling_reward,
            bass_movement_weight: update.voice_leading.bass_movement_weight,
            pinned_voices: update.voice_leading.pinned_voices,
        },
        enabled: update.enabled,
    })
}

fn configured_candidate(project: &Project, update: HarmonyLaneUpdate) -> Result<Project, String> {
    let mut candidate = project.clone();
    let lane = lane_from_update(project, update)?;
    match candidate
        .harmony_lanes
        .iter()
        .position(|existing| existing.id == lane.id)
    {
        Some(index) => candidate.harmony_lanes[index] = lane,
        None => candidate.harmony_lanes.push(lane),
    }
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

#[tauri::command]
pub(super) fn upsert_harmony_lane(
    state: tauri::State<AppState>,
    request: HarmonyLaneUpdate,
) -> Result<UiProject, String> {
    require_stopped(&state, "changing a harmony lane")?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = configured_candidate(&project, request)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn preview_harmony_cycle(
    state: tauri::State<AppState>,
    lane_id: u64,
    cycle: i64,
) -> Result<HarmonyCycle, String> {
    let project = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    evaluate_harmony_cycle(&project, HarmonyLaneId(lane_id), cycle)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(super) fn freeze_harmony_cycle(
    state: tauri::State<AppState>,
    lane_id: u64,
    cycle: i64,
) -> Result<UiProject, String> {
    require_stopped(&state, "freezing a harmony lane")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    freeze_harmony_lane_cycle(&mut candidate, HarmonyLaneId(lane_id), cycle)
        .map_err(|error| error.to_string())?;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::foundation_project;

    fn update() -> HarmonyLaneUpdate {
        HarmonyLaneUpdate {
            lane_id: None,
            name: "Chromatic glass".into(),
            track_id: 3,
            pattern_id: 1,
            initial_chord: 1,
            chords: vec![
                HarmonyChordUpdate {
                    id: 1,
                    symbol: "Cmaj7".into(),
                    root_pitch_class: 0,
                    pitch_class_mask: 2_193,
                    bass_pitch_class: None,
                    tension_milli: 180,
                },
                HarmonyChordUpdate {
                    id: 2,
                    symbol: "Dbmaj7/C".into(),
                    root_pitch_class: 1,
                    pitch_class_mask: 547,
                    bass_pitch_class: Some(0),
                    tension_milli: 760,
                },
            ],
            transitions: vec![
                HarmonyTransitionUpdate {
                    from: 1,
                    to: 2,
                    weight: 5,
                    minimum_tension_milli: 0,
                    maximum_tension_milli: 1_000,
                },
                HarmonyTransitionUpdate {
                    from: 2,
                    to: 1,
                    weight: 5,
                    minimum_tension_milli: 0,
                    maximum_tension_milli: 1_000,
                },
            ],
            steps_per_cycle: 2,
            tension_curve: vec![180, 760],
            feedback_source_track_id: None,
            feedback_influence_milli: 500,
            recent_history_capacity: 4,
            recent_history_penalty: 250,
            seed_offset: "33".into(),
            velocity: 82,
            channel: 0,
            gate_milli: 880,
            lock_to_project_key: true,
            voice_leading: VoiceLeadingUpdate {
                voice_count: 4,
                lowest_note: 48,
                highest_note: 84,
                minimum_spacing: 3,
                maximum_spacing: 12,
                maximum_voice_leap: 7,
                movement_weight: 100,
                leap_penalty: 220,
                common_tone_reward: 160,
                parallel_motion_penalty: 300,
                root_doubling_reward: 60,
                bass_movement_weight: 120,
                pinned_voices: vec![None; 4],
            },
            enabled: true,
        }
    }

    #[test]
    fn harmony_update_is_transactional_validated_and_previewable() {
        let project = foundation_project();
        let candidate = configured_candidate(&project, update()).unwrap();
        assert!(project.harmony_lanes.is_empty());
        assert_eq!(candidate.harmony_lanes.len(), 1);
        let preview = evaluate_harmony_cycle(&candidate, HarmonyLaneId(1), 0).unwrap();
        assert_eq!(preview.steps.len(), 2);
        assert!(preview.steps.iter().all(|step| step.pitches.len() == 4));

        let mut invalid = update();
        invalid.voice_leading.pinned_voices.pop();
        assert!(configured_candidate(&project, invalid).is_err());
        assert!(project.harmony_lanes.is_empty());
    }

    #[test]
    fn harmony_update_preserves_identity_and_freezes_to_editable_notes() {
        let project = configured_candidate(&foundation_project(), update()).unwrap();
        let mut replacement = update();
        replacement.lane_id = Some(1);
        replacement.name = "Renamed".into();
        let mut candidate = configured_candidate(&project, replacement).unwrap();
        assert_eq!(candidate.harmony_lanes.len(), 1);
        assert_eq!(candidate.harmony_lanes[0].name, "Renamed");
        let count = freeze_harmony_lane_cycle(&mut candidate, HarmonyLaneId(1), 0).unwrap();
        assert_eq!(count, 8);
        assert!(!candidate.harmony_lanes[0].enabled);
    }
}

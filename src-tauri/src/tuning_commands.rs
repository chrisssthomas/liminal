use super::*;
use liminal_tuning::{
    KeyboardMapping, TuningDefinition, TuningOutputMode, parse_kbm_bytes, parse_scl_bytes,
    resolve_pitch,
};
use std::fs;

fn require_stopped(state: &AppState) -> Result<(), String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        Err("stop playback before changing tuning configuration".into())
    } else {
        Ok(())
    }
}

fn read_keyboard_mapping(
    path: Option<&str>,
    fallback: KeyboardMapping,
) -> Result<KeyboardMapping, String> {
    match path.map(str::trim).filter(|path| !path.is_empty()) {
        Some(path) => {
            let bytes = fs::read(path)
                .map_err(|error| format!("failed to read KBM file {path}: {error}"))?;
            parse_kbm_bytes(&bytes).map_err(|error| format!("invalid KBM file {path}: {error}"))
        }
        None => Ok(fallback),
    }
}

fn configured_output_mode(
    mode: &str,
    bend_range_semitones: u8,
    member_channels: u8,
    first_channel: u8,
    last_channel: u8,
) -> Result<TuningOutputMode, String> {
    let output = match mode {
        "twelve_tet" => TuningOutputMode::TwelveTet,
        "monophonic_pitch_bend" => TuningOutputMode::MonophonicPitchBend {
            bend_range_semitones,
        },
        "channel_per_note" => TuningOutputMode::ChannelPerNote {
            first_channel,
            last_channel,
            bend_range_semitones,
        },
        "mpe_lower" => TuningOutputMode::MpeLower {
            member_channels,
            bend_range_semitones,
        },
        "mpe_upper" => TuningOutputMode::MpeUpper {
            member_channels,
            bend_range_semitones,
        },
        _ => return Err(format!("unsupported tuning output mode {mode}")),
    };
    output
        .is_valid()
        .then_some(output)
        .ok_or_else(|| "invalid tuning channel zone or pitch-bend range".into())
}

#[tauri::command]
pub(super) fn import_scala_tuning(
    state: tauri::State<AppState>,
    scl_path: String,
    kbm_path: Option<String>,
    track_id: Option<u64>,
) -> Result<UiProject, String> {
    require_stopped(&state)?;
    let scl_path = scl_path.trim();
    if scl_path.is_empty() {
        return Err("an SCL file path is required".into());
    }
    let scale_bytes = fs::read(scl_path)
        .map_err(|error| format!("failed to read SCL file {scl_path}: {error}"))?;
    let scale = parse_scl_bytes(&scale_bytes)
        .map_err(|error| format!("invalid SCL file {scl_path}: {error}"))?;

    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let fallback_mapping = match track_id {
        Some(id) => candidate
            .tracks
            .iter()
            .find(|track| track.id == TrackId(id))
            .ok_or_else(|| format!("track {id} does not exist"))?
            .tuning_override
            .as_ref()
            .unwrap_or(&candidate.tuning)
            .keyboard_mapping
            .clone(),
        None => candidate.tuning.keyboard_mapping.clone(),
    };
    let keyboard_mapping = read_keyboard_mapping(kbm_path.as_deref(), fallback_mapping)?;
    let tuning = TuningDefinition {
        scale,
        keyboard_mapping,
    };
    if !tuning.is_valid() {
        return Err("the imported SCL/KBM pair does not form a valid tuning".into());
    }
    match track_id {
        Some(id) => {
            let track = candidate
                .tracks
                .iter_mut()
                .find(|track| track.id == TrackId(id))
                .ok_or_else(|| format!("track {id} does not exist"))?;
            track.tuning_override = Some(tuning);
        }
        None => candidate.tuning = tuning,
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn reset_scala_tuning(
    state: tauri::State<AppState>,
    track_id: Option<u64>,
) -> Result<UiProject, String> {
    require_stopped(&state)?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    match track_id {
        Some(id) => {
            let track = candidate
                .tracks
                .iter_mut()
                .find(|track| track.id == TrackId(id))
                .ok_or_else(|| format!("track {id} does not exist"))?;
            track.tuning_override = None;
        }
        None => candidate.tuning = TuningDefinition::default(),
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn set_track_tuning_output(
    state: tauri::State<AppState>,
    track_id: u64,
    mode: String,
    bend_range_semitones: u8,
    member_channels: u8,
    first_channel: u8,
    last_channel: u8,
) -> Result<UiProject, String> {
    require_stopped(&state)?;
    let output = configured_output_mode(
        &mode,
        bend_range_semitones,
        member_channels,
        first_channel,
        last_channel,
    )?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let track = candidate
        .tracks
        .iter_mut()
        .find(|track| track.id == TrackId(track_id))
        .ok_or_else(|| format!("track {track_id} does not exist"))?;
    track.route.tuning_output = output;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn tuning_preview(
    state: tauri::State<AppState>,
    track_id: u64,
    input_notes: Vec<u8>,
) -> Result<Vec<UiTuningPitch>, String> {
    if input_notes.len() > 128 {
        return Err("tuning preview accepts at most 128 input notes".into());
    }
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let track = project
        .tracks
        .iter()
        .find(|track| track.id == TrackId(track_id))
        .ok_or_else(|| format!("track {track_id} does not exist"))?;
    let tuning = track.tuning_override.as_ref().unwrap_or(&project.tuning);
    input_notes
        .into_iter()
        .map(|input_note| {
            resolve_pitch(input_note, tuning, &track.route.tuning_output)
                .map_err(|error| error.to_string())
                .map(|resolved| crate::ui::ui_tuning_pitch(input_note, resolved))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_mode_parser_rejects_invalid_zones_and_builds_mpe() {
        assert!(configured_output_mode("mpe_lower", 48, 0, 0, 15).is_err());
        assert!(configured_output_mode("channel_per_note", 2, 8, 9, 3).is_err());
        assert_eq!(
            configured_output_mode("mpe_lower", 48, 8, 0, 15).unwrap(),
            TuningOutputMode::MpeLower {
                member_channels: 8,
                bend_range_semitones: 48,
            }
        );
    }
}

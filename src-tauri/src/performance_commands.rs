use super::*;

#[derive(Debug, Clone)]
struct PerformanceEventEdit {
    time: MusicalTime,
    action: PerformanceAction,
}

fn parse_quantization(
    kind: &str,
    bars: Option<u8>,
    custom_numerator: Option<i64>,
    custom_denominator: Option<u32>,
) -> Result<LaunchQuantization, String> {
    match kind {
        "immediate" => Ok(LaunchQuantization::Immediate),
        "step" => Ok(LaunchQuantization::Step),
        "beat" => Ok(LaunchQuantization::Beat),
        "bar" => Ok(LaunchQuantization::Bar),
        "bars" => Ok(LaunchQuantization::Bars(
            bars.filter(|value| *value > 0)
                .ok_or_else(|| "bar quantization requires a positive bar count".to_owned())?,
        )),
        "common_pattern" => Ok(LaunchQuantization::CommonPatternBoundary),
        "custom" => Ok(LaunchQuantization::Custom(
            MusicalTime::new(
                custom_numerator
                    .ok_or_else(|| "custom quantization requires a numerator".to_owned())?,
                custom_denominator
                    .ok_or_else(|| "custom quantization requires a denominator".to_owned())?,
            )
            .map_err(|error| error.to_string())?,
        )),
        _ => Err(format!("unknown performance quantization: {kind}")),
    }
}

#[allow(clippy::too_many_arguments)]
fn event_edit(
    time_numerator: i64,
    time_denominator: u32,
    action_kind: &str,
    target_id: u64,
    probability_milli: Option<u16>,
    muted: Option<bool>,
    quantization_kind: Option<&str>,
    quantization_bars: Option<u8>,
    custom_numerator: Option<i64>,
    custom_denominator: Option<u32>,
) -> Result<PerformanceEventEdit, String> {
    let time =
        MusicalTime::new(time_numerator, time_denominator).map_err(|error| error.to_string())?;
    if time < MusicalTime::ZERO {
        return Err("performance event time cannot be negative".into());
    }
    let action = match action_kind {
        "scene_launch" => PerformanceAction::SceneLaunch {
            scene_id: SceneId(target_id),
            quantization: parse_quantization(
                quantization_kind.unwrap_or("bar"),
                quantization_bars,
                custom_numerator,
                custom_denominator,
            )?,
        },
        "macro_movement" => PerformanceAction::MacroMovement {
            lane_id: ProceduralLaneId(target_id),
            probability_milli: probability_milli
                .ok_or_else(|| "macro automation requires a probability value".to_owned())?,
        },
        "track_mute" => PerformanceAction::TrackMute {
            track_id: TrackId(target_id),
            muted: muted.ok_or_else(|| "track automation requires a mute value".to_owned())?,
        },
        _ => return Err(format!("unknown performance action: {action_kind}")),
    };
    Ok(PerformanceEventEdit { time, action })
}

fn apply_create(project: &Project, edit: PerformanceEventEdit) -> Result<Project, String> {
    let mut candidate = project.clone();
    if candidate.performance_origin.is_none() {
        candidate.performance_origin = Some(candidate.capture_performance_origin());
    }
    candidate.performance.push(PerformanceEvent {
        time: edit.time,
        action: edit.action,
    });
    candidate.performance.sort_by_key(|event| event.time);
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

fn apply_update(
    project: &Project,
    index: usize,
    edit: PerformanceEventEdit,
) -> Result<Project, String> {
    let mut candidate = project.clone();
    let event = candidate
        .performance
        .get_mut(index)
        .ok_or_else(|| format!("performance event {index} does not exist"))?;
    event.time = edit.time;
    event.action = edit.action;
    candidate.performance.sort_by_key(|event| event.time);
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

fn apply_delete(project: &Project, index: usize) -> Result<Project, String> {
    let mut candidate = project.clone();
    if index >= candidate.performance.len() {
        return Err(format!("performance event {index} does not exist"));
    }
    candidate.performance.remove(index);
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

fn ensure_editable(state: &AppState) -> Result<(), String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before editing the performance timeline".into());
    }
    if state
        .recording
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop MIDI recording before editing the performance timeline".into());
    }
    Ok(())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) fn create_performance_event(
    state: tauri::State<AppState>,
    time_numerator: i64,
    time_denominator: u32,
    action_kind: String,
    target_id: u64,
    probability_milli: Option<u16>,
    muted: Option<bool>,
    quantization_kind: Option<String>,
    quantization_bars: Option<u8>,
    custom_numerator: Option<i64>,
    custom_denominator: Option<u32>,
) -> Result<UiProject, String> {
    ensure_editable(&state)?;
    let edit = event_edit(
        time_numerator,
        time_denominator,
        &action_kind,
        target_id,
        probability_milli,
        muted,
        quantization_kind.as_deref(),
        quantization_bars,
        custom_numerator,
        custom_denominator,
    )?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = apply_create(&project, edit)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) fn update_performance_event(
    state: tauri::State<AppState>,
    index: usize,
    time_numerator: i64,
    time_denominator: u32,
    action_kind: String,
    target_id: u64,
    probability_milli: Option<u16>,
    muted: Option<bool>,
    quantization_kind: Option<String>,
    quantization_bars: Option<u8>,
    custom_numerator: Option<i64>,
    custom_denominator: Option<u32>,
) -> Result<UiProject, String> {
    ensure_editable(&state)?;
    let edit = event_edit(
        time_numerator,
        time_denominator,
        &action_kind,
        target_id,
        probability_milli,
        muted,
        quantization_kind.as_deref(),
        quantization_bars,
        custom_numerator,
        custom_denominator,
    )?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = apply_update(&project, index, edit)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn delete_performance_event(
    state: tauri::State<AppState>,
    index: usize,
) -> Result<UiProject, String> {
    ensure_editable(&state)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = apply_delete(&project, index)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn performance_edits_sort_exact_time_and_validate_structured_actions() {
        let mut project = foundation_project();
        let scene_id = project.scenes[0].id;
        let lane_id = project.procedural_lanes[0].id;
        project.performance = vec![PerformanceEvent {
            time: MusicalTime::new(1, 1).unwrap(),
            action: PerformanceAction::SceneLaunch {
                scene_id,
                quantization: LaunchQuantization::Bar,
            },
        }];

        let created = apply_create(
            &project,
            event_edit(
                1,
                3,
                "macro_movement",
                lane_id.0,
                Some(625),
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(created.performance_origin.is_some());
        assert_eq!(created.performance[0].time, MusicalTime::new(1, 3).unwrap());
        assert!(matches!(
            created.performance[0].action,
            PerformanceAction::MacroMovement {
                probability_milli: 625,
                ..
            }
        ));

        let updated = apply_update(
            &created,
            1,
            event_edit(
                1,
                6,
                "scene_launch",
                scene_id.0,
                None,
                None,
                Some("custom"),
                None,
                Some(7),
                Some(12),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(updated.performance[0].time, MusicalTime::new(1, 6).unwrap());
        assert!(matches!(
            updated.performance[0].action,
            PerformanceAction::SceneLaunch {
                quantization: LaunchQuantization::Custom(value),
                ..
            } if value == MusicalTime::new(7, 12).unwrap()
        ));
    }

    #[test]
    fn invalid_timeline_edits_roll_back_and_delete_is_exact() {
        let mut project = foundation_project();
        project.performance_origin = Some(project.capture_performance_origin());
        project.performance = vec![PerformanceEvent {
            time: MusicalTime::ZERO,
            action: PerformanceAction::TrackMute {
                track_id: project.tracks[0].id,
                muted: true,
            },
        }];
        let before = project.clone();
        let invalid = event_edit(
            0,
            1,
            "track_mute",
            u64::MAX,
            None,
            Some(false),
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert!(apply_update(&project, 0, invalid).is_err());
        assert_eq!(project, before);

        let deleted = apply_delete(&project, 0).unwrap();
        assert!(deleted.performance.is_empty());
        assert!(apply_delete(&deleted, 0).is_err());
    }

    #[test]
    fn edited_timeline_replays_deterministically_and_freezes_to_identical_messages() {
        let project = foundation_project();
        let scene_id = project.scenes[0].id;
        let lane_id = project.procedural_lanes[0].id;
        let project = apply_create(
            &project,
            event_edit(
                1,
                2,
                "scene_launch",
                scene_id.0,
                None,
                None,
                Some("immediate"),
                None,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
        let mut project = apply_create(
            &project,
            event_edit(
                3,
                2,
                "macro_movement",
                lane_id.0,
                Some(375),
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
        project.performance_replay_enabled = true;
        project.validate().unwrap();

        let end = MusicalTime::new(8, 1).unwrap();
        let replay = liminal_engine::render_take(&project, MusicalTime::ZERO, end).unwrap();
        assert_eq!(
            liminal_engine::render_take(&project, MusicalTime::ZERO, end).unwrap(),
            replay
        );
        let frozen = freeze_take(&project, MusicalTime::ZERO, end).unwrap();
        let frozen_events = liminal_engine::render_take(&frozen, MusicalTime::ZERO, end).unwrap();
        let signature = |events: &[liminal_engine::RenderedEvent]| {
            events
                .iter()
                .map(|event| {
                    (
                        event.time,
                        event.timing_offset_micros,
                        event.track_index,
                        event.kind,
                        event.channel,
                        event.data1,
                        event.data2,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(signature(&frozen_events), signature(&replay));
    }
}

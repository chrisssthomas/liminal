use super::*;

fn parse_launch_quantization(
    value: &str,
    custom_numerator: i64,
    custom_denominator: u32,
) -> Result<LaunchQuantization, String> {
    let quantization = match value {
        "immediate" => LaunchQuantization::Immediate,
        "step" => LaunchQuantization::Step,
        "beat" => LaunchQuantization::Beat,
        "bar" => LaunchQuantization::Bar,
        "2_bars" => LaunchQuantization::Bars(2),
        "4_bars" => LaunchQuantization::Bars(4),
        "common_pattern" => LaunchQuantization::CommonPatternBoundary,
        "custom" => LaunchQuantization::Custom(
            MusicalTime::new(custom_numerator, custom_denominator)
                .map_err(|error| error.to_string())?,
        ),
        _ => return Err(format!("unknown launch quantization: {value}")),
    };
    quantization
        .is_valid()
        .then_some(quantization)
        .ok_or_else(|| "launch quantum must be positive".into())
}

fn parse_evolution_policy(value: &str) -> Result<EvolutionStatePolicy, String> {
    match value {
        "preserve" => Ok(EvolutionStatePolicy::Preserve),
        "reset" => Ok(EvolutionStatePolicy::Reset),
        _ => Err(format!("unknown scene evolution policy: {value}")),
    }
}

pub(super) fn empty_project() -> Project {
    let mut project = foundation_project();
    project.name = "Untitled".into();
    project.root_seed = 1;
    project.performance.clear();
    project.procedural_lanes.clear();
    project.evolution_lanes.clear();
    project.controller_mappings.clear();
    for track in &mut project.tracks {
        track.patterns.truncate(1);
        track.patterns[0].name = "Pattern 1".into();
        track.patterns[0].events.clear();
        track.active_pattern = PatternId(1);
    }
    project.scenes = vec![Scene {
        id: SceneId(1),
        name: "Scene 1".into(),
        evolution_policy: Default::default(),
        slots: project
            .tracks
            .iter()
            .map(|track| SceneSlot {
                track_id: track.id,
                pattern_id: PatternId(1),
            })
            .collect(),
    }];
    project.active_scene = Some(SceneId(1));
    project
}

#[tauri::command]
pub(super) fn new_empty_project(state: tauri::State<AppState>) -> Result<UiProject, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before creating a project".into());
    }
    let mut project = empty_project();
    if managed_virtual_port_status().is_ready() {
        for track in &mut project.tracks {
            track.route.destination = MANAGED_VIRTUAL_OUTPUT_ID.into();
        }
    }
    project.validate().map_err(|error| error.to_string())?;
    apply_link_configuration(&state, &project)?;
    *state.transport.lock().map_err(|error| error.to_string())? = Transport::from_project(&project);
    *state.project.lock().map_err(|error| error.to_string())? = project.clone();
    *state.history.lock().map_err(|error| error.to_string())? = EditHistory::default();

    *state
        .project_path
        .lock()
        .map_err(|error| error.to_string())? = None;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn duplicate_pattern(
    state: tauri::State<AppState>,
    track_id: u64,
) -> Result<UiProject, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let mut next_event_id = candidate
        .tracks
        .iter()
        .flat_map(|track| &track.patterns)
        .flat_map(|pattern| &pattern.events)
        .map(Event::id)
        .map(|id| id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "event ID space is exhausted".to_owned())?;
    let track = candidate
        .tracks
        .iter_mut()
        .find(|track| track.id == TrackId(track_id))
        .ok_or_else(|| format!("track {track_id} does not exist"))?;
    let source = track
        .patterns
        .iter()
        .find(|pattern| pattern.id == track.active_pattern)
        .cloned()
        .ok_or_else(|| "active pattern does not exist".to_owned())?;
    let pattern_id = PatternId(
        track
            .patterns
            .iter()
            .map(|pattern| pattern.id.0)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| "pattern ID space is exhausted".to_owned())?,
    );
    let mut variation = source;
    variation.id = pattern_id;
    variation.name = format!("Variation {}", pattern_id.0);
    variation.seed = variation.seed.wrapping_add(pattern_id.0);
    for event in &mut variation.events {
        match event {
            Event::Note(note) => {
                note.id = EventId(next_event_id);
                note.provenance = Provenance::Transformed;
            }
            Event::ControlChange(control) => {
                control.id = EventId(next_event_id);
                control.provenance = Provenance::Transformed;
            }
            Event::PitchBend(event) => {
                event.id = EventId(next_event_id);
                event.provenance = Provenance::Transformed;
            }
            Event::ChannelPressure(event) => {
                event.id = EventId(next_event_id);
                event.provenance = Provenance::Transformed;
            }
            Event::PolyPressure(event) => {
                event.id = EventId(next_event_id);
                event.provenance = Provenance::Transformed;
            }
            Event::ProgramChange(event) => {
                event.id = EventId(next_event_id);
                event.provenance = Provenance::Transformed;
            }
        }
        next_event_id = next_event_id
            .checked_add(1)
            .ok_or_else(|| "event ID space is exhausted".to_owned())?;
    }
    track.patterns.push(variation);
    track.active_pattern = pattern_id;
    candidate.active_scene = None;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn set_active_pattern(
    state: tauri::State<AppState>,
    track_id: u64,
    pattern_id: u64,
) -> Result<UiProject, String> {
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
    let pattern_id = PatternId(pattern_id);
    if !track
        .patterns
        .iter()
        .any(|pattern| pattern.id == pattern_id)
    {
        return Err(format!(
            "pattern {} does not exist on track {track_id}",
            pattern_id.0
        ));
    }
    track.active_pattern = pattern_id;
    candidate.active_scene = None;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn capture_scene(
    state: tauri::State<AppState>,
    name: String,
    evolution_policy: String,
) -> Result<UiProject, String> {
    let evolution_policy = parse_evolution_policy(&evolution_policy)?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let next_id = candidate
        .scenes
        .iter()
        .map(|scene| scene.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "scene ID space is exhausted".to_owned())?;
    let scene_id = SceneId(next_id);
    candidate.scenes.push(Scene {
        id: scene_id,
        name: if name.trim().is_empty() {
            format!("Scene {next_id}")
        } else {
            name.trim().to_owned()
        },
        evolution_policy,
        slots: candidate
            .tracks
            .iter()
            .map(|track| SceneSlot {
                track_id: track.id,
                pattern_id: track.active_pattern,
            })
            .collect(),
    });
    candidate.active_scene = Some(scene_id);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn launch_scene(
    state: tauri::State<AppState>,
    scene_id: u64,
    quantization: String,
    custom_numerator: i64,
    custom_denominator: u32,
) -> Result<UiProject, String> {
    let quantization =
        parse_launch_quantization(&quantization, custom_numerator, custom_denominator)?;
    let scene_id = SceneId(scene_id);
    {
        let project = state.project.lock().map_err(|error| error.to_string())?;
        if !project.scenes.iter().any(|scene| scene.id == scene_id) {
            return Err(format!("scene {scene_id:?} does not exist"));
        }
    }
    let playing = {
        let playback = state.playback.lock().map_err(|error| error.to_string())?;
        if let Some(session) = playback.as_ref() {
            session
                .launch_scene(scene_id, quantization)
                .map_err(|error| error.to_string())?;
            true
        } else {
            false
        }
    };
    if !playing {
        let mut candidate = state
            .project
            .lock()
            .map_err(|error| error.to_string())?
            .clone();
        candidate
            .activate_scene_at(scene_id, MusicalTime::ZERO)
            .map_err(|error| error.to_string())?;
        candidate.performance.push(PerformanceEvent {
            time: MusicalTime::ZERO,
            action: PerformanceAction::SceneLaunch {
                scene_id,
                quantization,
            },
        });
        commit_project(&state, candidate)?;
    }
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_and_common_launch_quantization_parse_exactly() {
        assert_eq!(
            parse_launch_quantization("common_pattern", 1, 1).unwrap(),
            LaunchQuantization::CommonPatternBoundary
        );
        assert_eq!(
            parse_launch_quantization("custom", 7, 12).unwrap(),
            LaunchQuantization::Custom(MusicalTime::new(7, 12).unwrap())
        );
        assert!(parse_launch_quantization("custom", 0, 1).is_err());
        assert_eq!(
            parse_evolution_policy("reset").unwrap(),
            EvolutionStatePolicy::Reset
        );
    }
}

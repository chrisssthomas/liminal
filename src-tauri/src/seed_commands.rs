use super::*;

fn require_seed_editable(state: &AppState) -> Result<(), String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before changing the project seed".into());
    }
    if state
        .recording
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop MIDI recording before changing the project seed".into());
    }
    Ok(())
}

fn parse_seed(seed: &str) -> Result<u64, String> {
    seed.parse::<u64>()
        .map_err(|_| "project seed must be a decimal integer from 0 to 18446744073709551615".into())
}

fn deterministic_reroll(seed: u64) -> u64 {
    let next = liminal_core::derive_seed(seed, &[b"project-seed-reroll"]);
    if next == seed {
        seed.wrapping_add(1)
    } else {
        next
    }
}

fn apply_seed(project: &Project, seed: u64) -> Result<Project, String> {
    if project.performance_replay_enabled {
        return Err("disable performance replay before changing the project seed".into());
    }
    let mut candidate = project.clone();
    candidate.root_seed = seed;
    candidate.validate().map_err(|error| error.to_string())?;
    Ok(candidate)
}

#[tauri::command]
pub(super) fn set_project_seed(
    state: tauri::State<AppState>,
    seed: String,
) -> Result<UiProject, String> {
    require_seed_editable(&state)?;
    let seed = parse_seed(&seed)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = apply_seed(&project, seed)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn reroll_project_seed(state: tauri::State<AppState>) -> Result<UiProject, String> {
    require_seed_editable(&state)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let candidate = apply_seed(&project, deterministic_reroll(project.root_seed))?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_parsing_and_projection_preserve_the_full_u64_range() {
        let seed = parse_seed("18446744073709551615").unwrap();
        assert_eq!(seed, u64::MAX);
        assert!(parse_seed("18446744073709551616").is_err());
        assert!(parse_seed("12.5").is_err());

        let project = apply_seed(&foundation_project(), seed).unwrap();
        assert_eq!(project.root_seed, u64::MAX);
        assert_eq!(ui_project(&project).root_seed, u64::MAX.to_string());
    }

    #[test]
    fn reroll_is_deterministic_changes_the_seed_and_respects_replay_ownership() {
        let first = deterministic_reroll(7);
        assert_eq!(deterministic_reroll(7), first);
        assert_ne!(first, 7);

        let mut replaying = foundation_project();
        replaying.performance_origin = Some(replaying.capture_performance_origin());
        replaying.performance_replay_enabled = true;
        let before = replaying.clone();
        assert!(apply_seed(&replaying, first).is_err());
        assert_eq!(replaying, before);
    }
}

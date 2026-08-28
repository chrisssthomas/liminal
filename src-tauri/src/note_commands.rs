use super::*;

#[derive(Deserialize)]
pub(super) struct NoteUpdate {
    id: String,
    start_numerator: i64,
    start_denominator: u32,
    duration_numerator: i64,
    duration_denominator: u32,
    pitch: u8,
    velocity: u8,
    timing_offset_micros: i32,
}

#[derive(Deserialize)]
pub(super) struct NoteCreateAt {
    pub(super) track_id: u64,
    pub(super) start_numerator: i64,
    pub(super) start_denominator: u32,
    pub(super) duration_numerator: i64,
    pub(super) duration_denominator: u32,
    pub(super) pitch: u8,
    pub(super) velocity: u8,
}

#[tauri::command]
pub(super) fn update_note(state: tauri::State<AppState>, update: NoteUpdate) -> Result<(), String> {
    let event_id = update
        .id
        .parse::<u64>()
        .map_err(|_| format!("event ID {} is not an unsigned 64-bit integer", update.id))?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let note = candidate
        .tracks
        .iter_mut()
        .flat_map(|track| &mut track.patterns)
        .flat_map(|pattern| &mut pattern.events)
        .find_map(|event| match event {
            Event::Note(note) if note.id == EventId(event_id) => Some(note),
            _ => None,
        })
        .ok_or_else(|| format!("event {} does not exist", update.id))?;
    note.start = MusicalTime::new(update.start_numerator, update.start_denominator)
        .map_err(|error| error.to_string())?;
    note.duration = MusicalTime::new(update.duration_numerator, update.duration_denominator)
        .map_err(|error| error.to_string())?;
    note.pitch = update.pitch;
    note.velocity = update.velocity;
    note.timing_offset_micros = update.timing_offset_micros;
    for pattern in candidate
        .tracks
        .iter_mut()
        .flat_map(|track| &mut track.patterns)
    {
        pattern.canonicalize();
    }
    commit_project(&state, candidate)
}

#[tauri::command]
pub(super) fn create_note(state: tauri::State<AppState>, track_id: u64) -> Result<UiNote, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let next_id = candidate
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
    let pattern = track
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == track.active_pattern)
        .ok_or_else(|| "active pattern does not exist".to_owned())?;
    let quarter = MusicalTime::new(1, 4).map_err(|error| error.to_string())?;
    let template = pattern
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Note(note) => Some(note),
            _ => None,
        })
        .max_by_key(|note| (note.start, note.id));
    let (mut start, pitch, velocity, channel, duration) = match template {
        Some(note) => (
            note.start
                .checked_add(quarter)
                .map_err(|error| error.to_string())?,
            note.pitch,
            note.velocity,
            note.channel,
            note.duration,
        ),
        None => (MusicalTime::ZERO, 60, 100, 0, quarter),
    };
    if start >= pattern.length {
        start = MusicalTime::ZERO;
    }
    let note = NoteEvent {
        id: EventId(next_id),
        start,
        duration,
        pitch,
        velocity,
        release_velocity: None,
        channel,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    };
    let ui_note = UiNote::from(&note);
    pattern.events.push(Event::Note(note));
    pattern.canonicalize();
    commit_project(&state, candidate)?;
    Ok(ui_note)
}

pub(super) fn insert_note_at(
    candidate: &mut Project,
    request: &NoteCreateAt,
) -> Result<UiNote, String> {
    if request.velocity == 0 {
        return Err("note velocity must be between 1 and 127".to_owned());
    }
    let start = MusicalTime::new(request.start_numerator, request.start_denominator)
        .map_err(|error| error.to_string())?;
    let duration = MusicalTime::new(request.duration_numerator, request.duration_denominator)
        .map_err(|error| error.to_string())?;
    if start < MusicalTime::ZERO || duration <= MusicalTime::ZERO {
        return Err("note start must be non-negative and duration must be positive".to_owned());
    }
    let next_id = candidate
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
        .find(|track| track.id == TrackId(request.track_id))
        .ok_or_else(|| format!("track {} does not exist", request.track_id))?;
    let channel = track.route.channel_override.unwrap_or(0);
    let pattern = track
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == track.active_pattern)
        .ok_or_else(|| "active pattern does not exist".to_owned())?;
    if start >= pattern.length {
        return Err(format!(
            "note start {}/{} must be before pattern length {}/{}",
            start.numerator(),
            start.denominator(),
            pattern.length.numerator(),
            pattern.length.denominator(),
        ));
    }
    if pattern.events.iter().any(|event| {
        matches!(event, Event::Note(note) if note.start == start && note.pitch == request.pitch)
    }) {
        return Err("a note already exists at that grid position and pitch".to_owned());
    }
    let note = NoteEvent {
        id: EventId(next_id),
        start,
        duration,
        pitch: request.pitch,
        velocity: request.velocity,
        release_velocity: None,
        channel,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    };
    let ui_note = UiNote::from(&note);
    pattern.events.push(Event::Note(note));
    pattern.canonicalize();
    Ok(ui_note)
}

#[tauri::command]
pub(super) fn create_note_at(
    state: tauri::State<AppState>,
    request: NoteCreateAt,
) -> Result<UiNote, String> {
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let note = insert_note_at(&mut candidate, &request)?;
    commit_project(&state, candidate)?;
    Ok(note)
}
#[tauri::command]
pub(super) fn delete_event(state: tauri::State<AppState>, event_id: String) -> Result<(), String> {
    let parsed_event_id = event_id
        .parse::<u64>()
        .map_err(|_| format!("event ID {event_id} is not an unsigned 64-bit integer"))?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let mut deleted = false;
    for pattern in candidate
        .tracks
        .iter_mut()
        .flat_map(|track| &mut track.patterns)
    {
        let before = pattern.events.len();
        pattern
            .events
            .retain(|event| event.id() != EventId(parsed_event_id));
        deleted |= pattern.events.len() != before;
    }
    if !deleted {
        return Err(format!("event {event_id} does not exist"));
    }
    commit_project(&state, candidate)
}

#[tauri::command]
pub(super) fn history_status(state: tauri::State<AppState>) -> Result<HistoryStatus, String> {
    let history = state.history.lock().map_err(|error| error.to_string())?;
    Ok(history_status_value(&history))
}

#[tauri::command]
pub(super) fn undo_project(state: tauri::State<AppState>) -> Result<HistoryStatus, String> {
    let mut project = state.project.lock().map_err(|error| error.to_string())?;
    let mut history = state.history.lock().map_err(|error| error.to_string())?;
    let previous = history
        .undo
        .pop()
        .ok_or_else(|| "nothing to undo".to_owned())?;
    history.redo.push(project.clone());
    *project = previous;
    let snapshot = project.clone();
    let status = history_status_value(&history);
    drop(history);
    drop(project);
    apply_link_configuration(&state, &snapshot)?;
    persist_if_configured(&state, &snapshot)?;
    Ok(status)
}

#[tauri::command]
pub(super) fn redo_project(state: tauri::State<AppState>) -> Result<HistoryStatus, String> {
    let mut project = state.project.lock().map_err(|error| error.to_string())?;
    let mut history = state.history.lock().map_err(|error| error.to_string())?;
    let next = history
        .redo
        .pop()
        .ok_or_else(|| "nothing to redo".to_owned())?;
    history.undo.push(project.clone());
    *project = next;
    let snapshot = project.clone();
    let status = history_status_value(&history);
    drop(history);
    drop(project);
    apply_link_configuration(&state, &snapshot)?;
    persist_if_configured(&state, &snapshot)?;
    Ok(status)
}

use super::*;
use liminal_import::{ImportReport, SourceFormat, import_midi_file};

#[derive(Serialize)]
pub(super) struct UiMidiImportResult {
    pub(super) project: UiProject,
    pub(super) source_format: &'static str,
    pub(super) source_ppqn: u16,
    pub(super) imported_tracks: usize,
    pub(super) imported_events: usize,
    pub(super) ignored_events: usize,
    pub(super) unmatched_note_offs: usize,
    pub(super) closed_dangling_notes: usize,
    pub(super) ignored_tempo_changes: usize,
}

impl UiMidiImportResult {
    pub(super) fn from_report(report: ImportReport) -> Self {
        let project = ui_project(&report.project);
        Self {
            project,
            source_format: match report.source_format {
                SourceFormat::Type0 => "type_0",
                SourceFormat::Type1 => "type_1",
            },
            source_ppqn: report.source_ppqn,
            imported_tracks: report.imported_track_count,
            imported_events: report.imported_event_count,
            ignored_events: report.ignored_event_count,
            unmatched_note_offs: report.unmatched_note_off_count,
            closed_dangling_notes: report.closed_dangling_note_count,
            ignored_tempo_changes: report.ignored_tempo_change_count,
        }
    }
}

#[tauri::command]
pub(super) fn import_midi_project(
    state: tauri::State<AppState>,
    path: String,
) -> Result<UiMidiImportResult, String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop transport before importing MIDI".into());
    }
    if state
        .recording
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("stop MIDI input recording before importing a file".into());
    }
    let report = import_midi_file(Path::new(&path)).map_err(|error| error.to_string())?;
    let project = report.project.clone();
    apply_link_configuration(&state, &project)?;
    *state.transport.lock().map_err(|error| error.to_string())? = Transport::from_project(&project);
    *state.project.lock().map_err(|error| error.to_string())? = project;
    *state.history.lock().map_err(|error| error.to_string())? = EditHistory::default();
    *state
        .project_path
        .lock()
        .map_err(|error| error.to_string())? = None;
    *state
        .controller_worker
        .lock()
        .map_err(|error| error.to_string())? = None;
    *state
        .input_monitor
        .lock()
        .map_err(|error| error.to_string())? = None;
    Ok(UiMidiImportResult::from_report(report))
}

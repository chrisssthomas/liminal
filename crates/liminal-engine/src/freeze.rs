use liminal_core::{Event, Project, Provenance, TrackId};

use crate::{EngineError, transform_pattern_notes_with_library};

/// Replaces one track's active pattern with the evaluated notes from the selected cycle.
///
/// Non-note expression events remain authored and the transform graph is removed,
/// making the selected result ordinary editable project data.
pub fn freeze_pattern_cycle(
    project: &mut Project,
    track_id: TrackId,
    cycle: i64,
) -> Result<usize, EngineError> {
    let pattern_id = project
        .tracks
        .iter()
        .find(|track| track.id == track_id)
        .map(|track| track.active_pattern)
        .ok_or(EngineError::MissingFreezeTrack(track_id.0))?;
    let pattern_snapshot = project
        .tracks
        .iter()
        .find(|track| track.id == track_id)
        .and_then(|track| {
            track
                .patterns
                .iter()
                .find(|pattern| pattern.id == pattern_id)
        })
        .cloned()
        .ok_or(EngineError::MissingFreezePattern(pattern_id.0))?;
    let graph = project
        .pattern_transforms
        .iter()
        .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id);
    let mut notes = transform_pattern_notes_with_library(
        project.root_seed,
        &pattern_snapshot,
        graph,
        &project.reusable_transform_graphs,
        cycle,
    )?;
    for note in &mut notes {
        note.provenance = Provenance::Frozen;
    }
    let frozen_count = notes.len();
    let pattern = project
        .tracks
        .iter_mut()
        .find(|track| track.id == track_id)
        .and_then(|track| {
            track
                .patterns
                .iter_mut()
                .find(|pattern| pattern.id == pattern_id)
        })
        .ok_or(EngineError::MissingFreezePattern(pattern_id.0))?;
    let mut frozen_events = notes.into_iter().map(Event::Note).collect::<Vec<_>>();
    frozen_events.extend(
        pattern_snapshot
            .events
            .iter()
            .filter(|event| !matches!(event, Event::Note(_)))
            .cloned(),
    );
    pattern.events = frozen_events;
    pattern.canonicalize();
    project
        .pattern_transforms
        .retain(|graph| graph.track_id != track_id || graph.pattern_id != pattern_id);
    project.validate()?;
    Ok(frozen_count)
}

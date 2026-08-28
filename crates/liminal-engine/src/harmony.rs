use liminal_core::{
    Event, EventId, HarmonyLane, HarmonyLaneId, HarmonyTensionFeedback, NoteEvent, Project,
    Provenance, TensionSettings, derive_seed,
};
use liminal_music::{HarmonyCycle, HarmonyRuntime};
use liminal_time::MusicalTime;

use crate::{
    EngineError, RenderedEvent, analysis::analyze_rendered_tension, render_untuned,
    time_math::scale_time,
};

pub(crate) fn harmony_event_id(
    project_seed: u64,
    lane_id: HarmonyLaneId,
    cycle: u64,
    step: u8,
    voice: u8,
) -> EventId {
    EventId(derive_seed(
        project_seed,
        &[
            b"harmony-event",
            &lane_id.0.to_le_bytes(),
            &cycle.to_le_bytes(),
            &[step],
            &[voice],
        ],
    ))
}

pub(crate) fn harmony_lane_with_tension_feedback(
    project: &Project,
    lane: &HarmonyLane,
    events: &[RenderedEvent],
    cycle: u64,
    cycle_start: MusicalTime,
    pattern_length: MusicalTime,
) -> Result<HarmonyLane, EngineError> {
    let mut resolved = harmony_lane_locked_to_project_key(project, lane);
    let HarmonyTensionFeedback::Track {
        source_track_id,
        influence_milli,
    } = lane.tension_feedback
    else {
        return Ok(resolved);
    };
    let report = analyze_rendered_tension(
        project,
        events,
        source_track_id,
        cycle,
        cycle_start,
        pattern_length,
    )
    .map_err(|error| EngineError::Harmony(error.to_string()))?;
    for value in &mut resolved.tension_curve {
        let retained = u32::from(*value).saturating_mul(u32::from(1_000 - influence_milli));
        let feedback = u32::from(report.score_milli).saturating_mul(u32::from(influence_milli));
        *value = u16::try_from((retained + feedback) / 1_000).unwrap_or(1_000);
    }
    Ok(resolved)
}

fn project_key_allows(settings: &TensionSettings, pitch_class: u8) -> bool {
    let relative = (pitch_class + 12 - settings.harmony_root) % 12;
    settings.harmony_pitch_class_mask & (1_u16 << relative) != 0
}

fn nearest_project_key_pitch_class(settings: &TensionSettings, pitch_class: u8) -> u8 {
    for distance in 0..=6_u8 {
        let below = (pitch_class + 12 - distance) % 12;
        if project_key_allows(settings, below) {
            return below;
        }
        if distance > 0 {
            let above = (pitch_class + distance) % 12;
            if project_key_allows(settings, above) {
                return above;
            }
        }
    }
    pitch_class
}

fn nearest_project_key_note(settings: &TensionSettings, pitch: u8) -> u8 {
    for distance in 0..=127_u8 {
        if let Some(candidate) = pitch.checked_sub(distance)
            && project_key_allows(settings, candidate % 12)
        {
            return candidate;
        }
        if distance > 0
            && let Some(candidate) = pitch.checked_add(distance)
            && candidate <= 127
            && project_key_allows(settings, candidate % 12)
        {
            return candidate;
        }
    }
    pitch
}

fn harmony_lane_locked_to_project_key(project: &Project, lane: &HarmonyLane) -> HarmonyLane {
    let mut resolved = lane.clone();
    if !lane.lock_to_project_key {
        return resolved;
    }
    for chord in &mut resolved.chords {
        let mut locked_mask = 0_u16;
        for pitch_class in 0..12_u8 {
            if chord.pitch_class_mask & (1_u16 << pitch_class) != 0 {
                let locked = nearest_project_key_pitch_class(&project.tension, pitch_class);
                locked_mask |= 1_u16 << locked;
            }
        }
        chord.root_pitch_class =
            nearest_project_key_pitch_class(&project.tension, chord.root_pitch_class);
        chord.bass_pitch_class = chord
            .bass_pitch_class
            .map(|pitch_class| nearest_project_key_pitch_class(&project.tension, pitch_class));
        chord.pitch_class_mask = locked_mask;
    }
    for pinned in resolved.voice_leading.pinned_voices.iter_mut().flatten() {
        *pinned = nearest_project_key_note(&project.tension, *pinned);
    }
    resolved
}

fn pattern_length(project: &Project, lane: &HarmonyLane) -> Result<MusicalTime, EngineError> {
    project
        .tracks
        .iter()
        .find(|track| track.id == lane.track_id)
        .and_then(|track| {
            track
                .patterns
                .iter()
                .find(|pattern| pattern.id == lane.pattern_id)
        })
        .map(|pattern| pattern.length)
        .ok_or(EngineError::MissingHarmonyPattern)
}
pub fn evaluate_harmony_cycle(
    project: &Project,
    lane_id: HarmonyLaneId,
    cycle: i64,
) -> Result<HarmonyCycle, EngineError> {
    project.validate()?;
    let cycle = u64::try_from(cycle).map_err(|_| EngineError::InvalidHarmonyCycle)?;
    let lane = project
        .harmony_lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .ok_or(EngineError::MissingHarmonyLane(lane_id.0))?;
    let length = pattern_length(project, lane)?;
    let feedback_events = if matches!(lane.tension_feedback, HarmonyTensionFeedback::Disabled) {
        Vec::new()
    } else {
        let end = length.checked_mul_i64(
            i64::try_from(cycle.saturating_add(1))
                .map_err(|_| liminal_time::TimeError::Overflow)?,
        )?;
        render_untuned(project, MusicalTime::ZERO, end)?
    };
    let mut runtime = HarmonyRuntime::new(project.root_seed, lane);
    let mut resolved = None;
    for current_cycle in 0..=cycle {
        let cycle_start = length.checked_mul_i64(
            i64::try_from(current_cycle).map_err(|_| liminal_time::TimeError::Overflow)?,
        )?;
        let evaluation_lane = harmony_lane_with_tension_feedback(
            project,
            lane,
            &feedback_events,
            current_cycle,
            cycle_start,
            length,
        )?;
        resolved = Some(
            runtime
                .resolve_cycle(&evaluation_lane, current_cycle)
                .map_err(|error| EngineError::Harmony(error.to_string()))?,
        );
    }
    resolved.ok_or_else(|| EngineError::Harmony("harmony cycle did not resolve".into()))
}

fn cycle_notes(
    project_seed: u64,
    lane: &HarmonyLane,
    pattern_length: MusicalTime,
    cycle: u64,
    generated: &HarmonyCycle,
) -> Result<Vec<NoteEvent>, EngineError> {
    let step_time = scale_time(pattern_length, 1, u32::from(lane.steps_per_cycle))?;
    let duration = scale_time(step_time, u32::from(lane.gate_milli), 1_000)?;
    let mut notes = Vec::new();
    for step in &generated.steps {
        let start = step_time.checked_mul_i64(i64::from(step.step))?;
        for (voice, pitch) in step.pitches.iter().copied().enumerate() {
            let voice = u8::try_from(voice).map_err(|_| {
                EngineError::Harmony("harmony voicing exceeds the supported voice count".into())
            })?;
            notes.push(NoteEvent {
                id: harmony_event_id(project_seed, lane.id, cycle, step.step, voice),
                start,
                duration,
                pitch,
                velocity: lane.velocity,
                release_velocity: None,
                channel: lane.channel,
                timing_offset_micros: 0,
                provenance: Provenance::Generated,
            });
        }
    }
    Ok(notes)
}

pub(crate) fn resolve_harmony_cycle_notes(
    project_seed: u64,
    lane: &HarmonyLane,
    pattern_length: MusicalTime,
    cycle: u64,
    runtime: &mut HarmonyRuntime,
) -> Result<(HarmonyCycle, Vec<NoteEvent>), EngineError> {
    let generated = runtime
        .resolve_cycle(lane, cycle)
        .map_err(|error| EngineError::Harmony(error.to_string()))?;
    let notes = cycle_notes(project_seed, lane, pattern_length, cycle, &generated)?;
    Ok((generated, notes))
}

/// Appends one generated harmony cycle as ordinary editable notes and disables its lane.
pub fn freeze_harmony_lane_cycle(
    project: &mut Project,
    lane_id: HarmonyLaneId,
    cycle: i64,
) -> Result<usize, EngineError> {
    project.validate()?;
    let cycle = u64::try_from(cycle).map_err(|_| EngineError::InvalidHarmonyCycle)?;
    let lane_index = project
        .harmony_lanes
        .iter()
        .position(|lane| lane.id == lane_id)
        .ok_or(EngineError::MissingHarmonyLane(lane_id.0))?;
    let lane = project.harmony_lanes[lane_index].clone();
    let pattern_length = pattern_length(project, &lane)?;
    let generated = evaluate_harmony_cycle(
        project,
        lane_id,
        i64::try_from(cycle).map_err(|_| liminal_time::TimeError::Overflow)?,
    )?;
    let mut notes = cycle_notes(project.root_seed, &lane, pattern_length, cycle, &generated)?;
    for note in &mut notes {
        note.provenance = Provenance::Frozen;
    }
    let count = notes.len();
    let pattern = project
        .tracks
        .iter_mut()
        .find(|track| track.id == lane.track_id)
        .and_then(|track| {
            track
                .patterns
                .iter_mut()
                .find(|pattern| pattern.id == lane.pattern_id)
        })
        .ok_or(EngineError::MissingHarmonyPattern)?;
    pattern.events.extend(notes.into_iter().map(Event::Note));
    pattern.canonicalize();
    project.harmony_lanes[lane_index].enabled = false;
    project.validate()?;
    Ok(count)
}

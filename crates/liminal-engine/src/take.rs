use std::collections::{BTreeMap, BTreeSet, VecDeque};

use liminal_core::{
    ChannelPressureEvent, ControlChangeEvent, Event, EventId, NoteEvent, Pattern, PitchBendEvent,
    PolyPressureEvent, ProgramChangeEvent, Project, Provenance, TrackId, derive_seed,
};
use liminal_time::MusicalTime;

use crate::{EngineError, MessageKind, RenderedEvent, render_take};

#[derive(Clone)]
struct PendingNote {
    event: RenderedEvent,
}

fn frozen_event_id(
    project_seed: u64,
    track_id: TrackId,
    ordinal: u64,
    source_event: EventId,
    used_ids: &mut BTreeSet<EventId>,
) -> EventId {
    let mut collision = 0_u64;
    loop {
        let id = EventId(derive_seed(
            project_seed,
            &[
                b"frozen-performance-take",
                &track_id.0.to_le_bytes(),
                &ordinal.to_le_bytes(),
                &source_event.0.to_le_bytes(),
                &collision.to_le_bytes(),
            ],
        ));
        if used_ids.insert(id) {
            return id;
        }
        collision = collision.saturating_add(1);
    }
}

fn freeze_track_events(
    project_seed: u64,
    track_id: TrackId,
    track_index: usize,
    route_latency_micros: i32,
    start: MusicalTime,
    events: &[RenderedEvent],
    used_ids: &mut BTreeSet<EventId>,
) -> Result<Vec<Event>, EngineError> {
    let mut active = BTreeMap::<(EventId, u8, u8), VecDeque<PendingNote>>::new();
    let mut frozen_events = Vec::new();
    for event in events
        .iter()
        .filter(|event| event.track_index == track_index)
    {
        let mut expression_id = || {
            frozen_event_id(
                project_seed,
                track_id,
                u64::try_from(frozen_events.len()).unwrap_or(u64::MAX),
                event.source_event,
                used_ids,
            )
        };
        let expression_start = event.time.checked_sub(start)?;
        let expression_timing = event
            .timing_offset_micros
            .checked_sub(route_latency_micros)
            .ok_or(EngineError::TakeTimingOutOfRange)?;
        let expression = match event.kind {
            MessageKind::ControlChange => Some(Event::ControlChange(ControlChangeEvent {
                id: expression_id(),
                start: expression_start,
                controller: event.data1,
                value: event.data2,
                channel: event.channel,
                timing_offset_micros: expression_timing,
                provenance: Provenance::Frozen,
            })),
            MessageKind::PitchBend => Some(Event::PitchBend(PitchBendEvent {
                id: expression_id(),
                start: expression_start,
                value: u16::from(event.data1) | (u16::from(event.data2) << 7),
                channel: event.channel,
                timing_offset_micros: expression_timing,
                provenance: Provenance::Frozen,
            })),
            MessageKind::ChannelPressure => Some(Event::ChannelPressure(ChannelPressureEvent {
                id: expression_id(),
                start: expression_start,
                pressure: event.data1,
                channel: event.channel,
                timing_offset_micros: expression_timing,
                provenance: Provenance::Frozen,
            })),
            MessageKind::PolyPressure => Some(Event::PolyPressure(PolyPressureEvent {
                id: expression_id(),
                start: expression_start,
                pitch: event.data1,
                pressure: event.data2,
                channel: event.channel,
                timing_offset_micros: expression_timing,
                provenance: Provenance::Frozen,
            })),
            MessageKind::ProgramChange => Some(Event::ProgramChange(ProgramChangeEvent {
                id: expression_id(),
                start: expression_start,
                program: event.data1,
                channel: event.channel,
                timing_offset_micros: expression_timing,
                provenance: Provenance::Frozen,
            })),
            MessageKind::NoteOff | MessageKind::NoteOn => None,
        };
        if let Some(expression) = expression {
            frozen_events.push(expression);
            continue;
        }
        let key = (event.source_event, event.channel, event.data1);
        if event.kind == MessageKind::NoteOn && event.data2 > 0 {
            active.entry(key).or_default().push_back(PendingNote {
                event: event.clone(),
            });
            continue;
        }
        if !matches!(event.kind, MessageKind::NoteOff | MessageKind::NoteOn) {
            continue;
        }
        let Some(pending) = active.get_mut(&key).and_then(VecDeque::pop_front) else {
            return Err(EngineError::UnmatchedTakeNoteOff);
        };
        let note_start = pending.event.time.checked_sub(start)?;
        let duration = event.time.checked_sub(pending.event.time)?;
        let ordinal = u64::try_from(frozen_events.len()).unwrap_or(u64::MAX);
        frozen_events.push(Event::Note(NoteEvent {
            id: frozen_event_id(
                project_seed,
                track_id,
                ordinal,
                pending.event.source_event,
                used_ids,
            ),
            start: note_start,
            duration,
            pitch: pending.event.data1,
            velocity: pending.event.data2,
            release_velocity: (event.data2 > 0).then_some(event.data2),
            channel: pending.event.channel,
            timing_offset_micros: pending
                .event
                .timing_offset_micros
                .checked_sub(route_latency_micros)
                .ok_or(EngineError::TakeTimingOutOfRange)?,
            provenance: Provenance::Frozen,
        }));
    }
    frozen_events.sort_by_key(|event| (event.start(), event.id()));
    Ok(frozen_events)
}

pub fn freeze_performance_take(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<Project, EngineError> {
    if end <= start {
        return Err(EngineError::InvalidTakeRange);
    }
    let events = render_take(project, start, end)?;
    let length = end.checked_sub(start)?;
    let mut frozen = project.clone();
    let mut used_ids = BTreeSet::new();
    for (track_index, track) in frozen.tracks.iter_mut().enumerate() {
        let pattern_id = track.active_pattern;
        let events = freeze_track_events(
            project.root_seed,
            track.id,
            track_index,
            track.route.latency_micros,
            start,
            &events,
            &mut used_ids,
        )?;
        track.patterns = vec![Pattern {
            id: pattern_id,
            name: "Frozen performance take".into(),
            length,
            seed: derive_seed(
                project.root_seed,
                &[b"frozen-performance-pattern", &track.id.0.to_le_bytes()],
            ),
            events,
        }];
    }
    frozen.loop_start = MusicalTime::ZERO;
    frozen.loop_end = length;
    frozen.scenes.clear();
    frozen.active_scene = None;
    frozen.performance.clear();
    frozen.performance_origin = None;
    frozen.performance_replay_enabled = false;
    frozen.procedural_lanes.clear();
    frozen.evolution_lanes.clear();
    frozen.controller_mappings.clear();
    frozen.pattern_transforms.clear();
    frozen.reusable_transform_graphs.clear();
    frozen.validate()?;
    Ok(frozen)
}

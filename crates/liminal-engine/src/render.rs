use std::collections::BTreeMap;

use liminal_core::{
    Event, EventId, HarmonyTensionFeedback, Pattern, PerformanceAction, ProceduralGenerator,
    ProceduralLane, ProceduralTransform, Project, derive_seed,
};
use liminal_evolution::{EvolutionRuntime, EvolutionValues};
use liminal_music::{HarmonyRuntime, MotifRuntime};
use liminal_time::{MusicalTime, TimeError};

use crate::{
    EngineError, MessageKind, RenderedEvent,
    harmony::{harmony_lane_with_tension_feedback, resolve_harmony_cycle_notes},
    motif::resolve_motif_cycle_notes,
    relationship::apply_cross_track_relationships,
    rhythm::resolve_drum_role_cycle_notes,
    time_math::scale_time,
    transform_pattern_notes_with_library,
};

use crate::tuning::{TuningRenderState, apply_tuning};

fn procedural_event_id(
    project_seed: u64,
    lane: &ProceduralLane,
    cycle: i64,
    step: u16,
    ratchet: u8,
) -> EventId {
    let lane_bytes = lane.id.0.to_le_bytes();
    let cycle_bytes = cycle.to_le_bytes();
    let step_bytes = step.to_le_bytes();
    let ratchet_bytes = [ratchet];
    EventId(derive_seed(
        project_seed,
        &[
            b"procedural-event",
            &lane_bytes,
            &cycle_bytes,
            &step_bytes,
            &ratchet_bytes,
        ],
    ))
}

fn occurrence_voice_id(project_seed: u64, track_id: u64, event_id: EventId, cycle: i64) -> u64 {
    derive_seed(
        project_seed,
        &[
            b"rendered-voice",
            &track_id.to_le_bytes(),
            &event_id.0.to_le_bytes(),
            &cycle.to_le_bytes(),
        ],
    )
}
#[derive(Clone, Copy)]
struct ProceduralRenderContext<'a> {
    project: &'a Project,
    pattern: &'a Pattern,
    track_index: usize,
    channel_override: Option<u8>,
    latency_micros: i32,
    cycle: i64,
    cycle_start: MusicalTime,
    start: MusicalTime,
    end: MusicalTime,
}

fn render_procedural_lane(
    context: &ProceduralRenderContext<'_>,
    lane: &ProceduralLane,
    evolution: EvolutionValues,
    output: &mut Vec<RenderedEvent>,
) -> Result<(), TimeError> {
    let ProceduralRenderContext {
        project,
        pattern,
        track_index,
        channel_override,
        latency_micros,
        cycle,
        cycle_start,
        start,
        end,
    } = *context;
    if !lane.enabled {
        return Ok(());
    }
    let ProceduralGenerator::Euclidean {
        pulses,
        steps,
        rotation,
        pitch,
        velocity,
        channel,
        gate_milli,
    } = lane.generator;
    let pulses = evolution.pulse_count.unwrap_or(pulses).min(steps);
    let step_time = scale_time(pattern.length, 1, u32::from(steps))?;
    let mut ratchet_count = 1_u8;
    for transform in &lane.transforms {
        if let ProceduralTransform::RatchetAccumulator {
            base,
            increment,
            every_cycles,
            maximum,
        } = *transform
        {
            let stages = u64::try_from(cycle).unwrap_or(0) / u64::from(every_cycles);
            let accumulated =
                u64::from(base).saturating_add(stages.saturating_mul(u64::from(increment)));
            ratchet_count = u8::try_from(accumulated.min(u64::from(maximum))).unwrap_or(maximum);
        }
    }
    if let Some(evolved) = evolution.ratchet_count {
        ratchet_count = evolved;
    }

    for step in 0..steps {
        let rotated = (i32::from(step) + i32::from(rotation)).rem_euclid(i32::from(steps));
        if (rotated * i32::from(pulses)).rem_euclid(i32::from(steps)) >= i32::from(pulses) {
            continue;
        }
        let mut included = true;
        for transform in &lane.transforms {
            if let ProceduralTransform::SeededProbability {
                probability_milli,
                seed_offset,
            } = *transform
            {
                let lane_bytes = lane.id.0.to_le_bytes();
                let cycle_bytes = cycle.to_le_bytes();
                let step_bytes = step.to_le_bytes();
                let offset_bytes = seed_offset.to_le_bytes();
                let decision = derive_seed(
                    project.root_seed,
                    &[
                        b"probability-mask",
                        &lane_bytes,
                        &cycle_bytes,
                        &step_bytes,
                        &offset_bytes,
                    ],
                ) % 1_000;
                let probability_milli = evolution.probability_milli.unwrap_or(probability_milli);
                included &= decision < u64::from(probability_milli);
            }
        }
        if !included {
            continue;
        }

        let step_offset = step_time.checked_mul_i64(i64::from(step))?;
        let ratchet_time = scale_time(step_time, 1, u32::from(ratchet_count))?;
        let note_duration = scale_time(ratchet_time, u32::from(gate_milli), 1_000)?;
        for ratchet in 0..ratchet_count {
            let ratchet_offset = ratchet_time.checked_mul_i64(i64::from(ratchet))?;
            let note_on = cycle_start
                .checked_add(step_offset)?
                .checked_add(ratchet_offset)?;
            let note_off = note_on.checked_add(note_duration)?;
            let source_event = procedural_event_id(project.root_seed, lane, cycle, step, ratchet);
            let voice_id = source_event.0;
            let resolved_channel = channel_override.unwrap_or(channel);
            if note_on >= start && note_on < end {
                output.push(RenderedEvent {
                    time: note_on,
                    timing_offset_micros: latency_micros,
                    track_index,
                    source_event,
                    voice_id,
                    kind: MessageKind::NoteOn,
                    channel: resolved_channel,
                    data1: pitch,
                    data2: velocity,
                    target_frequency_microhertz: None,
                    tuning_error_microcents: None,
                });
            }
            if note_off >= start && note_off < end {
                output.push(RenderedEvent {
                    time: note_off,
                    timing_offset_micros: latency_micros,
                    track_index,
                    source_event,
                    voice_id,
                    kind: MessageKind::NoteOff,
                    channel: resolved_channel,
                    data1: pitch,
                    data2: 0,
                    target_frequency_microhertz: None,
                    tuning_error_microcents: None,
                });
            }
        }
    }
    Ok(())
}

fn render_raw_independent(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<Vec<RenderedEvent>, EngineError> {
    project.validate()?;
    let mut output = Vec::new();
    let mut evolution_runtime = EvolutionRuntime::new(project.root_seed, &project.evolution_lanes);
    for (track_index, track) in project.tracks.iter().enumerate() {
        if track.muted {
            continue;
        }
        let Some(pattern) = track
            .patterns
            .iter()
            .find(|pattern| pattern.id == track.active_pattern)
        else {
            continue;
        };
        let mut harmony_runtimes = project
            .harmony_lanes
            .iter()
            .filter(|lane| {
                lane.enabled && lane.track_id == track.id && lane.pattern_id == pattern.id
            })
            .map(|lane| (lane.id, HarmonyRuntime::new(project.root_seed, lane)))
            .collect::<BTreeMap<_, _>>();
        let mut motif_runtimes = project
            .motif_lanes
            .iter()
            .filter(|lane| {
                lane.enabled && lane.track_id == track.id && lane.pattern_id == pattern.id
            })
            .map(|lane| (lane.id, MotifRuntime::new(project.root_seed, lane)))
            .collect::<BTreeMap<_, _>>();
        let mut cycle = 0_i64;
        loop {
            let cycle_start = pattern.length.checked_mul_i64(cycle)?;
            if cycle_start >= end {
                break;
            }
            let transform_graph = project
                .pattern_transforms
                .iter()
                .find(|graph| graph.track_id == track.id && graph.pattern_id == pattern.id);
            let transformed_notes = transform_pattern_notes_with_library(
                project.root_seed,
                pattern,
                transform_graph,
                &project.reusable_transform_graphs,
                cycle,
            )?;
            for note in &transformed_notes {
                let voice_id = occurrence_voice_id(project.root_seed, track.id.0, note.id, cycle);
                let note_on = cycle_start.checked_add(note.start)?;
                let note_off = note_on.checked_add(note.duration)?;
                let channel = track.route.channel_override.unwrap_or(note.channel);
                if note_on >= start && note_on < end {
                    output.push(RenderedEvent {
                        time: note_on,
                        timing_offset_micros: note.timing_offset_micros
                            + track.route.latency_micros,
                        track_index,
                        source_event: note.id,
                        voice_id,
                        kind: MessageKind::NoteOn,
                        channel,
                        data1: note.pitch,
                        data2: note.velocity,
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    });
                }
                if note_off >= start && note_off < end {
                    output.push(RenderedEvent {
                        time: note_off,
                        timing_offset_micros: note.timing_offset_micros
                            + track.route.latency_micros,
                        track_index,
                        source_event: note.id,
                        voice_id,
                        kind: MessageKind::NoteOff,
                        channel,
                        data1: note.pitch,
                        data2: note.release_velocity.unwrap_or(0),
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    });
                }
            }
            for event in &pattern.events {
                let (event_id, event_start, timing_offset_micros, kind, channel, data1, data2) =
                    match event {
                        Event::Note(_) => continue,
                        Event::ControlChange(control) => (
                            control.id,
                            control.start,
                            control.timing_offset_micros,
                            MessageKind::ControlChange,
                            control.channel,
                            control.controller,
                            control.value,
                        ),
                        Event::PitchBend(bend) => (
                            bend.id,
                            bend.start,
                            bend.timing_offset_micros,
                            MessageKind::PitchBend,
                            bend.channel,
                            u8::try_from(bend.value & 0x7f).unwrap_or(0),
                            u8::try_from(bend.value >> 7).unwrap_or(0),
                        ),
                        Event::ChannelPressure(pressure) => (
                            pressure.id,
                            pressure.start,
                            pressure.timing_offset_micros,
                            MessageKind::ChannelPressure,
                            pressure.channel,
                            pressure.pressure,
                            0,
                        ),
                        Event::PolyPressure(pressure) => (
                            pressure.id,
                            pressure.start,
                            pressure.timing_offset_micros,
                            MessageKind::PolyPressure,
                            pressure.channel,
                            pressure.pitch,
                            pressure.pressure,
                        ),
                        Event::ProgramChange(program) => (
                            program.id,
                            program.start,
                            program.timing_offset_micros,
                            MessageKind::ProgramChange,
                            program.channel,
                            program.program,
                            0,
                        ),
                    };
                let event_time = cycle_start.checked_add(event_start)?;
                if event_time >= start && event_time < end {
                    output.push(RenderedEvent {
                        time: event_time,
                        timing_offset_micros: timing_offset_micros + track.route.latency_micros,
                        track_index,
                        source_event: event_id,
                        voice_id: event_id.0,
                        kind,
                        channel: track.route.channel_override.unwrap_or(channel),
                        data1,
                        data2,
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    });
                }
            }
            for lane in project
                .procedural_lanes
                .iter()
                .filter(|lane| lane.track_id == track.id && lane.pattern_id == pattern.id)
            {
                let evolution =
                    evolution_runtime.resolve_lane(lane.id, u64::try_from(cycle).unwrap_or(0));
                render_procedural_lane(
                    &ProceduralRenderContext {
                        project,
                        pattern,
                        track_index,
                        channel_override: track.route.channel_override,
                        latency_micros: track.route.latency_micros,
                        cycle,
                        cycle_start,
                        start,
                        end,
                    },
                    lane,
                    evolution,
                    &mut output,
                )?;
            }
            for lane in project.harmony_lanes.iter().filter(|lane| {
                lane.enabled && lane.track_id == track.id && lane.pattern_id == pattern.id
            }) {
                let runtime = harmony_runtimes
                    .get_mut(&lane.id)
                    .ok_or_else(|| EngineError::Harmony("harmony runtime is missing".into()))?;
                let cycle_u64 = u64::try_from(cycle).map_err(|_| TimeError::Overflow)?;
                let resolved_lane = harmony_lane_with_tension_feedback(
                    project,
                    lane,
                    &output,
                    cycle_u64,
                    cycle_start,
                    pattern.length,
                )?;
                let evaluation_lane = &resolved_lane;
                let (_, notes) = resolve_harmony_cycle_notes(
                    project.root_seed,
                    evaluation_lane,
                    pattern.length,
                    cycle_u64,
                    runtime,
                )?;
                for note in notes {
                    let note_on = cycle_start.checked_add(note.start)?;
                    let note_off = note_on.checked_add(note.duration)?;
                    let channel = track.route.channel_override.unwrap_or(note.channel);
                    if note_on >= start && note_on < end {
                        output.push(RenderedEvent {
                            time: note_on,
                            timing_offset_micros: track.route.latency_micros,
                            track_index,
                            source_event: note.id,
                            voice_id: note.id.0,
                            kind: MessageKind::NoteOn,
                            channel,
                            data1: note.pitch,
                            data2: note.velocity,
                            target_frequency_microhertz: None,
                            tuning_error_microcents: None,
                        });
                    }
                    if note_off >= start && note_off < end {
                        output.push(RenderedEvent {
                            time: note_off,
                            timing_offset_micros: track.route.latency_micros,
                            track_index,
                            source_event: note.id,
                            voice_id: note.id.0,
                            kind: MessageKind::NoteOff,
                            channel,
                            data1: note.pitch,
                            data2: 0,
                            target_frequency_microhertz: None,
                            tuning_error_microcents: None,
                        });
                    }
                }
            }
            for lane in project.motif_lanes.iter().filter(|lane| {
                lane.enabled && lane.track_id == track.id && lane.pattern_id == pattern.id
            }) {
                let runtime = motif_runtimes
                    .get_mut(&lane.id)
                    .ok_or_else(|| EngineError::Motif("motif runtime is missing".into()))?;
                let (_, notes) = resolve_motif_cycle_notes(
                    project.root_seed,
                    lane,
                    pattern.length,
                    u64::try_from(cycle).map_err(|_| TimeError::Overflow)?,
                    runtime,
                )?;
                for note in notes {
                    let note_on = cycle_start.checked_add(note.start)?;
                    let note_off = note_on.checked_add(note.duration)?;
                    let channel = track.route.channel_override.unwrap_or(note.channel);
                    if note_on >= start && note_on < end {
                        output.push(RenderedEvent {
                            time: note_on,
                            timing_offset_micros: track.route.latency_micros,
                            track_index,
                            source_event: note.id,
                            voice_id: note.id.0,
                            kind: MessageKind::NoteOn,
                            channel,
                            data1: note.pitch,
                            data2: note.velocity,
                            target_frequency_microhertz: None,
                            tuning_error_microcents: None,
                        });
                    }
                    if note_off >= start && note_off < end {
                        output.push(RenderedEvent {
                            time: note_off,
                            timing_offset_micros: track.route.latency_micros,
                            track_index,
                            source_event: note.id,
                            voice_id: note.id.0,
                            kind: MessageKind::NoteOff,
                            channel,
                            data1: note.pitch,
                            data2: 0,
                            target_frequency_microhertz: None,
                            tuning_error_microcents: None,
                        });
                    }
                }
            }
            for lane in project.drum_role_lanes.iter().filter(|lane| {
                lane.enabled && lane.track_id == track.id && lane.pattern_id == pattern.id
            }) {
                let (_, notes) = resolve_drum_role_cycle_notes(
                    project.root_seed,
                    lane,
                    pattern.length,
                    u64::try_from(cycle).map_err(|_| TimeError::Overflow)?,
                )?;
                for note in notes {
                    let note_on = cycle_start.checked_add(note.start)?;
                    let note_off = note_on.checked_add(note.duration)?;
                    let channel = track.route.channel_override.unwrap_or(note.channel);
                    if note_on >= start && note_on < end {
                        output.push(RenderedEvent {
                            time: note_on,
                            timing_offset_micros: track.route.latency_micros,
                            track_index,
                            source_event: note.id,
                            voice_id: note.id.0,
                            kind: MessageKind::NoteOn,
                            channel,
                            data1: note.pitch,
                            data2: note.velocity,
                            target_frequency_microhertz: None,
                            tuning_error_microcents: None,
                        });
                    }
                    if note_off >= start && note_off < end {
                        output.push(RenderedEvent {
                            time: note_off,
                            timing_offset_micros: track.route.latency_micros,
                            track_index,
                            source_event: note.id,
                            voice_id: note.id.0,
                            kind: MessageKind::NoteOff,
                            channel,
                            data1: note.pitch,
                            data2: 0,
                            target_frequency_microhertz: None,
                            tuning_error_microcents: None,
                        });
                    }
                }
            }
            cycle = cycle.checked_add(1).ok_or(TimeError::Overflow)?;
        }
    }
    output.sort_by_key(|event| {
        (
            event.time,
            event.timing_offset_micros,
            event.kind,
            event.track_index,
            event.channel,
            event.data1,
            event.data2,
            event.source_event,
            event.voice_id,
        )
    });
    Ok(output)
}

fn render_raw(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<Vec<RenderedEvent>, EngineError> {
    let replay_start = if project
        .cross_track_relationships
        .iter()
        .any(|relationship| relationship.enabled)
        || project.harmony_lanes.iter().any(|lane| {
            lane.enabled && !matches!(lane.tension_feedback, HarmonyTensionFeedback::Disabled)
        }) {
        MusicalTime::ZERO
    } else {
        start
    };
    let independent = render_raw_independent(project, replay_start, end)?;
    if replay_start == start && project.cross_track_relationships.is_empty() {
        return Ok(independent);
    }
    let (mut related, _) =
        apply_cross_track_relationships(project, independent, replay_start, end)?;
    related.retain(|event| event.time >= start && event.time < end);
    Ok(related)
}

/// Evaluates cross-track rules over an exact range and returns their bounded decision traces.
pub fn evaluate_cross_track_relationships(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<Vec<crate::RelationshipDiagnostic>, EngineError> {
    if end <= start {
        return Err(EngineError::Relationship(
            "relationship analysis range must be positive".into(),
        ));
    }
    let independent = render_raw_independent(project, MusicalTime::ZERO, end)?;
    let (_, diagnostics) =
        apply_cross_track_relationships(project, independent, MusicalTime::ZERO, end)?;
    Ok(diagnostics)
}
pub fn render_with_tuning_state(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
    state: &mut TuningRenderState,
) -> Result<Vec<RenderedEvent>, EngineError> {
    let raw = render_raw(project, start, end)?;
    apply_tuning(project, raw, state)
}

/// Renders the validated pre-tuning event stream for deterministic musical analysis.
///
/// This intentionally excludes pitch-bend messages synthesized by the tuning output layer so
/// analytical controller features describe authored or generated control data only.
pub fn render_untuned(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<Vec<RenderedEvent>, EngineError> {
    render_raw(project, start, end)
}
pub fn render(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<Vec<RenderedEvent>, EngineError> {
    let mut state = TuningRenderState::default();
    if start > MusicalTime::ZERO {
        let warmup = render_raw(project, MusicalTime::ZERO, start)?;
        let _ = apply_tuning(project, warmup, &mut state)?;
    }
    render_with_tuning_state(project, start, end, &mut state)
}
fn close_active_notes(project: &Project, output: &mut Vec<RenderedEvent>, at: MusicalTime) {
    let mut active = BTreeMap::<(usize, EventId, u64, u8, u8), usize>::new();
    for event in output.iter() {
        let key = (
            event.track_index,
            event.source_event,
            event.voice_id,
            event.channel,
            event.data1,
        );
        match event.kind {
            MessageKind::NoteOn if event.data2 > 0 => {
                *active.entry(key).or_default() += 1;
            }
            MessageKind::NoteOff | MessageKind::NoteOn => {
                if let Some(count) = active.get_mut(&key) {
                    *count = count.saturating_sub(1);
                }
            }
            MessageKind::PolyPressure
            | MessageKind::ControlChange
            | MessageKind::ProgramChange
            | MessageKind::ChannelPressure
            | MessageKind::PitchBend => {}
        }
    }
    for ((track_index, source_event, voice_id, channel, pitch), count) in active {
        for _ in 0..count {
            output.push(RenderedEvent {
                time: at,
                timing_offset_micros: 0,
                track_index,
                source_event,
                voice_id,
                kind: MessageKind::NoteOff,
                channel,
                data1: pitch,
                data2: 0,
                target_frequency_microhertz: None,
                tuning_error_microcents: None,
            });
            if project.tracks.get(track_index).is_some_and(|track| {
                !matches!(
                    track.route.tuning_output,
                    liminal_core::TuningOutputMode::TwelveTet
                )
            }) {
                output.push(RenderedEvent {
                    time: at,
                    timing_offset_micros: 0,
                    track_index,
                    source_event,
                    voice_id,
                    kind: MessageKind::PitchBend,
                    channel,
                    data1: 0,
                    data2: 64,
                    target_frequency_microhertz: None,
                    tuning_error_microcents: None,
                });
            }
        }
    }
}

fn remove_orphan_note_offs(events: &mut Vec<RenderedEvent>) {
    let mut active = BTreeMap::<(usize, EventId, u64, u8, u8), usize>::new();
    events.retain(|event| {
        let key = (
            event.track_index,
            event.source_event,
            event.voice_id,
            event.channel,
            event.data1,
        );
        match event.kind {
            MessageKind::NoteOn if event.data2 > 0 => {
                *active.entry(key).or_default() += 1;
                true
            }
            MessageKind::NoteOff | MessageKind::NoteOn => {
                let Some(count) = active.get_mut(&key) else {
                    return false;
                };
                if *count == 0 {
                    return false;
                }
                *count -= 1;
                true
            }
            MessageKind::PolyPressure
            | MessageKind::ControlChange
            | MessageKind::ProgramChange
            | MessageKind::ChannelPressure
            | MessageKind::PitchBend => true,
        }
    });
}
pub fn render_take(
    project: &Project,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<Vec<RenderedEvent>, EngineError> {
    project.validate()?;
    let mut replay = project.clone();
    let mut performance = if replay.performance_replay_enabled {
        replay.restore_performance_origin()?;
        replay.performance.clone()
    } else {
        Vec::new()
    };
    performance.sort_by_key(|event| event.time);

    let mut cursor = start;
    let mut index = 0;
    while let Some(event) = performance.get(index) {
        if event.time > start {
            break;
        }
        replay.apply_performance_action_at(&event.action, event.time)?;
        index += 1;
    }

    let mut output = Vec::new();
    let mut tuning_state = TuningRenderState::default();
    if start > MusicalTime::ZERO {
        let warmup = render_raw(&replay, MusicalTime::ZERO, start)?;
        let _ = apply_tuning(&replay, warmup, &mut tuning_state)?;
    }
    while let Some(event) = performance.get(index) {
        if event.time >= end {
            break;
        }
        if cursor < event.time {
            output.extend(render_with_tuning_state(
                &replay,
                cursor,
                event.time,
                &mut tuning_state,
            )?);
            cursor = event.time;
        }
        let action_time = event.time;
        let group_start = index;
        while performance
            .get(index)
            .is_some_and(|candidate| candidate.time == action_time)
        {
            index += 1;
        }
        if performance[group_start..index].iter().any(|event| {
            matches!(
                event.action,
                PerformanceAction::SceneLaunch { .. }
                    | PerformanceAction::TrackMute { muted: true, .. }
            )
        }) {
            close_active_notes(&replay, &mut output, action_time);
            tuning_state.clear();
        }
        for event in &performance[group_start..index] {
            replay.apply_performance_action_at(&event.action, event.time)?;
        }
    }
    if cursor < end {
        output.extend(render_with_tuning_state(
            &replay,
            cursor,
            end,
            &mut tuning_state,
        )?);
    }
    close_active_notes(&replay, &mut output, end);
    output.sort_by_key(|event| {
        (
            event.time,
            event.timing_offset_micros,
            event.kind,
            event.track_index,
            event.channel,
            event.data1,
            event.data2,
            event.source_event,
            event.voice_id,
        )
    });
    remove_orphan_note_offs(&mut output);
    Ok(output)
}

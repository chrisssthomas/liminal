use std::collections::{BTreeMap, BTreeSet};

use liminal_core::{
    CrossTrackRelationship, CrossTrackRelationshipKind, EventId, Project, TrackId, derive_seed,
};
use liminal_time::MusicalTime;
use serde::{Deserialize, Serialize};

use crate::{EngineError, MessageKind, RenderedEvent};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipDecision {
    pub action: String,
    pub source_event: Option<String>,
    pub target_event: Option<String>,
    pub original_time: Option<MusicalTime>,
    pub resolved_time: Option<MusicalTime>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipDiagnostic {
    pub relationship_id: u64,
    pub name: String,
    pub kind: String,
    pub source_track_ids: Vec<u64>,
    pub target_track_id: u64,
    pub source_attacks: u32,
    pub target_attacks_before: u32,
    pub target_attacks_after: u32,
    pub aligned: u32,
    pub removed: u32,
    pub generated: u32,
    pub decisions: Vec<RelationshipDecision>,
}

fn kind_name(kind: &CrossTrackRelationshipKind) -> &'static str {
    match kind {
        CrossTrackRelationshipKind::AlignAttacks { .. } => "align_attacks",
        CrossTrackRelationshipKind::FillGaps { .. } => "fill_gaps",
        CrossTrackRelationshipKind::AvoidAttacks { .. } => "avoid_attacks",
        CrossTrackRelationshipKind::Answer { .. } => "answer",
        CrossTrackRelationshipKind::DensityControl { .. } => "density_control",
        CrossTrackRelationshipKind::NearMissGhosts { .. } => "near_miss_ghosts",
    }
}

fn track_index(project: &Project, id: TrackId) -> Result<usize, EngineError> {
    project
        .tracks
        .iter()
        .position(|track| track.id == id)
        .ok_or_else(|| EngineError::Relationship("relationship track is missing".into()))
}

fn distance(left: MusicalTime, right: MusicalTime) -> Result<MusicalTime, EngineError> {
    if left >= right {
        Ok(left.checked_sub(right)?)
    } else {
        Ok(right.checked_sub(left)?)
    }
}

fn pitch_allowed(pitch: u8, pitches: &[u8]) -> bool {
    pitches.is_empty() || pitches.binary_search(&pitch).is_ok()
}

fn selected(
    project_seed: u64,
    relationship: &CrossTrackRelationship,
    event: &RenderedEvent,
    probability_milli: u16,
) -> bool {
    if probability_milli >= 1_000 {
        return true;
    }
    derive_seed(
        project_seed,
        &[
            b"cross-track-choice",
            &relationship.id.0.to_le_bytes(),
            &relationship.seed_offset.to_le_bytes(),
            &event.source_event.0.to_le_bytes(),
            &event.time.numerator().to_le_bytes(),
            &event.time.denominator().to_le_bytes(),
        ],
    ) % 1_000
        < u64::from(probability_milli)
}

fn relationship_order(project: &Project) -> Vec<&CrossTrackRelationship> {
    let mut ranks = project
        .tracks
        .iter()
        .map(|track| (track.id.0, 0_u16))
        .collect::<BTreeMap<_, _>>();
    for _ in 0..project.tracks.len() {
        for relationship in project
            .cross_track_relationships
            .iter()
            .filter(|item| item.enabled)
        {
            let source_rank = relationship
                .source_track_ids
                .iter()
                .filter_map(|source| ranks.get(&source.0))
                .copied()
                .max()
                .unwrap_or(0);
            let target = ranks.entry(relationship.target_track_id.0).or_default();
            *target = (*target).max(source_rank.saturating_add(1));
        }
    }
    let mut relationships = project
        .cross_track_relationships
        .iter()
        .filter(|item| item.enabled)
        .collect::<Vec<_>>();
    relationships.sort_by_key(|relationship| {
        (
            ranks
                .get(&relationship.target_track_id.0)
                .copied()
                .unwrap_or(0),
            relationship.id.0,
        )
    });
    relationships
}

fn note_attacks(
    events: &[RenderedEvent],
    tracks: &BTreeSet<usize>,
    pitches: &[u8],
) -> Vec<RenderedEvent> {
    events
        .iter()
        .filter(|event| {
            tracks.contains(&event.track_index)
                && event.kind == MessageKind::NoteOn
                && event.data2 > 0
                && pitch_allowed(event.data1, pitches)
        })
        .cloned()
        .collect()
}

fn target_attack_count(events: &[RenderedEvent], target: usize) -> u32 {
    u32::try_from(
        events
            .iter()
            .filter(|event| {
                event.track_index == target && event.kind == MessageKind::NoteOn && event.data2 > 0
            })
            .count(),
    )
    .unwrap_or(u32::MAX)
}

fn event_id(
    project_seed: u64,
    relationship: &CrossTrackRelationship,
    source: &RenderedEvent,
    copy: u16,
) -> EventId {
    EventId(derive_seed(
        project_seed,
        &[
            b"cross-track-event",
            &relationship.id.0.to_le_bytes(),
            &source.source_event.0.to_le_bytes(),
            &source.time.numerator().to_le_bytes(),
            &source.time.denominator().to_le_bytes(),
            &copy.to_le_bytes(),
        ],
    ))
}

fn push_decision(diagnostic: &mut RelationshipDiagnostic, decision: RelationshipDecision) {
    if diagnostic.decisions.len() < 256 {
        diagnostic.decisions.push(decision);
    }
}

pub(crate) fn apply_cross_track_relationships(
    project: &Project,
    mut events: Vec<RenderedEvent>,
    start: MusicalTime,
    end: MusicalTime,
) -> Result<(Vec<RenderedEvent>, Vec<RelationshipDiagnostic>), EngineError> {
    let mut diagnostics = Vec::new();
    for relationship in relationship_order(project) {
        let target = track_index(project, relationship.target_track_id)?;
        let source_indices = relationship
            .source_track_ids
            .iter()
            .map(|id| track_index(project, *id))
            .collect::<Result<BTreeSet<_>, _>>()?;
        let pitches: &[u8] = match &relationship.kind {
            CrossTrackRelationshipKind::AlignAttacks { source_pitches, .. }
            | CrossTrackRelationshipKind::FillGaps { source_pitches, .. }
            | CrossTrackRelationshipKind::AvoidAttacks { source_pitches, .. }
            | CrossTrackRelationshipKind::Answer { source_pitches, .. }
            | CrossTrackRelationshipKind::NearMissGhosts { source_pitches, .. } => source_pitches,
            CrossTrackRelationshipKind::DensityControl { .. } => &[],
        };
        let sources = note_attacks(&events, &source_indices, pitches);
        let before = target_attack_count(&events, target);
        let mut diagnostic = RelationshipDiagnostic {
            relationship_id: relationship.id.0,
            name: relationship.name.clone(),
            kind: kind_name(&relationship.kind).into(),
            source_track_ids: relationship
                .source_track_ids
                .iter()
                .map(|id| id.0)
                .collect(),
            target_track_id: relationship.target_track_id.0,
            source_attacks: u32::try_from(sources.len()).unwrap_or(u32::MAX),
            target_attacks_before: before,
            target_attacks_after: before,
            aligned: 0,
            removed: 0,
            generated: 0,
            decisions: Vec::new(),
        };
        match &relationship.kind {
            CrossTrackRelationshipKind::AlignAttacks {
                maximum_distance,
                probability_milli,
                ..
            } => {
                let targets = events
                    .iter()
                    .enumerate()
                    .filter(|(_, event)| {
                        event.track_index == target
                            && event.kind == MessageKind::NoteOn
                            && event.data2 > 0
                    })
                    .map(|(index, event)| (index, event.clone()))
                    .collect::<Vec<_>>();
                for (on_index, target_event) in targets {
                    if !selected(
                        project.root_seed,
                        relationship,
                        &target_event,
                        *probability_milli,
                    ) {
                        continue;
                    }
                    let nearest = sources
                        .iter()
                        .filter_map(|source| {
                            distance(source.time, target_event.time)
                                .ok()
                                .map(|gap| (gap, source))
                        })
                        .filter(|(gap, _)| *gap <= *maximum_distance)
                        .min_by_key(|(gap, source)| (*gap, source.time, source.source_event));
                    let Some((_, source)) = nearest else { continue };
                    let delta = source.time.checked_sub(target_event.time)?;
                    events[on_index].time = source.time;
                    if let Some(off) = events.iter_mut().find(|event| {
                        event.track_index == target
                            && event.voice_id == target_event.voice_id
                            && event.kind == MessageKind::NoteOff
                    }) {
                        off.time = off.time.checked_add(delta)?;
                    }
                    diagnostic.aligned = diagnostic.aligned.saturating_add(1);
                    push_decision(
                        &mut diagnostic,
                        RelationshipDecision {
                            action: "aligned".into(),
                            source_event: Some(source.source_event.0.to_string()),
                            target_event: Some(target_event.source_event.0.to_string()),
                            original_time: Some(target_event.time),
                            resolved_time: Some(source.time),
                            detail: "target attack aligned to nearest eligible source attack"
                                .into(),
                        },
                    );
                }
            }
            CrossTrackRelationshipKind::FillGaps { clearance, .. }
            | CrossTrackRelationshipKind::AvoidAttacks { clearance, .. } => {
                let remove = events
                    .iter()
                    .filter(|event| {
                        event.track_index == target
                            && event.kind == MessageKind::NoteOn
                            && event.data2 > 0
                    })
                    .filter(|event| {
                        sources.iter().any(|source| {
                            distance(source.time, event.time).is_ok_and(|gap| gap <= *clearance)
                        })
                    })
                    .map(|event| event.voice_id)
                    .collect::<BTreeSet<_>>();
                diagnostic.removed = u32::try_from(remove.len()).unwrap_or(u32::MAX);
                for voice in &remove {
                    if let Some(event) = events
                        .iter()
                        .find(|event| event.voice_id == *voice && event.kind == MessageKind::NoteOn)
                    {
                        push_decision(
                            &mut diagnostic,
                            RelationshipDecision {
                                action: if matches!(
                                    relationship.kind,
                                    CrossTrackRelationshipKind::FillGaps { .. }
                                ) {
                                    "kept_in_gap"
                                } else {
                                    "avoided_collision"
                                }
                                .into(),
                                source_event: None,
                                target_event: Some(event.source_event.0.to_string()),
                                original_time: Some(event.time),
                                resolved_time: None,
                                detail: "target note pair removed inside source clearance window"
                                    .into(),
                            },
                        );
                    }
                }
                events.retain(|event| !remove.contains(&event.voice_id));
            }
            CrossTrackRelationshipKind::Answer {
                delay,
                transpose,
                probability_milli,
                maximum_answers,
                channel,
                ..
            } => {
                for (copy, source) in sources
                    .iter()
                    .filter(|source| {
                        selected(project.root_seed, relationship, source, *probability_milli)
                    })
                    .take(usize::from(*maximum_answers))
                    .enumerate()
                {
                    let Ok(pitch) = u8::try_from(i16::from(source.data1) + i16::from(*transpose))
                    else {
                        continue;
                    };
                    if pitch > 127 {
                        continue;
                    }
                    let answer_time = source.time.checked_add(*delay)?;
                    if answer_time < start || answer_time >= end {
                        continue;
                    }
                    let source_off = events.iter().find(|event| {
                        event.voice_id == source.voice_id && event.kind == MessageKind::NoteOff
                    });
                    let duration = source_off.map_or(MusicalTime::new(1, 4)?, |off| {
                        off.time
                            .checked_sub(source.time)
                            .unwrap_or(MusicalTime::ZERO)
                    });
                    if duration <= MusicalTime::ZERO {
                        continue;
                    }
                    let id = event_id(
                        project.root_seed,
                        relationship,
                        source,
                        u16::try_from(copy).unwrap_or(u16::MAX),
                    );
                    let resolved_channel = project.tracks[target]
                        .route
                        .channel_override
                        .unwrap_or(*channel);
                    let timing = project.tracks[target].route.latency_micros;
                    events.push(RenderedEvent {
                        time: answer_time,
                        timing_offset_micros: timing,
                        track_index: target,
                        source_event: id,
                        voice_id: id.0,
                        kind: MessageKind::NoteOn,
                        channel: resolved_channel,
                        data1: pitch,
                        data2: source.data2,
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    });
                    events.push(RenderedEvent {
                        time: answer_time.checked_add(duration)?,
                        timing_offset_micros: timing,
                        track_index: target,
                        source_event: id,
                        voice_id: id.0,
                        kind: MessageKind::NoteOff,
                        channel: resolved_channel,
                        data1: pitch,
                        data2: 0,
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    });
                    diagnostic.generated = diagnostic.generated.saturating_add(1);
                    push_decision(
                        &mut diagnostic,
                        RelationshipDecision {
                            action: "answered".into(),
                            source_event: Some(source.source_event.0.to_string()),
                            target_event: Some(id.0.to_string()),
                            original_time: Some(source.time),
                            resolved_time: Some(answer_time),
                            detail: format!("generated transposed answer at MIDI {pitch}"),
                        },
                    );
                }
            }
            CrossTrackRelationshipKind::DensityControl {
                controller,
                minimum,
                maximum,
                reference_attacks,
                sample_step,
                channel,
            } => {
                let mut sample = start;
                let mut copy = 0_u16;
                while sample < end {
                    let sample_end = sample.checked_add(*sample_step)?;
                    let count = sources
                        .iter()
                        .filter(|source| source.time >= sample && source.time < sample_end)
                        .count();
                    let span = u32::from(*maximum - *minimum);
                    let value = minimum.saturating_add(
                        u8::try_from(
                            (u32::try_from(count).unwrap_or(u32::MAX) * span
                                / u32::from(*reference_attacks))
                            .min(span),
                        )
                        .unwrap_or(0),
                    );
                    let synthetic = RenderedEvent {
                        time: sample,
                        timing_offset_micros: project.tracks[target].route.latency_micros,
                        track_index: target,
                        source_event: EventId(0),
                        voice_id: 0,
                        kind: MessageKind::ControlChange,
                        channel: project.tracks[target]
                            .route
                            .channel_override
                            .unwrap_or(*channel),
                        data1: *controller,
                        data2: value,
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    };
                    let id = event_id(project.root_seed, relationship, &synthetic, copy);
                    events.push(RenderedEvent {
                        source_event: id,
                        voice_id: id.0,
                        ..synthetic
                    });
                    copy = copy.saturating_add(1);
                    diagnostic.generated = diagnostic.generated.saturating_add(1);
                    sample = sample_end;
                }
            }
            CrossTrackRelationshipKind::NearMissGhosts {
                offset,
                pitch,
                velocity,
                duration,
                probability_milli,
                channel,
                ..
            } => {
                for (copy, source) in sources
                    .iter()
                    .filter(|source| {
                        selected(project.root_seed, relationship, source, *probability_milli)
                    })
                    .enumerate()
                {
                    let ghost_time = source.time.checked_add(*offset)?;
                    if ghost_time < start || ghost_time >= end {
                        continue;
                    }
                    let id = event_id(
                        project.root_seed,
                        relationship,
                        source,
                        u16::try_from(copy).unwrap_or(u16::MAX),
                    );
                    let resolved_channel = project.tracks[target]
                        .route
                        .channel_override
                        .unwrap_or(*channel);
                    let timing = project.tracks[target].route.latency_micros;
                    events.push(RenderedEvent {
                        time: ghost_time,
                        timing_offset_micros: timing,
                        track_index: target,
                        source_event: id,
                        voice_id: id.0,
                        kind: MessageKind::NoteOn,
                        channel: resolved_channel,
                        data1: *pitch,
                        data2: *velocity,
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    });
                    events.push(RenderedEvent {
                        time: ghost_time.checked_add(*duration)?,
                        timing_offset_micros: timing,
                        track_index: target,
                        source_event: id,
                        voice_id: id.0,
                        kind: MessageKind::NoteOff,
                        channel: resolved_channel,
                        data1: *pitch,
                        data2: 0,
                        target_frequency_microhertz: None,
                        tuning_error_microcents: None,
                    });
                    diagnostic.generated = diagnostic.generated.saturating_add(1);
                    push_decision(
                        &mut diagnostic,
                        RelationshipDecision {
                            action: "near_miss_ghost".into(),
                            source_event: Some(source.source_event.0.to_string()),
                            target_event: Some(id.0.to_string()),
                            original_time: Some(source.time),
                            resolved_time: Some(ghost_time),
                            detail: "generated ghost at configured source-relative offset".into(),
                        },
                    );
                }
            }
        }
        diagnostic.target_attacks_after = target_attack_count(&events, target);
        diagnostics.push(diagnostic);
    }
    events.retain(|event| event.time >= start && event.time < end);
    events.sort_by_key(|event| {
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
    Ok((events, diagnostics))
}

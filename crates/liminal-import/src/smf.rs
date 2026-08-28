use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use liminal_core::{
    ChannelPressureEvent, ControlChangeEvent, Event, EventId, LinkSettings, MidiClockSlaveSettings,
    MidiRoute, NoteEvent, PROJECT_SCHEMA_VERSION, Pattern, PatternId, PitchBendEvent,
    PolyPressureEvent, ProgramChangeEvent, Project, Provenance, Scene, SceneId, SceneSlot, Track,
    TrackId, ValidationError,
};
use liminal_time::{MusicalTime, TimeError};
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    Type0,
    Type1,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportReport {
    pub project: Project,
    pub source_format: SourceFormat,
    pub source_ppqn: u16,
    pub imported_track_count: usize,
    pub imported_event_count: usize,
    pub ignored_event_count: usize,
    pub unmatched_note_off_count: usize,
    pub closed_dangling_note_count: usize,
    pub ignored_tempo_change_count: usize,
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("MIDI import I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid Standard MIDI File: {0}")]
    Parse(String),
    #[error("SMPTE/timecode MIDI files are not supported; convert the file to PPQN timing first")]
    TimecodeTiming,
    #[error("Type 2 sequential MIDI files contain separate songs and are not supported")]
    SequentialFormat,
    #[error("MIDI file contains no supported channel events")]
    NoMusicalEvents,
    #[error("MIDI tick position exceeds LIMINAL's rational-time range")]
    TickOverflow,
    #[error(transparent)]
    Time(#[from] TimeError),
    #[error("imported project is invalid: {0}")]
    Validation(#[from] ValidationError),
}

#[derive(Debug, Clone, Copy)]
struct PendingNote {
    start_tick: u64,
    velocity: u8,
    order: u64,
}

#[derive(Debug, Clone)]
struct RawEvent {
    tick: u64,
    order: u64,
    kind: RawEventKind,
}

#[derive(Debug, Clone)]
enum RawEventKind {
    Note {
        duration_ticks: u64,
        pitch: u8,
        velocity: u8,
        release_velocity: u8,
        channel: u8,
    },
    ControlChange {
        controller: u8,
        value: u8,
        channel: u8,
    },
    PitchBend {
        value: u16,
        channel: u8,
    },
    ChannelPressure {
        pressure: u8,
        channel: u8,
    },
    PolyPressure {
        pitch: u8,
        pressure: u8,
        channel: u8,
    },
    ProgramChange {
        program: u8,
        channel: u8,
    },
}

#[derive(Debug)]
struct ParsedTrack {
    name: String,
    events: Vec<RawEvent>,
    end_tick: u64,
    ignored_events: usize,
    unmatched_note_offs: usize,
    closed_dangling_notes: usize,
}

pub fn import_midi_file(path: &Path) -> Result<ImportReport, ImportError> {
    let bytes = std::fs::read(path)?;
    let name = path
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("Imported MIDI");
    import_midi_bytes(&bytes, name)
}

pub fn import_midi_bytes(bytes: &[u8], project_name: &str) -> Result<ImportReport, ImportError> {
    let smf = Smf::parse(bytes).map_err(|error| ImportError::Parse(error.to_string()))?;
    let source_format = match smf.header.format {
        Format::SingleTrack => SourceFormat::Type0,
        Format::Parallel => SourceFormat::Type1,
        Format::Sequential => return Err(ImportError::SequentialFormat),
    };
    let ppqn = match smf.header.timing {
        Timing::Metrical(ppqn) => ppqn.as_int(),
        Timing::Timecode(_, _) => return Err(ImportError::TimecodeTiming),
    };
    if ppqn == 0 {
        return Err(ImportError::Parse("PPQN cannot be zero".into()));
    }

    let mut tempo_events = Vec::new();
    let mut parsed_tracks = Vec::new();
    for (track_index, track) in smf.tracks.iter().enumerate() {
        let parsed = parse_track(track, track_index, &mut tempo_events)?;
        if !parsed.events.is_empty() {
            parsed_tracks.push(parsed);
        }
    }
    if parsed_tracks.is_empty() {
        return Err(ImportError::NoMusicalEvents);
    }

    tempo_events.sort_by_key(|(tick, track, order, _)| (*tick, *track, *order));
    let valid_tempos = tempo_events
        .iter()
        .filter(|(_, _, _, micros)| *micros > 0)
        .count();
    let tempo_micros = tempo_events
        .iter()
        .find_map(|(_, _, _, micros)| (*micros > 0).then_some(*micros))
        .unwrap_or(500_000);
    let ignored_tempo_change_count = tempo_events
        .len()
        .saturating_sub(usize::from(valid_tempos > 0));

    let root_seed = u64::from_le_bytes(
        blake3::hash(bytes).as_bytes()[..8]
            .try_into()
            .expect("eight-byte digest prefix"),
    );
    let mut next_event_id = 1_u64;
    let mut tracks = Vec::with_capacity(parsed_tracks.len());
    let mut imported_event_count = 0;
    let mut ignored_event_count = 0;
    let mut unmatched_note_off_count = 0;
    let mut closed_dangling_note_count = 0;
    let mut loop_end = MusicalTime::new(4, 1)?;

    for (index, parsed) in parsed_tracks.into_iter().enumerate() {
        let pattern_length_ticks = bar_ceil(parsed.end_tick.max(1), u64::from(ppqn))?;
        let pattern_length = ticks_to_time(pattern_length_ticks, ppqn)?;
        loop_end = loop_end.max(pattern_length);
        let mut events = Vec::with_capacity(parsed.events.len());
        for raw in parsed.events {
            let id = EventId(next_event_id);
            next_event_id = next_event_id
                .checked_add(1)
                .ok_or(ImportError::TickOverflow)?;
            events.push(convert_event(raw, id, ppqn)?);
        }
        imported_event_count += events.len();
        ignored_event_count += parsed.ignored_events;
        unmatched_note_off_count += parsed.unmatched_note_offs;
        closed_dangling_note_count += parsed.closed_dangling_notes;
        let track_id = TrackId(u64::try_from(index + 1).map_err(|_| ImportError::TickOverflow)?);
        let mut pattern = Pattern {
            id: PatternId(1),
            name: "Imported performance".into(),
            length: pattern_length,
            seed: root_seed.wrapping_add(track_id.0),
            events,
        };
        pattern.canonicalize();
        tracks.push(Track {
            id: track_id,
            name: parsed.name,
            muted: false,
            tuning_override: None,
            route: MidiRoute {
                destination: "mock".into(),
                channel_override: None,
                latency_micros: 0,
                tuning_output: liminal_core::TuningOutputMode::default(),
            },
            active_pattern: PatternId(1),
            patterns: vec![pattern],
        });
    }

    let scene = Scene {
        id: SceneId(1),
        name: "Imported arrangement".into(),
        evolution_policy: Default::default(),
        slots: tracks
            .iter()
            .map(|track| SceneSlot {
                track_id: track.id,
                pattern_id: track.active_pattern,
            })
            .collect(),
    };
    let project = Project {
        schema_version: PROJECT_SCHEMA_VERSION,
        name: normalized_project_name(project_name),
        root_seed,
        tempo_bpm: 60_000_000.0 / f64::from(tempo_micros),
        loop_start: MusicalTime::ZERO,
        loop_end,
        tuning: liminal_core::TuningDefinition::default(),
        tracks,
        scenes: vec![scene],
        active_scene: Some(SceneId(1)),
        performance: Vec::new(),
        performance_origin: None,
        performance_replay_enabled: false,
        procedural_lanes: Vec::new(),
        evolution_lanes: Vec::new(),
        harmony_lanes: Vec::new(),
        motif_lanes: Vec::new(),
        drum_role_lanes: Vec::new(),
        cross_track_relationships: Vec::new(),
        controller_mappings: Vec::new(),
        pattern_transforms: Vec::new(),
        reusable_transform_graphs: Vec::new(),
        send_midi_clock: false,
        midi_clock_destination: None,
        midi_clock_slave: MidiClockSlaveSettings::default(),
        link: LinkSettings::default(),
        tension: Default::default(),
    };
    project.validate()?;
    Ok(ImportReport {
        imported_track_count: project.tracks.len(),
        project,
        source_format,
        source_ppqn: ppqn,
        imported_event_count,
        ignored_event_count,
        unmatched_note_off_count,
        closed_dangling_note_count,
        ignored_tempo_change_count,
    })
}

fn parse_track(
    track: &[midly::TrackEvent<'_>],
    track_index: usize,
    tempo_events: &mut Vec<(u64, usize, u64, u32)>,
) -> Result<ParsedTrack, ImportError> {
    let mut absolute_tick = 0_u64;
    let mut order = 0_u64;
    let mut name = None;
    let mut events = Vec::new();
    let mut pending: BTreeMap<(u8, u8), VecDeque<PendingNote>> = BTreeMap::new();
    let mut ignored_events = 0;
    let mut unmatched_note_offs = 0;

    for event in track {
        absolute_tick = absolute_tick
            .checked_add(u64::from(event.delta.as_int()))
            .ok_or(ImportError::TickOverflow)?;
        order = order.checked_add(1).ok_or(ImportError::TickOverflow)?;
        match event.kind {
            TrackEventKind::Midi { channel, message } => {
                let channel = channel.as_int();
                match message {
                    MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                        pending
                            .entry((channel, key.as_int()))
                            .or_default()
                            .push_back(PendingNote {
                                start_tick: absolute_tick,
                                velocity: vel.as_int(),
                                order,
                            });
                    }
                    MidiMessage::NoteOn { key, vel } => close_note(
                        &mut pending,
                        &mut events,
                        &mut unmatched_note_offs,
                        absolute_tick,
                        channel,
                        key.as_int(),
                        vel.as_int(),
                    ),
                    MidiMessage::NoteOff { key, vel } => close_note(
                        &mut pending,
                        &mut events,
                        &mut unmatched_note_offs,
                        absolute_tick,
                        channel,
                        key.as_int(),
                        vel.as_int(),
                    ),
                    MidiMessage::Controller { controller, value } => events.push(RawEvent {
                        tick: absolute_tick,
                        order,
                        kind: RawEventKind::ControlChange {
                            controller: controller.as_int(),
                            value: value.as_int(),
                            channel,
                        },
                    }),
                    MidiMessage::PitchBend { bend } => events.push(RawEvent {
                        tick: absolute_tick,
                        order,
                        kind: RawEventKind::PitchBend {
                            value: bend.0.as_int(),
                            channel,
                        },
                    }),
                    MidiMessage::ChannelAftertouch { vel } => events.push(RawEvent {
                        tick: absolute_tick,
                        order,
                        kind: RawEventKind::ChannelPressure {
                            pressure: vel.as_int(),
                            channel,
                        },
                    }),
                    MidiMessage::Aftertouch { key, vel } => events.push(RawEvent {
                        tick: absolute_tick,
                        order,
                        kind: RawEventKind::PolyPressure {
                            pitch: key.as_int(),
                            pressure: vel.as_int(),
                            channel,
                        },
                    }),
                    MidiMessage::ProgramChange { program } => events.push(RawEvent {
                        tick: absolute_tick,
                        order,
                        kind: RawEventKind::ProgramChange {
                            program: program.as_int(),
                            channel,
                        },
                    }),
                }
            }
            TrackEventKind::Meta(MetaMessage::TrackName(bytes)) if name.is_none() => {
                let decoded = String::from_utf8_lossy(bytes).trim().to_owned();
                if !decoded.is_empty() {
                    name = Some(decoded);
                }
            }
            TrackEventKind::Meta(MetaMessage::Tempo(micros)) => {
                tempo_events.push((absolute_tick, track_index, order, micros.as_int()));
            }
            TrackEventKind::Meta(_) => {}
            TrackEventKind::SysEx(_) | TrackEventKind::Escape(_) => ignored_events += 1,
        }
    }

    let mut closed_dangling_notes = 0;
    for ((channel, pitch), queue) in pending {
        for note in queue {
            closed_dangling_notes += 1;
            let end_tick = absolute_tick.max(note.start_tick.saturating_add(1));
            events.push(RawEvent {
                tick: note.start_tick,
                order: note.order,
                kind: RawEventKind::Note {
                    duration_ticks: end_tick - note.start_tick,
                    pitch,
                    velocity: note.velocity,
                    release_velocity: 0,
                    channel,
                },
            });
        }
    }
    events.sort_by_key(|event| (event.tick, event.order));
    let event_end_tick = events
        .iter()
        .map(|event| match event.kind {
            RawEventKind::Note { duration_ticks, .. } => event.tick.saturating_add(duration_ticks),
            _ => event.tick.saturating_add(1),
        })
        .max()
        .unwrap_or(absolute_tick);
    Ok(ParsedTrack {
        name: name.unwrap_or_else(|| format!("MIDI Track {}", track_index + 1)),
        events,
        end_tick: absolute_tick.max(event_end_tick),
        ignored_events,
        unmatched_note_offs,
        closed_dangling_notes,
    })
}

fn close_note(
    pending: &mut BTreeMap<(u8, u8), VecDeque<PendingNote>>,
    events: &mut Vec<RawEvent>,
    unmatched_note_offs: &mut usize,
    end_tick: u64,
    channel: u8,
    pitch: u8,
    release_velocity: u8,
) {
    let Some(queue) = pending.get_mut(&(channel, pitch)) else {
        *unmatched_note_offs += 1;
        return;
    };
    let Some(note) = queue.pop_front() else {
        *unmatched_note_offs += 1;
        return;
    };
    let duration_ticks = end_tick.saturating_sub(note.start_tick).max(1);
    events.push(RawEvent {
        tick: note.start_tick,
        order: note.order,
        kind: RawEventKind::Note {
            duration_ticks,
            pitch,
            velocity: note.velocity,
            release_velocity,
            channel,
        },
    });
}

fn convert_event(raw: RawEvent, id: EventId, ppqn: u16) -> Result<Event, ImportError> {
    let start = ticks_to_time(raw.tick, ppqn)?;
    let provenance = Provenance::Imported;
    Ok(match raw.kind {
        RawEventKind::Note {
            duration_ticks,
            pitch,
            velocity,
            release_velocity,
            channel,
        } => Event::Note(NoteEvent {
            id,
            start,
            duration: ticks_to_time(duration_ticks, ppqn)?,
            pitch,
            velocity,
            release_velocity: Some(release_velocity),
            channel,
            timing_offset_micros: 0,
            provenance,
        }),
        RawEventKind::ControlChange {
            controller,
            value,
            channel,
        } => Event::ControlChange(ControlChangeEvent {
            id,
            start,
            controller,
            value,
            channel,
            timing_offset_micros: 0,
            provenance,
        }),
        RawEventKind::PitchBend { value, channel } => Event::PitchBend(PitchBendEvent {
            id,
            start,
            value,
            channel,
            timing_offset_micros: 0,
            provenance,
        }),
        RawEventKind::ChannelPressure { pressure, channel } => {
            Event::ChannelPressure(ChannelPressureEvent {
                id,
                start,
                pressure,
                channel,
                timing_offset_micros: 0,
                provenance,
            })
        }
        RawEventKind::PolyPressure {
            pitch,
            pressure,
            channel,
        } => Event::PolyPressure(PolyPressureEvent {
            id,
            start,
            pitch,
            pressure,
            channel,
            timing_offset_micros: 0,
            provenance,
        }),
        RawEventKind::ProgramChange { program, channel } => {
            Event::ProgramChange(ProgramChangeEvent {
                id,
                start,
                program,
                channel,
                timing_offset_micros: 0,
                provenance,
            })
        }
    })
}

fn ticks_to_time(ticks: u64, ppqn: u16) -> Result<MusicalTime, ImportError> {
    Ok(MusicalTime::new(
        i64::try_from(ticks).map_err(|_| ImportError::TickOverflow)?,
        u32::from(ppqn),
    )?)
}

fn bar_ceil(ticks: u64, ppqn: u64) -> Result<u64, ImportError> {
    let bar = ppqn.checked_mul(4).ok_or(ImportError::TickOverflow)?;
    ticks
        .checked_add(bar - 1)
        .map(|value| value / bar * bar)
        .ok_or(ImportError::TickOverflow)
}

fn normalized_project_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "Imported MIDI".into()
    } else {
        trimmed.to_owned()
    }
}

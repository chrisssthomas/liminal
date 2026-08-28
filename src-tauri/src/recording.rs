use std::collections::BTreeMap;

use super::*;

const RECORDING_PPQN: u64 = 960;

#[derive(Debug, Clone, Copy)]
pub(super) struct RecordedInputNote {
    pub(super) start_micros: u64,
    pub(super) duration_micros: u64,
    pub(super) pitch: u8,
    pub(super) velocity: u8,
    pub(super) channel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RecordedExpressionData {
    ControlChange { controller: u8, value: u8 },
    PitchBend { value: u16 },
    ChannelPressure { pressure: u8 },
    PolyPressure { pitch: u8, pressure: u8 },
    ProgramChange { program: u8 },
}

#[derive(Debug, Clone, Copy)]
pub(super) struct RecordedInputExpression {
    pub(super) start_micros: u64,
    pub(super) channel: u8,
    pub(super) data: RecordedExpressionData,
}

pub(super) struct RecordingCapture {
    pub(super) track_id: TrackId,
    origin_micros: Option<u64>,
    last_micros: u64,
    active: BTreeMap<(u8, u8), (u64, u8)>,
    pub(super) notes: Vec<RecordedInputNote>,
    pub(super) expressions: Vec<RecordedInputExpression>,
}

impl RecordingCapture {
    pub(super) fn new(track_id: TrackId) -> Self {
        Self {
            track_id,
            origin_micros: None,
            last_micros: 0,
            active: BTreeMap::new(),
            notes: Vec::new(),
            expressions: Vec::new(),
        }
    }

    pub(super) fn consume(&mut self, event: &InputEvent) {
        let Some(&status) = event.bytes.first() else {
            return;
        };
        let message = status & 0xf0;
        let required_length = match message {
            0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 3,
            0xC0 | 0xD0 => 2,
            _ => return,
        };
        if event.bytes.len() < required_length {
            return;
        }

        let channel = status & 0x0f;
        let origin = *self.origin_micros.get_or_insert(event.timestamp_micros);
        let relative = event.timestamp_micros.saturating_sub(origin);
        self.last_micros = self.last_micros.max(relative);
        let data1 = event.bytes[1] & 0x7f;
        let data2 = event.bytes.get(2).copied().unwrap_or(0) & 0x7f;

        let expression = match message {
            0xA0 => Some(RecordedExpressionData::PolyPressure {
                pitch: data1,
                pressure: data2,
            }),
            0xB0 => Some(RecordedExpressionData::ControlChange {
                controller: data1,
                value: data2,
            }),
            0xC0 => Some(RecordedExpressionData::ProgramChange { program: data1 }),
            0xD0 => Some(RecordedExpressionData::ChannelPressure { pressure: data1 }),
            0xE0 => Some(RecordedExpressionData::PitchBend {
                value: u16::from(data1) | (u16::from(data2) << 7),
            }),
            _ => None,
        };
        if let Some(data) = expression {
            self.expressions.push(RecordedInputExpression {
                start_micros: relative,
                channel,
                data,
            });
            return;
        }

        let key = (channel, data1);
        if message == 0x90 && data2 > 0 {
            if let Some((start, previous_velocity)) = self.active.insert(key, (relative, data2)) {
                self.notes.push(RecordedInputNote {
                    start_micros: start,
                    duration_micros: relative.saturating_sub(start).max(1_000),
                    pitch: data1,
                    velocity: previous_velocity,
                    channel,
                });
            }
        } else if let Some((start, note_velocity)) = self.active.remove(&key) {
            self.notes.push(RecordedInputNote {
                start_micros: start,
                duration_micros: relative.saturating_sub(start).max(1_000),
                pitch: data1,
                velocity: note_velocity,
                channel,
            });
        }
    }

    pub(super) fn finish(mut self) -> Self {
        let end = self.last_micros.saturating_add(125_000);
        for ((channel, pitch), (start, velocity)) in std::mem::take(&mut self.active) {
            self.notes.push(RecordedInputNote {
                start_micros: start,
                duration_micros: end.saturating_sub(start).max(1_000),
                pitch,
                velocity,
                channel,
            });
        }
        self
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub(super) struct RecordingReport {
    pub(super) notes_recorded: usize,
    pub(super) expressions_recorded: usize,
}

fn micros_to_ticks(micros: u64, tempo_bpm: f64) -> u64 {
    (micros as f64 * tempo_bpm * RECORDING_PPQN as f64 / 60_000_000.0)
        .round()
        .clamp(0.0, u64::MAX as f64) as u64
}

fn musical_time_to_ticks(time: MusicalTime) -> u64 {
    let numerator = i128::from(time.numerator()) * i128::from(RECORDING_PPQN);
    let denominator = i128::from(time.denominator());
    u64::try_from((numerator + denominator / 2) / denominator).unwrap_or(0)
}

fn recorded_start(
    start_micros: u64,
    tempo_bpm: f64,
    pattern_ticks: u64,
) -> Result<MusicalTime, String> {
    let ticks = micros_to_ticks(start_micros, tempo_bpm) % pattern_ticks;
    MusicalTime::new(ticks as i64, RECORDING_PPQN as u32).map_err(|error| error.to_string())
}

pub(super) fn apply_recording(
    project: &mut Project,
    capture: RecordingCapture,
) -> Result<RecordingReport, String> {
    let mut next_id = project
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
    let tempo_bpm = project.tempo_bpm;
    let track = project
        .tracks
        .iter_mut()
        .find(|track| track.id == capture.track_id)
        .ok_or_else(|| format!("track {} does not exist", capture.track_id.0))?;
    let pattern = track
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == track.active_pattern)
        .ok_or_else(|| "active pattern does not exist".to_owned())?;
    let pattern_ticks = musical_time_to_ticks(pattern.length);
    if pattern_ticks == 0 {
        return Err("pattern is too short for recording resolution".into());
    }

    let note_count = capture.notes.len();
    let expression_count = capture.expressions.len();
    for recorded in capture.notes {
        let start = recorded_start(recorded.start_micros, tempo_bpm, pattern_ticks)?;
        let duration_ticks = micros_to_ticks(recorded.duration_micros, tempo_bpm).max(1);
        pattern.events.push(Event::Note(NoteEvent {
            id: EventId(next_id),
            start,
            duration: MusicalTime::new(duration_ticks as i64, RECORDING_PPQN as u32)
                .map_err(|error| error.to_string())?,
            pitch: recorded.pitch,
            velocity: recorded.velocity,
            release_velocity: None,
            channel: recorded.channel,
            timing_offset_micros: 0,
            provenance: Provenance::Recorded,
        }));
        next_id = next_id
            .checked_add(1)
            .ok_or_else(|| "event ID space is exhausted".to_owned())?;
    }
    for recorded in capture.expressions {
        let id = EventId(next_id);
        let start = recorded_start(recorded.start_micros, tempo_bpm, pattern_ticks)?;
        let provenance = Provenance::Recorded;
        let event = match recorded.data {
            RecordedExpressionData::ControlChange { controller, value } => {
                Event::ControlChange(ControlChangeEvent {
                    id,
                    start,
                    controller,
                    value,
                    channel: recorded.channel,
                    timing_offset_micros: 0,
                    provenance,
                })
            }
            RecordedExpressionData::PitchBend { value } => Event::PitchBend(PitchBendEvent {
                id,
                start,
                value,
                channel: recorded.channel,
                timing_offset_micros: 0,
                provenance,
            }),
            RecordedExpressionData::ChannelPressure { pressure } => {
                Event::ChannelPressure(ChannelPressureEvent {
                    id,
                    start,
                    pressure,
                    channel: recorded.channel,
                    timing_offset_micros: 0,
                    provenance,
                })
            }
            RecordedExpressionData::PolyPressure { pitch, pressure } => {
                Event::PolyPressure(PolyPressureEvent {
                    id,
                    start,
                    pitch,
                    pressure,
                    channel: recorded.channel,
                    timing_offset_micros: 0,
                    provenance,
                })
            }
            RecordedExpressionData::ProgramChange { program } => {
                Event::ProgramChange(ProgramChangeEvent {
                    id,
                    start,
                    program,
                    channel: recorded.channel,
                    timing_offset_micros: 0,
                    provenance,
                })
            }
        };
        pattern.events.push(event);
        next_id = next_id
            .checked_add(1)
            .ok_or_else(|| "event ID space is exhausted".to_owned())?;
    }
    pattern.canonicalize();
    Ok(RecordingReport {
        notes_recorded: note_count,
        expressions_recorded: expression_count,
    })
}

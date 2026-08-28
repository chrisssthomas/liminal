use std::collections::{BTreeMap, BTreeSet};

use liminal_core::{Project, TuningOutputMode};
use liminal_tuning::{ChannelAllocator, ResolvedPitch, resolve_pitch};

use crate::{EngineError, MessageKind, RenderedEvent};

#[derive(Debug, Clone)]
struct ResolvedVoice {
    channel: u8,
    pitch: u8,
    target_frequency_microhertz: u64,
    error_microcents: i64,
}

#[derive(Debug, Clone)]
struct TrackTuningState {
    mode: TuningOutputMode,
    fallback_channel: u8,
    allocator: Option<ChannelAllocator>,
    voices: BTreeMap<u64, ResolvedVoice>,
    skipped: BTreeSet<u64>,
}

impl TrackTuningState {
    fn new(mode: &TuningOutputMode, fallback_channel: u8) -> Result<Self, EngineError> {
        let allocator = if matches!(mode, TuningOutputMode::TwelveTet) {
            None
        } else {
            Some(
                ChannelAllocator::new(mode, fallback_channel)
                    .map_err(|error| EngineError::Tuning(error.to_string()))?,
            )
        };
        Ok(Self {
            mode: mode.clone(),
            fallback_channel,
            allocator,
            voices: BTreeMap::new(),
            skipped: BTreeSet::new(),
        })
    }

    fn allocate(&mut self, voice_id: u64, event_channel: u8) -> Result<u8, EngineError> {
        match &mut self.allocator {
            Some(allocator) => allocator
                .allocate(voice_id)
                .map_err(|error| EngineError::Tuning(error.to_string())),
            None => Ok(event_channel),
        }
    }

    fn release(&mut self, voice_id: u64) {
        if let Some(allocator) = &mut self.allocator {
            allocator.release(voice_id);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TuningRenderState {
    tracks: BTreeMap<usize, TrackTuningState>,
}

impl TuningRenderState {
    pub fn clear(&mut self) {
        self.tracks.clear();
    }

    pub fn clear_tracks(&mut self, track_indices: &[usize]) {
        for track_index in track_indices {
            self.tracks.remove(track_index);
        }
    }
}

pub(crate) fn apply_tuning(
    project: &Project,
    events: Vec<RenderedEvent>,
    state: &mut TuningRenderState,
) -> Result<Vec<RenderedEvent>, EngineError> {
    let mut output = Vec::with_capacity(events.len());
    for event in events {
        let Some(track) = project.tracks.get(event.track_index) else {
            return Err(EngineError::Tuning(format!(
                "rendered event references missing track {}",
                event.track_index
            )));
        };
        let mode = &track.route.tuning_output;
        let fallback_channel = track.route.channel_override.unwrap_or(event.channel);
        let tuning = track.tuning_override.as_ref().unwrap_or(&project.tuning);
        let track_state = match state.tracks.entry(event.track_index) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(TrackTuningState::new(mode, fallback_channel)?)
            }
        };
        if track_state.mode != *mode
            || (!matches!(mode, TuningOutputMode::TwelveTet)
                && track_state.fallback_channel != fallback_channel)
        {
            if !track_state.voices.is_empty() {
                return Err(EngineError::Tuning(
                    "cannot change tuning output mode while voices are active".into(),
                ));
            }
            *track_state = TrackTuningState::new(mode, fallback_channel)?;
        }

        match event.kind {
            MessageKind::NoteOn if event.data2 > 0 => {
                let Some(resolved) = resolve_pitch(event.data1, tuning, mode)
                    .map_err(|error| EngineError::Tuning(error.to_string()))?
                else {
                    track_state.skipped.insert(event.voice_id);
                    continue;
                };
                let channel = track_state.allocate(event.voice_id, fallback_channel)?;
                let voice = resolved_voice(channel, &resolved);
                if track_state
                    .voices
                    .insert(event.voice_id, voice.clone())
                    .is_some()
                {
                    track_state.release(event.voice_id);
                    return Err(EngineError::Tuning(format!(
                        "voice {} was started twice",
                        event.voice_id
                    )));
                }
                if !matches!(mode, TuningOutputMode::TwelveTet) {
                    output.push(pitch_bend_event(&event, channel, resolved.pitch_bend));
                }
                output.push(tuned_note_event(event, &voice));
            }
            MessageKind::NoteOff | MessageKind::NoteOn => {
                if track_state.skipped.remove(&event.voice_id) {
                    continue;
                }
                let Some(voice) = track_state.voices.remove(&event.voice_id) else {
                    continue;
                };
                output.push(tuned_note_event(event.clone(), &voice));
                track_state.release(event.voice_id);
                if !matches!(mode, TuningOutputMode::TwelveTet) {
                    output.push(pitch_bend_event(&event, voice.channel, 8_192));
                }
            }
            MessageKind::PitchBend
            | MessageKind::PolyPressure
            | MessageKind::ControlChange
            | MessageKind::ProgramChange
            | MessageKind::ChannelPressure => output.push(event),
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

fn resolved_voice(channel: u8, resolved: &ResolvedPitch) -> ResolvedVoice {
    ResolvedVoice {
        channel,
        pitch: resolved.midi_note,
        target_frequency_microhertz: resolved.target_frequency_microhertz,
        error_microcents: resolved.error_microcents,
    }
}

fn tuned_note_event(mut event: RenderedEvent, voice: &ResolvedVoice) -> RenderedEvent {
    event.channel = voice.channel;
    event.data1 = voice.pitch;
    event.target_frequency_microhertz = Some(voice.target_frequency_microhertz);
    event.tuning_error_microcents = Some(voice.error_microcents);
    event
}

fn pitch_bend_event(source: &RenderedEvent, channel: u8, bend: u16) -> RenderedEvent {
    RenderedEvent {
        time: source.time,
        timing_offset_micros: source.timing_offset_micros,
        track_index: source.track_index,
        source_event: source.source_event,
        voice_id: source.voice_id,
        kind: MessageKind::PitchBend,
        channel,
        data1: (bend & 0x7f) as u8,
        data2: (bend >> 7) as u8,
        target_frequency_microhertz: source.target_frequency_microhertz,
        tuning_error_microcents: source.tuning_error_microcents,
    }
}

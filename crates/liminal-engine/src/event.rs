use liminal_core::EventId;
use liminal_time::MusicalTime;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
pub enum MessageKind {
    NoteOff,
    PitchBend,
    NoteOn,
    PolyPressure,
    ControlChange,
    ProgramChange,
    ChannelPressure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderedEvent {
    pub time: MusicalTime,
    pub timing_offset_micros: i32,
    pub track_index: usize,
    pub source_event: EventId,
    pub voice_id: u64,
    pub kind: MessageKind,
    pub channel: u8,
    pub data1: u8,
    pub data2: u8,
    pub target_frequency_microhertz: Option<u64>,
    pub tuning_error_microcents: Option<i64>,
}

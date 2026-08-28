use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use serde::Serialize;

const CLOCK_INTERVAL_CAPACITY: usize = 96;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InputEvent {
    pub timestamp_micros: u64,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MidiClockTransport {
    Start,
    Continue,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MidiClockSnapshot {
    pub connected: bool,
    pub synchronized: bool,
    pub running: bool,
    pub tempo_bpm: Option<f64>,
    pub jitter_micros: Option<u64>,
    pub ticks_received: u64,
    pub song_position_sixteenths: u16,
    pub transport_generation: u64,
    pub last_transport: Option<MidiClockTransport>,
    pub last_tick_age_millis: Option<u64>,
    pub dropped_clock_messages: u64,
    pub bridge_error: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct MidiClockTracker {
    running: bool,
    intervals: VecDeque<u64>,
    last_tick_timestamp_micros: Option<u64>,
    last_tick_wall: Option<Instant>,
    ticks_received: u64,
    song_position_sixteenths: u16,
    transport_generation: u64,
    last_transport: Option<MidiClockTransport>,
}

impl MidiClockTracker {
    fn consume(&mut self, timestamp_micros: u64, bytes: &[u8]) {
        if bytes.len() >= 3 && bytes[0] == 0xF2 {
            self.song_position_sixteenths =
                u16::from(bytes[1] & 0x7F) | (u16::from(bytes[2] & 0x7F) << 7);
        }
        for byte in bytes {
            match *byte {
                0xF8 => self.clock_tick(timestamp_micros),
                0xFA => {
                    self.running = true;
                    self.ticks_received = 0;
                    self.song_position_sixteenths = 0;
                    self.record_transport(MidiClockTransport::Start);
                }
                0xFB => {
                    self.running = true;
                    self.record_transport(MidiClockTransport::Continue);
                }
                0xFC => {
                    self.running = false;
                    self.record_transport(MidiClockTransport::Stop);
                }
                _ => {}
            }
        }
    }

    fn clock_tick(&mut self, timestamp_micros: u64) {
        if let Some(previous) = self.last_tick_timestamp_micros {
            let interval = timestamp_micros.saturating_sub(previous);
            if (6_250..=125_000).contains(&interval) {
                if self.intervals.len() == CLOCK_INTERVAL_CAPACITY {
                    self.intervals.pop_front();
                }
                self.intervals.push_back(interval);
            }
        }
        self.last_tick_timestamp_micros = Some(timestamp_micros);
        self.last_tick_wall = Some(Instant::now());
        self.ticks_received = self.ticks_received.saturating_add(1);
    }

    fn record_transport(&mut self, transport: MidiClockTransport) {
        self.transport_generation = self.transport_generation.saturating_add(1);
        self.last_transport = Some(transport);
    }

    fn tempo_and_jitter(&self) -> (Option<f64>, Option<u64>) {
        if self.intervals.len() < 6 {
            return (None, None);
        }
        let mut intervals: Vec<_> = self.intervals.iter().copied().collect();
        intervals.sort_unstable();
        let median = intervals[intervals.len() / 2];
        let tempo = 60_000_000.0 / (median as f64 * 24.0);
        let mut deviations: Vec<_> = intervals
            .into_iter()
            .map(|interval| interval.abs_diff(median))
            .collect();
        deviations.sort_unstable();
        let jitter = deviations[deviations.len() / 2];
        (Some(tempo), Some(jitter))
    }
}

#[derive(Debug, Default)]
pub struct MidiClockState {
    tracker: Mutex<MidiClockTracker>,
    bridge_error: Mutex<Option<String>>,
    connected_count: AtomicU64,
    dropped: AtomicU64,
}

impl MidiClockState {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn connection_opened(&self) {
        self.connected_count.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn connection_closed(&self) {
        let _ = self
            .connected_count
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
                Some(value.saturating_sub(1))
            });
    }

    pub(crate) fn consume(&self, event: &InputEvent) {
        if let Ok(mut tracker) = self.tracker.lock() {
            tracker.consume(event.timestamp_micros, &event.bytes);
        }
    }

    pub(crate) fn record_drop(&self) {
        self.dropped.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_bridge_error(&self, error: impl Into<String>) {
        if let Ok(mut bridge_error) = self.bridge_error.lock() {
            *bridge_error = Some(error.into());
        }
    }

    pub fn clear_bridge_error(&self) {
        if let Ok(mut bridge_error) = self.bridge_error.lock() {
            *bridge_error = None;
        }
    }

    pub fn snapshot(&self) -> MidiClockSnapshot {
        let tracker = self
            .tracker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (tempo_bpm, jitter_micros) = tracker.tempo_and_jitter();
        let last_tick_age_millis = tracker
            .last_tick_wall
            .map(|received| u64::try_from(received.elapsed().as_millis()).unwrap_or(u64::MAX));
        let synchronized =
            tempo_bpm.is_some() && last_tick_age_millis.is_some_and(|age| age <= 500);
        MidiClockSnapshot {
            connected: self.connected_count.load(Ordering::Acquire) > 0,
            synchronized,
            running: tracker.running,
            tempo_bpm,
            jitter_micros,
            ticks_received: tracker.ticks_received,
            song_position_sixteenths: tracker.song_position_sixteenths,
            transport_generation: tracker.transport_generation,
            last_transport: tracker.last_transport,
            last_tick_age_millis,
            dropped_clock_messages: self.dropped.load(Ordering::Relaxed),
            bridge_error: self
                .bridge_error
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
        }
    }
}

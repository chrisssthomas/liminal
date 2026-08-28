use std::collections::BTreeSet;

use liminal_core::{LaunchQuantization, Project};
use liminal_time::{MusicalTime, TimeError};

use crate::{MessageKind, RenderedEvent};

pub fn quantized_boundary(
    position: MusicalTime,
    quantization: LaunchQuantization,
) -> Result<MusicalTime, TimeError> {
    let interval = match quantization {
        LaunchQuantization::Immediate => return Ok(position),
        LaunchQuantization::Step => MusicalTime::new(1, 4)?,
        LaunchQuantization::Beat => MusicalTime::new(1, 1)?,
        LaunchQuantization::Bar => MusicalTime::new(4, 1)?,
        LaunchQuantization::Bars(bars) if bars > 0 => MusicalTime::new(4_i64 * i64::from(bars), 1)?,
        LaunchQuantization::Custom(interval) if interval > MusicalTime::ZERO => interval,
        LaunchQuantization::CommonPatternBoundary => return Err(TimeError::ContextRequired),
        LaunchQuantization::Bars(_) | LaunchQuantization::Custom(_) => {
            return Err(TimeError::NonPositiveInterval);
        }
    };
    boundary_for_interval(position, interval)
}

pub fn scene_launch_boundary(
    project: &Project,
    position: MusicalTime,
    quantization: LaunchQuantization,
) -> Result<MusicalTime, TimeError> {
    if quantization != LaunchQuantization::CommonPatternBoundary {
        return quantized_boundary(position, quantization);
    }
    boundary_for_interval(position, common_pattern_period(project)?)
}

pub fn common_pattern_period(project: &Project) -> Result<MusicalTime, TimeError> {
    let mut numerator_lcm = 1_u64;
    let mut denominator_gcd = 0_u64;
    let mut found = false;
    for track in project.tracks.iter().filter(|track| !track.muted) {
        let Some(pattern) = track
            .patterns
            .iter()
            .find(|pattern| pattern.id == track.active_pattern)
        else {
            continue;
        };
        if pattern.length <= MusicalTime::ZERO {
            return Err(TimeError::NonPositiveInterval);
        }
        let numerator = u64::try_from(pattern.length.numerator())
            .map_err(|_| TimeError::NonPositiveInterval)?;
        numerator_lcm = checked_lcm(numerator_lcm, numerator)?;
        denominator_gcd = if found {
            gcd(denominator_gcd, u64::from(pattern.length.denominator()))
        } else {
            u64::from(pattern.length.denominator())
        };
        found = true;
    }
    if !found || denominator_gcd == 0 {
        return Err(TimeError::ContextRequired);
    }
    MusicalTime::new(
        i64::try_from(numerator_lcm).map_err(|_| TimeError::Overflow)?,
        u32::try_from(denominator_gcd).map_err(|_| TimeError::Overflow)?,
    )
}

fn boundary_for_interval(
    position: MusicalTime,
    interval: MusicalTime,
) -> Result<MusicalTime, TimeError> {
    if interval <= MusicalTime::ZERO {
        return Err(TimeError::NonPositiveInterval);
    }
    let numerator = i128::from(position.numerator())
        .checked_mul(i128::from(interval.denominator()))
        .ok_or(TimeError::Overflow)?;
    let denominator = i128::from(position.denominator())
        .checked_mul(i128::from(interval.numerator()))
        .ok_or(TimeError::Overflow)?;
    let mut units = numerator.div_euclid(denominator);
    if numerator.rem_euclid(denominator) != 0 {
        units = units.checked_add(1).ok_or(TimeError::Overflow)?;
    }
    let units = i64::try_from(units).map_err(|_| TimeError::Overflow)?;
    interval.checked_mul_i64(units)
}

fn checked_lcm(a: u64, b: u64) -> Result<u64, TimeError> {
    a.checked_div(gcd(a, b))
        .and_then(|reduced| reduced.checked_mul(b))
        .ok_or(TimeError::Overflow)
}

const fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    Playing,
}

#[derive(Debug)]
pub struct Transport {
    pub state: TransportState,
    pub position: MusicalTime,
    pub loop_start: MusicalTime,
    pub loop_end: MusicalTime,
}

impl Transport {
    pub fn from_project(project: &Project) -> Self {
        Self {
            state: TransportState::Stopped,
            position: project.loop_start,
            loop_start: project.loop_start,
            loop_end: project.loop_end,
        }
    }
    pub fn start(&mut self) {
        self.state = TransportState::Playing;
    }
    pub fn stop(&mut self) {
        self.state = TransportState::Stopped;
    }
    pub fn advance_to(&mut self, position: MusicalTime) {
        self.position = if position >= self.loop_end {
            self.loop_start
        } else {
            position
        };
    }
}

pub trait MidiDestination {
    fn send(&mut self, message: &[u8]);
}

#[derive(Debug, Default)]
pub struct MockMidiDestination {
    pub messages: Vec<Vec<u8>>,
}
impl MidiDestination for MockMidiDestination {
    fn send(&mut self, message: &[u8]) {
        self.messages.push(message.to_vec());
    }
}

#[derive(Debug, Default)]
pub struct NoteLedger {
    active: BTreeSet<(u8, u8)>,
}

impl NoteLedger {
    pub fn dispatch<D: MidiDestination>(&mut self, destination: &mut D, event: &RenderedEvent) {
        match event.kind {
            MessageKind::NoteOn if event.data2 > 0 => {
                self.active.insert((event.channel, event.data1));
                destination.send(&[0x90 | event.channel, event.data1, event.data2]);
            }
            MessageKind::NoteOff | MessageKind::NoteOn => {
                self.active.remove(&(event.channel, event.data1));
                destination.send(&[0x80 | event.channel, event.data1, event.data2]);
            }
            MessageKind::ControlChange => {
                destination.send(&[0xB0 | event.channel, event.data1, event.data2])
            }
            MessageKind::PolyPressure => {
                destination.send(&[0xA0 | event.channel, event.data1, event.data2])
            }
            MessageKind::ProgramChange => destination.send(&[0xC0 | event.channel, event.data1]),
            MessageKind::ChannelPressure => destination.send(&[0xD0 | event.channel, event.data1]),
            MessageKind::PitchBend => {
                destination.send(&[0xE0 | event.channel, event.data1, event.data2])
            }
        }
    }

    pub fn stop_all<D: MidiDestination>(&mut self, destination: &mut D) {
        let active = std::mem::take(&mut self.active);
        let mut channels = BTreeSet::new();
        for (channel, pitch) in active {
            destination.send(&[0x80 | channel, pitch, 0]);
            channels.insert(channel);
        }
        for channel in channels {
            destination.send(&[0xB0 | channel, 123, 0]);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }
}

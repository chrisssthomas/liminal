use std::path::Path;

use liminal_core::Project;
use liminal_engine::{EngineError, MessageKind, RenderedEvent, render_take};
use liminal_time::MusicalTime;
use midly::num::{u4, u7, u14, u15, u24, u28};
use midly::{
    Format, Header, MetaMessage, MidiMessage, PitchBend, Smf, Timing, TrackEvent, TrackEventKind,
};
use thiserror::Error;

pub const DEFAULT_PPQN: u16 = 960;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("PPQN must be between 1 and 32767")]
    InvalidPpqn,
    #[error(transparent)]
    Render(#[from] EngineError),
    #[error("MIDI export I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("MIDI event time exceeds the Standard MIDI File delta range")]
    DeltaOverflow,
}

pub fn export_project(
    path: &Path,
    project: &Project,
    bars: i64,
    ppqn: u16,
) -> Result<(), ExportError> {
    if ppqn == 0 || ppqn > 0x7fff {
        return Err(ExportError::InvalidPpqn);
    }
    let end = MusicalTime::new(bars.saturating_mul(4), 1).map_err(EngineError::from)?;
    let events = render_take(project, MusicalTime::ZERO, end)?;
    let smf = build_smf(project, &events, ppqn)?;
    smf.save(path)?;
    Ok(())
}

pub fn build_smf(
    project: &Project,
    events: &[RenderedEvent],
    ppqn: u16,
) -> Result<Smf<'static>, ExportError> {
    if ppqn == 0 || ppqn > 0x7fff {
        return Err(ExportError::InvalidPpqn);
    }

    let tempo = (60_000_000.0 / project.tempo_bpm)
        .round()
        .clamp(1.0, 0x00ff_ffff as f64) as u32;
    let tempo_track = vec![
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(tempo))),
        },
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        },
    ];

    let mut absolute_tracks =
        vec![Vec::<(u64, TrackEventKind<'static>)>::new(); project.tracks.len()];
    for event in events {
        let tick = event_tick(event, project.tempo_bpm, ppqn);
        let message = match event.kind {
            MessageKind::NoteOn => MidiMessage::NoteOn {
                key: u7::new(event.data1),
                vel: u7::new(event.data2),
            },
            MessageKind::NoteOff => MidiMessage::NoteOff {
                key: u7::new(event.data1),
                vel: u7::new(event.data2),
            },
            MessageKind::ControlChange => MidiMessage::Controller {
                controller: u7::new(event.data1),
                value: u7::new(event.data2),
            },
            MessageKind::PolyPressure => MidiMessage::Aftertouch {
                key: u7::new(event.data1),
                vel: u7::new(event.data2),
            },
            MessageKind::ProgramChange => MidiMessage::ProgramChange {
                program: u7::new(event.data1),
            },
            MessageKind::ChannelPressure => MidiMessage::ChannelAftertouch {
                vel: u7::new(event.data1),
            },
            MessageKind::PitchBend => MidiMessage::PitchBend {
                bend: PitchBend(u14::new(
                    u16::from(event.data1) | (u16::from(event.data2) << 7),
                )),
            },
        };
        if let Some(track) = absolute_tracks.get_mut(event.track_index) {
            track.push((
                tick,
                TrackEventKind::Midi {
                    channel: u4::new(event.channel),
                    message,
                },
            ));
        }
    }

    let mut tracks = Vec::with_capacity(absolute_tracks.len() + 1);
    tracks.push(tempo_track);
    for absolute in absolute_tracks {
        let mut previous = 0_u64;
        let mut track = Vec::with_capacity(absolute.len() + 1);
        for (tick, kind) in absolute {
            let delta = tick.saturating_sub(previous);
            if delta > 0x0fff_ffff {
                return Err(ExportError::DeltaOverflow);
            }
            track.push(TrackEvent {
                delta: u28::new(delta as u32),
                kind,
            });
            previous = tick;
        }
        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        });
        tracks.push(track);
    }

    Ok(Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(ppqn)),
        },
        tracks,
    })
}

fn event_tick(event: &RenderedEvent, tempo_bpm: f64, ppqn: u16) -> u64 {
    let numerator = i128::from(event.time.numerator()) * i128::from(ppqn);
    let denominator = i128::from(event.time.denominator());
    let nominal = div_round(numerator, denominator);
    let offset = (f64::from(event.timing_offset_micros) * tempo_bpm * f64::from(ppqn)
        / 60_000_000.0)
        .round() as i128;
    nominal.saturating_add(offset).max(0) as u64
}

fn div_round(numerator: i128, denominator: i128) -> i128 {
    if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    }
}

#[cfg(test)]
mod tests;

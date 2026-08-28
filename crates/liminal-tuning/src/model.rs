use serde::{Deserialize, Serialize};

pub const MICROCENTS_PER_CENT: i64 = 1_000_000;
pub const MICROCENTS_PER_SEMITONE: i64 = 100 * MICROCENTS_PER_CENT;
pub const A4_FREQUENCY_MICROHERTZ: u64 = 440_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScalaPitch {
    pub microcents: i64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScalaScale {
    pub description: String,
    pub pitches: Vec<ScalaPitch>,
}

impl ScalaScale {
    pub fn period_microcents(&self) -> Option<i64> {
        self.pitches.last().map(|pitch| pitch.microcents)
    }

    pub fn degree_microcents(&self, degree: i32) -> Option<i64> {
        let size = i32::try_from(self.pitches.len()).ok()?;
        if size == 0 {
            return None;
        }
        let period = self.period_microcents()?;
        let cycle = degree.div_euclid(size);
        let index = degree.rem_euclid(size);
        if index == 0 {
            Some(i64::from(cycle).saturating_mul(period))
        } else {
            let pitch = self.pitches.get(usize::try_from(index - 1).ok()?)?;
            Some(
                i64::from(cycle)
                    .saturating_mul(period)
                    .saturating_add(pitch.microcents),
            )
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyboardMapping {
    pub map_size: u16,
    pub first_midi_note: u8,
    pub last_midi_note: u8,
    pub middle_note: u8,
    pub reference_note: u8,
    pub reference_frequency_microhertz: u64,
    pub formal_octave_degree: i32,
    pub mapping: Vec<Option<i32>>,
}

impl KeyboardMapping {
    pub fn degree_for_midi(&self, midi_note: u8, scale_size: u16) -> Option<i32> {
        if midi_note < self.first_midi_note || midi_note > self.last_midi_note {
            return None;
        }
        let offset = i32::from(midi_note) - i32::from(self.middle_note);
        if self.map_size == 0 {
            return Some(offset);
        }
        let size = i32::from(self.map_size);
        let cycle = offset.div_euclid(size);
        let index = usize::try_from(offset.rem_euclid(size)).ok()?;
        let formal_octave = if self.formal_octave_degree == 0 {
            i32::from(scale_size)
        } else {
            self.formal_octave_degree
        };
        self.mapping
            .get(index)
            .copied()
            .flatten()
            .map(|degree| degree.saturating_add(cycle.saturating_mul(formal_octave)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TuningDefinition {
    pub scale: ScalaScale,
    pub keyboard_mapping: KeyboardMapping,
}

impl TuningDefinition {
    pub fn is_valid(&self) -> bool {
        let scale_size = self.scale.pitches.len();
        let scale_valid = (1..=256).contains(&scale_size)
            && self.scale.description.len() <= 1_024
            && self
                .scale
                .pitches
                .iter()
                .all(|pitch| pitch.source.len() <= 128)
            && self
                .scale
                .period_microcents()
                .is_some_and(|period| period > 0);
        let mapping = &self.keyboard_mapping;
        let map_valid = usize::from(mapping.map_size) <= 256
            && mapping.mapping.len() == usize::from(mapping.map_size)
            && mapping.first_midi_note <= mapping.last_midi_note
            && mapping.reference_frequency_microhertz > 0
            && u16::try_from(scale_size).ok().is_some_and(|size| {
                mapping
                    .degree_for_midi(mapping.reference_note, size)
                    .is_some()
            });
        scale_valid && map_valid
    }
}
impl Default for TuningDefinition {
    fn default() -> Self {
        let pitches = (1..=12)
            .map(|degree| ScalaPitch {
                microcents: i64::from(degree) * MICROCENTS_PER_SEMITONE,
                source: format!("{}.0", degree * 100),
            })
            .collect();
        Self {
            scale: ScalaScale {
                description: "12-tone equal temperament".into(),
                pitches,
            },
            keyboard_mapping: KeyboardMapping {
                map_size: 0,
                first_midi_note: 0,
                last_midi_note: 127,
                middle_note: 60,
                reference_note: 69,
                reference_frequency_microhertz: A4_FREQUENCY_MICROHERTZ,
                formal_octave_degree: 12,
                mapping: Vec::new(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TuningOutputMode {
    #[default]
    TwelveTet,
    MonophonicPitchBend {
        bend_range_semitones: u8,
    },
    ChannelPerNote {
        first_channel: u8,
        last_channel: u8,
        bend_range_semitones: u8,
    },
    MpeLower {
        member_channels: u8,
        bend_range_semitones: u8,
    },
    MpeUpper {
        member_channels: u8,
        bend_range_semitones: u8,
    },
}

impl TuningOutputMode {
    pub fn bend_range_semitones(&self) -> Option<u8> {
        match *self {
            Self::TwelveTet => None,
            Self::MonophonicPitchBend {
                bend_range_semitones,
            }
            | Self::ChannelPerNote {
                bend_range_semitones,
                ..
            }
            | Self::MpeLower {
                bend_range_semitones,
                ..
            }
            | Self::MpeUpper {
                bend_range_semitones,
                ..
            } => Some(bend_range_semitones),
        }
    }

    pub fn channels(&self, fallback_channel: u8) -> Vec<u8> {
        match *self {
            Self::TwelveTet | Self::MonophonicPitchBend { .. } => vec![fallback_channel],
            Self::ChannelPerNote {
                first_channel,
                last_channel,
                ..
            } if first_channel <= last_channel && last_channel < 16 => {
                (first_channel..=last_channel).collect()
            }
            Self::MpeLower {
                member_channels, ..
            } if (1..=15).contains(&member_channels) => (1..=member_channels).collect(),
            Self::MpeUpper {
                member_channels, ..
            } if (1..=15).contains(&member_channels) => {
                let first = 15_u8.saturating_sub(member_channels);
                (first..15).rev().collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn is_valid(&self) -> bool {
        let range_valid = self
            .bend_range_semitones()
            .is_none_or(|range| (1..=96).contains(&range));
        range_valid
            && match *self {
                Self::TwelveTet | Self::MonophonicPitchBend { .. } => true,
                Self::ChannelPerNote {
                    first_channel,
                    last_channel,
                    ..
                } => first_channel <= last_channel && last_channel < 16,
                Self::MpeLower {
                    member_channels, ..
                }
                | Self::MpeUpper {
                    member_channels, ..
                } => (1..=15).contains(&member_channels),
            }
    }
}

use thiserror::Error;

use crate::{KeyboardMapping, ScalaPitch, ScalaScale};

const MAX_SCALE_PITCHES: usize = 256;
const MAX_ABSOLUTE_CENTS: f64 = 1_000_000.0;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ScalaParseError {
    #[error("Scala file is missing {0}")]
    MissingField(&'static str),
    #[error("Scala field {field} is invalid: {value}")]
    InvalidField { field: &'static str, value: String },
    #[error("Scala scale declares {declared} pitches; supported maximum is {maximum}")]
    ScaleTooLarge { declared: usize, maximum: usize },
    #[error("Scala scale declares {declared} pitches but contains {actual}")]
    PitchCountMismatch { declared: usize, actual: usize },
    #[error("Scala pitch line {line} is invalid: {value}")]
    InvalidPitch { line: usize, value: String },
    #[error("Scala keyboard map declares {declared} entries; supported maximum is {maximum}")]
    MappingTooLarge { declared: usize, maximum: usize },
}

fn data_lines(source: &str) -> impl Iterator<Item = &str> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with('!'))
}

pub fn parse_scl(source: &str) -> Result<ScalaScale, ScalaParseError> {
    let mut lines = data_lines(source);
    let description = lines
        .next()
        .ok_or(ScalaParseError::MissingField("scale description"))?
        .trim()
        .to_owned();
    let count_text = lines
        .next()
        .ok_or(ScalaParseError::MissingField("scale pitch count"))?
        .trim();
    let count = count_text
        .parse::<usize>()
        .map_err(|_| ScalaParseError::InvalidField {
            field: "scale pitch count",
            value: count_text.to_owned(),
        })?;
    if count > MAX_SCALE_PITCHES {
        return Err(ScalaParseError::ScaleTooLarge {
            declared: count,
            maximum: MAX_SCALE_PITCHES,
        });
    }

    let mut pitches = Vec::with_capacity(count);
    for (index, line) in lines.take(count).enumerate() {
        let token =
            line.split_ascii_whitespace()
                .next()
                .ok_or_else(|| ScalaParseError::InvalidPitch {
                    line: index + 1,
                    value: line.to_owned(),
                })?;
        pitches.push(ScalaPitch {
            microcents: parse_pitch_microcents(token, index + 1)?,
            source: token.to_owned(),
        });
    }
    if pitches.len() != count {
        return Err(ScalaParseError::PitchCountMismatch {
            declared: count,
            actual: pitches.len(),
        });
    }
    Ok(ScalaScale {
        description,
        pitches,
    })
}

fn parse_pitch_microcents(token: &str, line: usize) -> Result<i64, ScalaParseError> {
    let cents = if token.contains('.') {
        token
            .parse::<f64>()
            .map_err(|_| ScalaParseError::InvalidPitch {
                line,
                value: token.to_owned(),
            })?
    } else {
        let mut ratio = token.split('/');
        let numerator_text = ratio.next().unwrap_or_default();
        let denominator_text = ratio.next().unwrap_or("1");
        if ratio.next().is_some() {
            return Err(ScalaParseError::InvalidPitch {
                line,
                value: token.to_owned(),
            });
        }
        let numerator =
            numerator_text
                .parse::<u64>()
                .map_err(|_| ScalaParseError::InvalidPitch {
                    line,
                    value: token.to_owned(),
                })?;
        let denominator =
            denominator_text
                .parse::<u64>()
                .map_err(|_| ScalaParseError::InvalidPitch {
                    line,
                    value: token.to_owned(),
                })?;
        if numerator == 0 || denominator == 0 {
            return Err(ScalaParseError::InvalidPitch {
                line,
                value: token.to_owned(),
            });
        }
        1_200.0 * ((numerator as f64) / (denominator as f64)).log2()
    };
    if !cents.is_finite() || cents.abs() > MAX_ABSOLUTE_CENTS {
        return Err(ScalaParseError::InvalidPitch {
            line,
            value: token.to_owned(),
        });
    }
    Ok((cents * 1_000_000.0).round() as i64)
}

pub fn parse_scl_bytes(source: &[u8]) -> Result<ScalaScale, ScalaParseError> {
    parse_scl(&decode_scala_text(source))
}
pub fn parse_kbm(source: &str) -> Result<KeyboardMapping, ScalaParseError> {
    let values = data_lines(source)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let required = [
        "mapping size",
        "first MIDI note",
        "last MIDI note",
        "middle note",
        "reference note",
        "reference frequency",
        "formal octave degree",
    ];
    if values.len() < required.len() {
        return Err(ScalaParseError::MissingField(required[values.len()]));
    }

    let map_size = parse_field::<u16>(values[0], required[0])?;
    if usize::from(map_size) > MAX_SCALE_PITCHES {
        return Err(ScalaParseError::MappingTooLarge {
            declared: usize::from(map_size),
            maximum: MAX_SCALE_PITCHES,
        });
    }
    let first_midi_note = parse_midi(values[1], required[1])?;
    let last_midi_note = parse_midi(values[2], required[2])?;
    let middle_note = parse_midi(values[3], required[3])?;
    let reference_note = parse_midi(values[4], required[4])?;
    if first_midi_note > last_midi_note {
        return Err(ScalaParseError::InvalidField {
            field: "MIDI note range",
            value: format!("{first_midi_note}..{last_midi_note}"),
        });
    }
    let frequency = values[5]
        .parse::<f64>()
        .map_err(|_| ScalaParseError::InvalidField {
            field: required[5],
            value: values[5].to_owned(),
        })?;
    if !frequency.is_finite() || frequency <= 0.0 || frequency > 1_000_000.0 {
        return Err(ScalaParseError::InvalidField {
            field: required[5],
            value: values[5].to_owned(),
        });
    }
    let formal_octave_degree = parse_field::<i32>(values[6], required[6])?;

    let mut mapping = Vec::with_capacity(usize::from(map_size));
    for index in 0..usize::from(map_size) {
        let entry = values.get(required.len() + index).copied().unwrap_or("x");
        if entry.eq_ignore_ascii_case("x") {
            mapping.push(None);
        } else {
            mapping.push(Some(parse_field::<i32>(entry, "mapping entry")?));
        }
    }
    Ok(KeyboardMapping {
        map_size,
        first_midi_note,
        last_midi_note,
        middle_note,
        reference_note,
        reference_frequency_microhertz: (frequency * 1_000_000.0).round() as u64,
        formal_octave_degree,
        mapping,
    })
}

pub fn parse_kbm_bytes(source: &[u8]) -> Result<KeyboardMapping, ScalaParseError> {
    parse_kbm(&decode_scala_text(source))
}

fn decode_scala_text(source: &[u8]) -> String {
    String::from_utf8(source.to_vec())
        .unwrap_or_else(|error| error.into_bytes().into_iter().map(char::from).collect())
}
fn parse_midi(value: &str, field: &'static str) -> Result<u8, ScalaParseError> {
    let parsed = parse_field::<u8>(value, field)?;
    if parsed > 127 {
        return Err(ScalaParseError::InvalidField {
            field,
            value: value.to_owned(),
        });
    }
    Ok(parsed)
}

fn parse_field<T>(value: &str, field: &'static str) -> Result<T, ScalaParseError>
where
    T: std::str::FromStr,
{
    value
        .parse::<T>()
        .map_err(|_| ScalaParseError::InvalidField {
            field,
            value: value.to_owned(),
        })
}

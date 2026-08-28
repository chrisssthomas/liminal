use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExpressionKind {
    ControlChange,
    PitchBend,
    ChannelPressure,
    PolyPressure,
    ProgramChange,
}

impl ExpressionKind {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "control_change" => Ok(Self::ControlChange),
            "pitch_bend" => Ok(Self::PitchBend),
            "channel_pressure" => Ok(Self::ChannelPressure),
            "poly_pressure" => Ok(Self::PolyPressure),
            "program_change" => Ok(Self::ProgramChange),
            _ => Err(format!("unknown expression event kind: {value}")),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::ControlChange => "control_change",
            Self::PitchBend => "pitch_bend",
            Self::ChannelPressure => "channel_pressure",
            Self::PolyPressure => "poly_pressure",
            Self::ProgramChange => "program_change",
        }
    }

    fn of_event(event: &Event) -> Option<Self> {
        match event {
            Event::Note(_) => None,
            Event::ControlChange(_) => Some(Self::ControlChange),
            Event::PitchBend(_) => Some(Self::PitchBend),
            Event::ChannelPressure(_) => Some(Self::ChannelPressure),
            Event::PolyPressure(_) => Some(Self::PolyPressure),
            Event::ProgramChange(_) => Some(Self::ProgramChange),
        }
    }

    const fn defaults(self) -> (u16, u8, u8) {
        match self {
            Self::ControlChange => (1, 64, 0),
            Self::PitchBend => (8_192, 0, 0),
            Self::ChannelPressure => (64, 0, 0),
            Self::PolyPressure => (60, 64, 0),
            Self::ProgramChange => (0, 0, 0),
        }
    }
}

#[derive(Deserialize)]
pub(super) struct ExpressionEventUpdate {
    id: String,
    kind: String,
    start_numerator: i64,
    start_denominator: u32,
    primary: u16,
    secondary: u8,
    channel: u8,
    timing_offset_micros: i32,
}

impl UiExpressionEvent {
    pub(super) fn from_event(event: &Event) -> Option<Self> {
        let (kind, id, start, primary, secondary, channel, timing_offset_micros) = match event {
            Event::Note(_) => return None,
            Event::ControlChange(event) => (
                ExpressionKind::ControlChange,
                event.id,
                event.start,
                u16::from(event.controller),
                event.value,
                event.channel,
                event.timing_offset_micros,
            ),
            Event::PitchBend(event) => (
                ExpressionKind::PitchBend,
                event.id,
                event.start,
                event.value,
                0,
                event.channel,
                event.timing_offset_micros,
            ),
            Event::ChannelPressure(event) => (
                ExpressionKind::ChannelPressure,
                event.id,
                event.start,
                u16::from(event.pressure),
                0,
                event.channel,
                event.timing_offset_micros,
            ),
            Event::PolyPressure(event) => (
                ExpressionKind::PolyPressure,
                event.id,
                event.start,
                u16::from(event.pitch),
                event.pressure,
                event.channel,
                event.timing_offset_micros,
            ),
            Event::ProgramChange(event) => (
                ExpressionKind::ProgramChange,
                event.id,
                event.start,
                u16::from(event.program),
                0,
                event.channel,
                event.timing_offset_micros,
            ),
        };
        Some(Self {
            id: id.0.to_string(),
            kind: kind.as_str(),
            start: UiTime {
                numerator: start.numerator(),
                denominator: start.denominator(),
            },
            primary,
            secondary,
            channel,
            timing_offset_micros,
        })
    }
}

fn next_event_id(project: &Project) -> Result<EventId, String> {
    project
        .tracks
        .iter()
        .flat_map(|track| &track.patterns)
        .flat_map(|pattern| &pattern.events)
        .map(Event::id)
        .map(|id| id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .map(EventId)
        .ok_or_else(|| "event ID space is exhausted".to_owned())
}

#[allow(clippy::too_many_arguments)]
fn build_expression_event(
    kind: ExpressionKind,
    id: EventId,
    start: MusicalTime,
    primary: u16,
    secondary: u8,
    channel: u8,
    timing_offset_micros: i32,
    provenance: Provenance,
) -> Result<Event, String> {
    let primary_u7 = || {
        u8::try_from(primary)
            .ok()
            .filter(|value| *value <= 127)
            .ok_or_else(|| format!("{} primary value must be between 0 and 127", kind.as_str()))
    };
    let event = match kind {
        ExpressionKind::ControlChange => Event::ControlChange(ControlChangeEvent {
            id,
            start,
            controller: primary_u7()?,
            value: secondary,
            channel,
            timing_offset_micros,
            provenance,
        }),
        ExpressionKind::PitchBend => {
            if primary > 16_383 {
                return Err("pitch bend must be between 0 and 16383".into());
            }
            Event::PitchBend(PitchBendEvent {
                id,
                start,
                value: primary,
                channel,
                timing_offset_micros,
                provenance,
            })
        }
        ExpressionKind::ChannelPressure => Event::ChannelPressure(ChannelPressureEvent {
            id,
            start,
            pressure: primary_u7()?,
            channel,
            timing_offset_micros,
            provenance,
        }),
        ExpressionKind::PolyPressure => Event::PolyPressure(PolyPressureEvent {
            id,
            start,
            pitch: primary_u7()?,
            pressure: secondary,
            channel,
            timing_offset_micros,
            provenance,
        }),
        ExpressionKind::ProgramChange => Event::ProgramChange(ProgramChangeEvent {
            id,
            start,
            program: primary_u7()?,
            channel,
            timing_offset_micros,
            provenance,
        }),
    };
    Ok(event)
}

#[tauri::command]
pub(super) fn tracker_expression_events(
    state: tauri::State<AppState>,
    track_id: Option<u64>,
) -> Result<Vec<UiExpressionEvent>, String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let mut expressions = Vec::new();
    for track in &project.tracks {
        if track_id.is_some_and(|id| track.id != TrackId(id)) {
            continue;
        }
        let Some(pattern) = track
            .patterns
            .iter()
            .find(|pattern| pattern.id == track.active_pattern)
        else {
            continue;
        };
        expressions.extend(
            pattern
                .events
                .iter()
                .filter_map(UiExpressionEvent::from_event),
        );
    }
    Ok(expressions)
}

#[tauri::command]
pub(super) fn create_expression_event(
    state: tauri::State<AppState>,
    track_id: u64,
    kind: String,
) -> Result<UiExpressionEvent, String> {
    let kind = ExpressionKind::parse(&kind)?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let event_id = next_event_id(&candidate)?;
    let track = candidate
        .tracks
        .iter_mut()
        .find(|track| track.id == TrackId(track_id))
        .ok_or_else(|| format!("track {track_id} does not exist"))?;
    let pattern = track
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == track.active_pattern)
        .ok_or_else(|| "active pattern does not exist".to_owned())?;
    let quarter = MusicalTime::new(1, 4).map_err(|error| error.to_string())?;
    let template = pattern
        .events
        .iter()
        .filter(|event| ExpressionKind::of_event(event) == Some(kind))
        .max_by_key(|event| (event.start(), event.id()))
        .and_then(UiExpressionEvent::from_event);
    let (mut start, primary, secondary, channel) = match template {
        Some(event) => (
            MusicalTime::new(event.start.numerator, event.start.denominator)
                .map_err(|error| error.to_string())?
                .checked_add(quarter)
                .map_err(|error| error.to_string())?,
            event.primary,
            event.secondary,
            event.channel,
        ),
        None => {
            let (primary, secondary, channel) = kind.defaults();
            (MusicalTime::ZERO, primary, secondary, channel)
        }
    };
    if start >= pattern.length {
        start = MusicalTime::ZERO;
    }
    let event = build_expression_event(
        kind,
        event_id,
        start,
        primary,
        secondary,
        channel,
        0,
        Provenance::Authored,
    )?;
    let projection =
        UiExpressionEvent::from_event(&event).expect("expression event has a UI projection");
    pattern.events.push(event);
    pattern.canonicalize();
    commit_project(&state, candidate)?;
    Ok(projection)
}

#[tauri::command]
pub(super) fn update_expression_event(
    state: tauri::State<AppState>,
    update: ExpressionEventUpdate,
) -> Result<(), String> {
    let event_id = update
        .id
        .parse::<u64>()
        .map_err(|_| format!("event ID {} is not an unsigned 64-bit integer", update.id))?;
    let kind = ExpressionKind::parse(&update.kind)?;
    let start = MusicalTime::new(update.start_numerator, update.start_denominator)
        .map_err(|error| error.to_string())?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let event = candidate
        .tracks
        .iter_mut()
        .flat_map(|track| &mut track.patterns)
        .flat_map(|pattern| &mut pattern.events)
        .find(|event| event.id() == EventId(event_id))
        .ok_or_else(|| format!("expression event {} does not exist", update.id))?;
    let provenance = match event {
        Event::Note(_) => {
            return Err(format!(
                "event {} is a note, not expression data",
                update.id
            ));
        }
        Event::ControlChange(event) => event.provenance.clone(),
        Event::PitchBend(event) => event.provenance.clone(),
        Event::ChannelPressure(event) => event.provenance.clone(),
        Event::PolyPressure(event) => event.provenance.clone(),
        Event::ProgramChange(event) => event.provenance.clone(),
    };
    *event = build_expression_event(
        kind,
        EventId(event_id),
        start,
        update.primary,
        update.secondary,
        update.channel,
        update.timing_offset_micros,
        provenance,
    )?;
    for pattern in candidate
        .tracks
        .iter_mut()
        .flat_map(|track| &mut track.patterns)
    {
        pattern.canonicalize();
    }
    commit_project(&state, candidate)
}

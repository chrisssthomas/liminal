use liminal_core::{Event, Provenance};
use liminal_engine::render_take;
use liminal_export::{DEFAULT_PPQN, build_smf};
use liminal_time::MusicalTime;
use midly::num::{u4, u7, u14, u15, u24, u28};
use midly::{
    Format, Fps, Header, MetaMessage, MidiMessage, PitchBend, Smf, Timing, TrackEvent,
    TrackEventKind,
};

use super::*;

fn event(delta: u32, kind: TrackEventKind<'static>) -> TrackEvent<'static> {
    TrackEvent {
        delta: u28::new(delta),
        kind,
    }
}

fn midi(delta: u32, channel: u8, message: MidiMessage) -> TrackEvent<'static> {
    event(
        delta,
        TrackEventKind::Midi {
            channel: u4::new(channel),
            message,
        },
    )
}

fn bytes(smf: &Smf<'static>) -> Vec<u8> {
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    bytes
}

fn complex_type_one() -> Vec<u8> {
    let conductor = vec![
        event(
            0,
            TrackEventKind::Meta(MetaMessage::Tempo(u24::new(600_000))),
        ),
        event(
            960,
            TrackEventKind::Meta(MetaMessage::Tempo(u24::new(500_000))),
        ),
        event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
    ];
    let notes = vec![
        event(0, TrackEventKind::Meta(MetaMessage::TrackName(b"Glass"))),
        midi(
            0,
            2,
            MidiMessage::ProgramChange {
                program: u7::new(8),
            },
        ),
        midi(
            0,
            2,
            MidiMessage::NoteOn {
                key: u7::new(60),
                vel: u7::new(100),
            },
        ),
        midi(
            120,
            2,
            MidiMessage::Controller {
                controller: u7::new(74),
                value: u7::new(91),
            },
        ),
        midi(
            120,
            2,
            MidiMessage::PitchBend {
                bend: PitchBend(u14::new(10_000)),
            },
        ),
        midi(0, 2, MidiMessage::ChannelAftertouch { vel: u7::new(45) }),
        midi(
            0,
            2,
            MidiMessage::Aftertouch {
                key: u7::new(60),
                vel: u7::new(67),
            },
        ),
        midi(
            240,
            2,
            MidiMessage::NoteOn {
                key: u7::new(60),
                vel: u7::new(80),
            },
        ),
        midi(
            240,
            2,
            MidiMessage::NoteOff {
                key: u7::new(60),
                vel: u7::new(44),
            },
        ),
        midi(
            240,
            2,
            MidiMessage::NoteOn {
                key: u7::new(60),
                vel: u7::new(0),
            },
        ),
        midi(
            0,
            2,
            MidiMessage::NoteOff {
                key: u7::new(61),
                vel: u7::new(0),
            },
        ),
        event(0, TrackEventKind::SysEx(&[0x7d, 0x01, 0xf7])),
        event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
    ];
    bytes(&Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(960)),
        },
        tracks: vec![conductor, notes],
    })
}

#[test]
fn imports_type_one_tempo_names_overlap_and_all_supported_channel_messages() {
    let source = complex_type_one();
    let report = import_midi_bytes(&source, "  Imported Glass  ").unwrap();

    assert_eq!(report.source_format, SourceFormat::Type1);
    assert_eq!(report.source_ppqn, 960);
    assert_eq!(report.imported_track_count, 1);
    assert_eq!(report.imported_event_count, 7);
    assert_eq!(report.ignored_event_count, 1);
    assert_eq!(report.unmatched_note_off_count, 1);
    assert_eq!(report.closed_dangling_note_count, 0);
    assert_eq!(report.ignored_tempo_change_count, 1);
    assert!((report.project.tempo_bpm - 100.0).abs() < f64::EPSILON);
    assert_eq!(report.project.name, "Imported Glass");
    assert_eq!(report.project.tracks[0].name, "Glass");
    assert_eq!(report.project.loop_end, MusicalTime::new(4, 1).unwrap());
    report.project.validate().unwrap();

    let events = &report.project.tracks[0].patterns[0].events;
    assert!(events.iter().all(|event| match event {
        Event::Note(event) => event.provenance == Provenance::Imported,
        Event::ControlChange(event) => event.provenance == Provenance::Imported,
        Event::PitchBend(event) => event.provenance == Provenance::Imported,
        Event::ChannelPressure(event) => event.provenance == Provenance::Imported,
        Event::PolyPressure(event) => event.provenance == Provenance::Imported,
        Event::ProgramChange(event) => event.provenance == Provenance::Imported,
    }));
    let notes = events
        .iter()
        .filter_map(|event| match event {
            Event::Note(note) => Some(note),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].start, MusicalTime::ZERO);
    assert_eq!(notes[0].duration, MusicalTime::new(3, 4).unwrap());
    assert_eq!(notes[0].release_velocity, Some(44));
    assert_eq!(notes[1].start, MusicalTime::new(1, 2).unwrap());
    assert_eq!(notes[1].duration, MusicalTime::new(1, 2).unwrap());
    assert_eq!(notes[1].release_velocity, Some(0));
    assert!(events.iter().any(
        |event| matches!(event, Event::PitchBend(bend) if bend.value == 10_000 && bend.channel == 2)
    ));
}

#[test]
fn import_is_byte_deterministic_and_exported_material_reimports() {
    let source = complex_type_one();
    let first = import_midi_bytes(&source, "Round trip").unwrap();
    let second = import_midi_bytes(&source, "Round trip").unwrap();
    assert_eq!(first.project, second.project);

    let rendered = render_take(&first.project, MusicalTime::ZERO, first.project.loop_end).unwrap();
    let exported = build_smf(&first.project, &rendered, DEFAULT_PPQN).unwrap();
    let reimported = import_midi_bytes(&bytes(&exported), "Reimported").unwrap();
    assert_eq!(reimported.imported_track_count, 1);
    assert_eq!(reimported.imported_event_count, first.imported_event_count);
    assert_eq!(
        reimported.project.tracks[0].patterns[0].events.len(),
        first.project.tracks[0].patterns[0].events.len()
    );
    reimported.project.validate().unwrap();
}

#[test]
fn dangling_notes_close_at_track_end_and_type_zero_velocity_zero_is_note_off() {
    let smf = Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![vec![
            midi(
                100,
                0,
                MidiMessage::NoteOn {
                    key: u7::new(64),
                    vel: u7::new(90),
                },
            ),
            event(100, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ]],
    };
    let report = import_midi_bytes(&bytes(&smf), "Dangling").unwrap();
    assert_eq!(report.source_format, SourceFormat::Type0);
    assert_eq!(report.closed_dangling_note_count, 1);
    let Event::Note(note) = &report.project.tracks[0].patterns[0].events[0] else {
        panic!("expected note")
    };
    assert_eq!(note.start, MusicalTime::new(5, 24).unwrap());
    assert_eq!(note.duration, MusicalTime::new(5, 24).unwrap());
}

#[test]
fn rejects_malformed_timecode_sequential_and_eventless_files() {
    assert!(matches!(
        import_midi_bytes(b"not midi", "Broken"),
        Err(ImportError::Parse(_))
    ));

    let empty_track = vec![event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack))];
    let sequential = Smf {
        header: Header {
            format: Format::Sequential,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![empty_track.clone()],
    };
    assert!(matches!(
        import_midi_bytes(&bytes(&sequential), "Sequential"),
        Err(ImportError::SequentialFormat)
    ));

    let timecode = Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Timecode(Fps::Fps25, 40),
        },
        tracks: vec![empty_track.clone()],
    };
    assert!(matches!(
        import_midi_bytes(&bytes(&timecode), "Timecode"),
        Err(ImportError::TimecodeTiming)
    ));

    let empty = Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![empty_track],
    };
    assert!(matches!(
        import_midi_bytes(&bytes(&empty), "Empty"),
        Err(ImportError::NoMusicalEvents)
    ));
}

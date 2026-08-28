use crate::{
    ChannelAllocationError, ChannelAllocator, ScalaParseError, TuningDefinition, TuningOutputMode,
    parse_kbm, parse_kbm_bytes, parse_scl, parse_scl_bytes, resolve_pitch,
};

const TWELVE_EDO: &str = r#"! 12edo.scl
12-tone equal temperament
12
100.0
200.0
300.0
400.0
500.0
600.0
700.0
800.0
900.0
1000.0
1100.0
2/1
"#;

const STANDARD_KBM: &str = r#"! standard.kbm
12
0
127
60
69
440.0
12
0
1
2
3
4
5
6
7
8
9
10
11
"#;

#[test]
fn scl_parser_accepts_comments_cents_ratios_and_preserves_source() {
    let scale = parse_scl(TWELVE_EDO).unwrap();
    assert_eq!(scale.description, "12-tone equal temperament");
    assert_eq!(scale.pitches.len(), 12);
    assert_eq!(scale.pitches[0].microcents, 100_000_000);
    assert_eq!(scale.pitches[11].microcents, 1_200_000_000);
    assert_eq!(scale.pitches[11].source, "2/1");
    assert_eq!(scale.degree_microcents(-1), Some(-100_000_000));
    assert_eq!(scale.degree_microcents(13), Some(1_300_000_000));
}

#[test]
fn scl_parser_rejects_malformed_counts_ratios_and_unbounded_scales() {
    assert!(matches!(
        parse_scl("broken\n2\n100.0\n"),
        Err(ScalaParseError::PitchCountMismatch { .. })
    ));
    assert!(matches!(
        parse_scl("broken\n1\n-3/2\n"),
        Err(ScalaParseError::InvalidPitch { .. })
    ));
    assert!(matches!(
        parse_scl("huge\n257\n"),
        Err(ScalaParseError::ScaleTooLarge { .. })
    ));
}

#[test]
fn kbm_parser_uses_seven_headers_repeats_and_supports_disabled_keys() {
    let mapping = parse_kbm(STANDARD_KBM).unwrap();
    assert_eq!(mapping.degree_for_midi(60, 12), Some(0));
    assert_eq!(mapping.degree_for_midi(72, 12), Some(12));
    assert_eq!(mapping.degree_for_midi(59, 12), Some(-1));

    let sparse = parse_kbm("3\n0\n127\n60\n60\n261.625565\n0\n0\nx\n").unwrap();
    assert_eq!(sparse.mapping, vec![Some(0), None, None]);
    assert_eq!(sparse.degree_for_midi(60, 7), Some(0));
    assert_eq!(sparse.degree_for_midi(61, 7), None);
    assert_eq!(sparse.degree_for_midi(63, 7), Some(7));
}

#[test]
fn byte_parsers_accept_legacy_latin_one_scala_files() {
    let scl = b"Legacy \xe9 scale\n1\n2/1\n";
    let scale = parse_scl_bytes(scl).unwrap();
    assert_eq!(scale.description, "Legacy \u{e9} scale");

    let kbm = b"0\n0\n127\n60\n69\n440.0\n12\n! propri\xe9taire\n";
    let mapping = parse_kbm_bytes(kbm).unwrap();
    assert_eq!(mapping.reference_note, 69);
}
#[test]
fn default_tuning_resolves_twelve_tet_exactly() {
    let tuning = TuningDefinition::default();
    assert!(tuning.is_valid());
    for note in [0, 60, 69, 127] {
        let resolved = resolve_pitch(note, &tuning, &TuningOutputMode::TwelveTet)
            .unwrap()
            .unwrap();
        assert_eq!(resolved.midi_note, note);
        assert_eq!(resolved.pitch_bend, 8_192);
        assert_eq!(resolved.error_microcents, 0);
    }
}

#[test]
fn microtonal_pitch_bend_reports_quantized_error() {
    let mut tuning = TuningDefinition::default();
    tuning.scale.pitches[0].microcents = 150_000_000;
    let resolved = resolve_pitch(
        61,
        &tuning,
        &TuningOutputMode::MonophonicPitchBend {
            bend_range_semitones: 2,
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(resolved.scale_degree, 1);
    assert_eq!(resolved.midi_note, 61);
    assert_eq!(resolved.pitch_bend, 10_240);
    assert_eq!(resolved.error_microcents, 0);
}

#[test]
fn disabled_input_key_produces_no_pitch() {
    let scale = parse_scl(TWELVE_EDO).unwrap();
    let keyboard_mapping = parse_kbm("2\n0\n127\n60\n60\n261.625565\n2\n0\nx\n").unwrap();
    let tuning = TuningDefinition {
        scale,
        keyboard_mapping,
    };
    assert!(tuning.is_valid());
    assert!(
        resolve_pitch(61, &tuning, &TuningOutputMode::TwelveTet)
            .unwrap()
            .is_none()
    );
}

#[test]
fn lower_and_upper_mpe_allocation_is_stable_and_capacity_checked() {
    let mut lower = ChannelAllocator::new(
        &TuningOutputMode::MpeLower {
            member_channels: 2,
            bend_range_semitones: 48,
        },
        0,
    )
    .unwrap();
    assert_eq!(lower.capacity(), 2);
    assert_eq!(lower.allocate(100).unwrap(), 1);
    assert_eq!(lower.allocate(200).unwrap(), 2);
    assert_eq!(
        lower.allocate(300),
        Err(ChannelAllocationError::CapacityExceeded { capacity: 2 })
    );
    assert_eq!(lower.release(100), Some(1));
    assert_eq!(lower.allocate(300).unwrap(), 1);
    assert_eq!(lower.channel_for(200), Some(2));

    let mut upper = ChannelAllocator::new(
        &TuningOutputMode::MpeUpper {
            member_channels: 3,
            bend_range_semitones: 48,
        },
        0,
    )
    .unwrap();
    assert_eq!(upper.allocate(1).unwrap(), 14);
    assert_eq!(upper.allocate(2).unwrap(), 13);
    assert_eq!(upper.allocate(3).unwrap(), 12);
}

#[test]
fn tuning_data_round_trips_without_floating_point_schema_fields() {
    let tuning = TuningDefinition {
        scale: parse_scl(TWELVE_EDO).unwrap(),
        keyboard_mapping: parse_kbm(STANDARD_KBM).unwrap(),
    };
    let json = serde_json::to_string(&tuning).unwrap();
    let reopened: TuningDefinition = serde_json::from_str(&json).unwrap();
    assert_eq!(reopened, tuning);
}

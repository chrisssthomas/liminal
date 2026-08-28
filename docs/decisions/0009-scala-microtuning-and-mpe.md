# ADR 0009: Fixed-point Scala tuning and stateful MIDI channel allocation

Status: accepted.

## Context

Scala `.scl` and `.kbm` files describe pitches that ordinary MIDI notes cannot represent directly. Polyphonic microtuning needs one independently bent MIDI channel per active voice, predictable allocation, exact note-off routing, and useful diagnostics when a receiving synth cannot represent a target exactly. Parsing, project storage, rendering, live scheduling, and Standard MIDI File export must agree.

## Decision

`liminal-tuning` is a platform-neutral crate with four private implementation modules and a thin public facade:

- `model` owns fixed-point microcent scale pitches, canonical seven-field keyboard mappings, project defaults, and output modes;
- `parser` accepts bounded Scala text, comments, cents, ratios, disabled keys, UTF-8, and legacy Latin-1 bytes;
- `resolver` maps an input MIDI key to target frequency, nearest MIDI note, 14-bit bend, and signed quantization error;
- `allocator` assigns stable member channels by voice identity and returns an explicit capacity error instead of stealing an active voice.

Persisted tuning values use integer microcents and microhertz. Floating point is used only at the frequency-conversion boundary and is never serialized. Project tuning may be overridden per track. Routes select 12-TET, monophonic pitch bend, an explicit channel-per-note range, or an MPE lower/upper zone.

The engine inserts pitch bend before note-on, retains voice/channel ownership across scheduler windows, releases note-off on the exact allocated channel, and centres bend after release. Live playback holds tuning state across short windows; finite render and export use the same resolver and ordering. Tracker note diagnostics expose every mapped pitch's target, outgoing note/bend, and signed pitch error.

Desktop file I/O and commands remain in `tuning_commands`; UI projection remains in `ui`; the React controls and diagnostic table live in the isolated `tuning/TuningPanel` feature.

## Consequences

Playback and export are deterministic for the same project. Disabled keyboard-map entries emit no note. Chords larger than a configured zone fail visibly rather than corrupting an existing voice. Receiving instruments must be configured to the same bend range and MPE zone. MIDI 1.0 export preserves the bend/note/reset stream, but an external player still needs the same synth configuration.
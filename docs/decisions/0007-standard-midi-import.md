# ADR 0007: Import Standard MIDI Files through an isolated project converter

Status: Accepted

## Context

Standard MIDI File parsing is untrusted file-format work and has different concerns from live MIDI input, deterministic rendering, and project persistence. Import must preserve exact musical positions and supported channel messages without adding file-format state to the scheduler or Tauri adapter.

## Decision

- Parse and convert files in the platform-independent `liminal-import` crate.
- Support SMF Type 0 and simultaneous Type 1 files with metrical PPQN timing. Reject Type 2 multi-song and SMPTE/timecode files explicitly instead of silently assigning incorrect musical time.
- Convert ticks directly to normalized rational `MusicalTime` values; do not quantize to the tracker display grid.
- Preserve Note, Control Change, 14-bit Pitch Bend, Channel Pressure, Polyphonic Pressure, Program Change, MIDI channel, release velocity, track name, and the first valid chronological tempo.
- Pair overlapping notes of the same channel and pitch in FIFO order. Treat velocity-zero Note On as Note Off, ignore unmatched Note Off records with a reported count, and close dangling notes at track end with a reported count.
- Create one editable LIMINAL pattern per non-empty SMF track, one scene spanning those tracks, deterministic IDs and file-content-derived seeds, unassigned output routing, and `Imported` provenance.
- Importing in the desktop replaces the current project only while stopped, resets undo history and transport, and clears the JSON project path. The user must explicitly save the imported project, preventing accidental overwrite of the previous project.

## Consequences

Import and export share the canonical project/event model but do not depend on one another at runtime. Unsupported SysEx/Escape records and extra tempo changes are counted and surfaced rather than silently presented as lossless. Type 2, SMPTE timing, tempo automation, SysEx, and meta-event preservation remain explicit follow-up work.
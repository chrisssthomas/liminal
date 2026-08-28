# ADR 0017: Structured editable performance timeline

## Status

Accepted.

## Context

Captured scene launches, probability changes, and track mutes already lived in `Project.performance` and drove live replay, finite rendering, export, and freeze. The desktop exposed that list only as a read-only summary. Adding a second UI-only automation model would make edits disagree with captured playback and weaken deterministic replay.

## Decision

`Project.performance` remains the only authored performance-action timeline. The Tauri adapter exposes typed create, update, and delete commands for scene launches, macro probability movements, and track mutes. Times and custom launch quantization cross the boundary as exact numerator/denominator pairs. Rust constructs domain actions, validates a cloned candidate, sorts by exact musical time, and commits through the shared bounded-history and autosave transaction.

Creating the first manual event captures the current performance origin before changing the list. Editing is rejected while playback or MIDI recording owns live performance state. Array indices are transient adapter selections, not persisted identities: every successful mutation returns a freshly sorted projection and the React editor uses that projection for subsequent edits.

Replay and finite-take freeze continue to consume the same engine-owned origin and action list. The UI does not implement playback semantics or maintain a parallel automation graph.

## Consequences

- Captured and manually edited actions share one deterministic replay path.
- Every supported scene quantization, including exact custom and common-pattern boundaries, remains representable without floating-point conversion.
- Invalid edits leave the live project and undo history untouched; valid edits are undoable and autosaved when a project path exists.
- Editing is intentionally stopped-state only. Live performance capture remains the source of actions while transport runs.
- Reordering after a time edit changes displayed indices, so clients must use the returned projection rather than retaining an old index.

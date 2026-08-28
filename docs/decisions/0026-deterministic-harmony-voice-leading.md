# Decision 0026: Pure deterministic harmony graph and bounded voice-leading search

## Status

Accepted.

## Context

Stage 6 needs evolving harmony that remains composable, reproducible, explainable, and safe on the playback path. Putting chord selection in React, persisting opaque runtime state, or letting the music crate call the renderer would invert dependencies and create separate preview/export behaviour.

## Decision

Persist validated harmony-lane definitions in liminal-core. Implement weighted graph traversal and bounded beam-search voice leading as pure algorithms in liminal-music, which depends only on the domain schema. Let liminal-engine adapt projects and cycles into that pure runtime and own note-event creation, shared rendering, tension-analysis integration, and freeze.

Transitions are explicit directed edges with integer weights and eligible tension ranges. Candidate ranking exposes every effective weight and voicing cost. Recent choice history is bounded and reconstructed deterministically. Voice count, range, pins, spacing, slash bass, movement, leap, common-tone, parallel-motion, root-doubling, and bass-motion terms are all persisted and validated.

Desktop and CLI commands call the same engine preview and freeze APIs. Harmony events enter the normal pre-tuning stream, so playback, MIDI export, finite takes, transparent tension analysis, Scala/MPE output, save/reopen, and freeze share one evaluation path.

## Consequences

- liminal-music has no renderer, Tauri, MIDI-port, filesystem, or scheduler dependency.
- Later-cycle evaluation may replay bounded definitions from cycle zero, trading predictable computation for absence of opaque saved state.
- Preview diagnostics can explain chord and voicing decisions without duplicating the algorithm in TypeScript.
- Freeze produces normal Frozen notes and disables the lane, avoiding doubled output.
- A lane-owned tension curve is explicit but not yet automatic feedback from the transparent analyzer; future coupling must be visible and validated.

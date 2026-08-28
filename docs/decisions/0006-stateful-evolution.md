# ADR 0006: Isolate stateful evolution from rendering

Status: Accepted

## Context

Musical evolution needs memory across cycles, but playback, preview, export, reopen, and freeze must still produce the same result for the same project seed. Unbounded histories or scheduler-owned state would make replay depend on process lifetime and could grow indefinitely.

## Decision

- Store versioned evolution definitions in `liminal-core` alongside the project schema.
- Evaluate them in the independent `liminal-evolution` crate with scoped deterministic seeds and explicitly bounded history.
- Let `liminal-engine` consume resolved per-cycle values before procedural generation rather than owning operator memory.
- Expose edits, phase reset, pause/preserve, and state inspection through the Tauri adapter; React remains a projection and command surface.
- When freezing generated output, remove the applicable evolution definitions after verifying exact emitted MIDI-message equivalence.

The first operator set is bounded accumulation, seeded random walk with inertia and home pull, and threshold-triggered sparse recovery. Targets are initially Euclidean pulse count, probability, and ratchet count.

## Consequences

Rendering can reconstruct any cycle from persisted definitions without depending on a previous playback session. Rewinding deterministically resets and replays state, while the history ring never exceeds its declared capacity. Additional operators such as weighted urns, fatigue, tension memory, cross-track relationships, and scene-selectable reset/preserve behavior can extend the same state boundary without entering the scheduler or UI.
# ADR 0018: Lossless explicit project seed control

## Status

Accepted.

## Context

The project root seed scopes procedural, transform, condition, and evolution decisions. It was persisted as a Rust `u64` but exposed to JavaScript as a number and displayed without any edit control. JavaScript cannot losslessly represent every `u64`, and an unrecorded random reroll would make seed changes difficult to reproduce.

Performance replay also restored patterns, mutes, and probability macros but not the seed that produced the captured stochastic decisions.

## Decision

The adapter exposes the root seed as a decimal string and accepts seed edits as decimal strings parsed and range-checked in Rust. A dedicated seed command module performs stopped-state edits through the shared validation, undo, and autosave transaction. Reroll derives the next seed deterministically from the current root seed and a fixed domain separator; the resulting seed is ordinary persisted project data.

Performance origins now capture an optional root seed and restore it for replay. The optional field has a Serde default so legacy projects remain loadable. Seed editing is rejected while performance replay is enabled rather than silently changing the seed owned by the take.

## Consequences

- Every value from 0 through `u64::MAX` round-trips through React without rounding.
- Undo followed by reroll produces the same next seed, and save/reopen preserves the chosen value.
- A captured take replays with its captured seed even if ordinary project work later changes the current seed.
- Legacy performance origins without a seed retain the project's current seed when restored.
- Seed automation and controller mapping remain future work; this decision covers explicit stopped-state project seed changes only.

# Decision 0025: Fixed-point transparent tension analysis

## Status

Accepted.

## Context

Stage 6 requires an optional tension value built from user-visible musical features. Implementing that value inside the scheduler, React, or a mutation operator would make it difficult to inspect, test, and reuse. An analyzer based on tuned MIDI output would also count pitch bends synthesized only for Scala/MPE playback as controller intensity.

## Decision

Persist a validated `TensionSettings` object in the core Project schema and implement analysis in a focused `liminal-music` crate. The crate consumes the engine's deterministic pre-tuning rendered event stream and reports ten fixed-point 0..1000 feature values, user weights, contributions, sample counts, and descriptions. Tauri and the CLI are adapters over the same function.

Analysis is pure and read-only. The `enabled` flag declares future availability to relationship/evolution rules but does not itself alter music. Future tension-driven operators must explicitly consume the persisted configuration and visible result rather than introduce a parallel score.

## Consequences

- Scores and configuration round-trip without floating-point schema drift.
- Procedural, transformed, and evolved notes are analyzed through the shared evaluator.
- Tuning-generated bends do not inflate controller intensity.
- Legacy version-1 files migrate through Serde defaults.
- Stage 6 motif, harmony, and relationship systems can depend on an inspectable foundation, but are not implied complete by this analyzer.
# ADR 0014: Typed transform catalogue and modular evaluators

## Status

Accepted.

## Context

Stage 3 needs a broad musical transform library without turning the graph evaluator or React editor into a list of unrelated special cases. Every transform must remain serializable, validated before playback, compatible with deterministic parameter patterns, and observable through the same preview, explanation, playback, freeze, and export paths.

## Decision

- Each operation remains an explicit `PatternTransformKind` variant with bounded integer or exact-rational fields. There is no stringly typed runtime dispatch in the engine.
- Pure note-stream algorithms live in focused `liminal-engine/src/transform/catalog.rs` and `musical.rs` modules; graph traversal, branch selection, parameter resolution, provenance composition, and reusable calls remain in the coordinator.
- Frontend names and parameter labels live in one typed `transformCatalog` module. The desktop editor renders groups and fields from this metadata instead of repeating kind checks.
- Stretch/Compress use exact rational scaling; Step Mask and Pitch-Class Mask record removed-event lineage; Flam creates stable derived IDs; Repetition Velocity carries only bounded per-pitch state for one evaluation. Slice Stutter and Density Fill preserve derived/removal lineage, Swing remains exact rational time, and Interval Remap/Legato use bounded local musical context.
- Primary and secondary values use the existing `IntegerParameterPattern` IR. Validation checks the complete possible range and cross-parameter invariants before a project can be committed.

## Consequences

- Preview, playback, MIDI export, reusable graphs, and freeze cannot drift into different musical semantics.
- New catalogue entries have clear schema, validation, pure evaluation, adapter, UI-metadata, test, and documentation touchpoints.
- Existing project files remain migration-safe because the new enum variants add capabilities without changing old serialized variants or defaults.
- PulseScript now compiles its first bounded subset to this same graph IR; future language features extend that IR instead of introducing another evaluator.

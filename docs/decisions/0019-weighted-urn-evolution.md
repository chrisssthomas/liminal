# ADR 0019: Deterministic weighted-urn evolution with fatigue

## Status

Accepted.

## Context

Independent probability rolls can repeat one variation indefinitely and do not remember recent choices. The project brief requires weighted urns, fatigue, recovery, bounded memory, deterministic replay, and visible state so evolving material develops preferences without becoming unrelated randomness.

## Decision

Add a serialized `WeightedUrn` evolution operator containing 2–32 unique integer target values, parallel positive base weights, fatigue and recovery amounts in thousandths, and a seed offset. Values are validated against the target lane's musical bounds.

Runtime weights begin at each base weight multiplied by 1000. Before every selection, each effective weight moves toward its base by the configured recovery fraction. Selection uses one project/lane/operator/cycle-scoped deterministic roll over the effective-weight sum. The selected weight is then reduced by the fatigue fraction, with a floor of one. Runtime weights, recent chosen values, and counters remain bounded and reconstruct from authored data plus absolute cycle; they are not serialized as opaque process state.

The first desktop vertical targets Euclidean pulse count. Its stopped-state command replaces the existing pulse-count evolution for that procedural lane while preserving the evolution ID, enabled state, and phase origin. The editor exposes choices, base weights, fatigue, recovery, seed offset, memory bound, exact cycle inspection, and current effective weights.

## Consequences

- Recently selected densities become temporarily less likely without being forbidden, while unused choices recover predictably.
- Save/reopen, rewind, preview, playback, finite rendering, export, and freeze use the same deterministic evaluator.
- Invalid duplicate choices, mismatched weights, out-of-range values, and invalid seed offsets are rejected transactionally.
- Effective weights are runtime-derived diagnostics; only the compact authored operator is persisted.
- Other evolution targets can reuse the operator without changing its deterministic semantics, but the initial desktop editor intentionally authors pulse-count urns only.

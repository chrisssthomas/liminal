# ADR 0023: Directed evolution trajectories

## Context

The first evolution slice supported accumulation with sparse recovery, a seeded
inertial/home-biased walk, and a weighted urn with fatigue. These cover memory
and controlled stochastic choice, but the product brief also requires directed
movement: approach and retreat, oscillation between bounds, and rise/reset
cycles. Encoding those shapes as ad-hoc UI automation would bypass deterministic
replay, scene reset policy, diagnostics, freeze, and headless rendering.

The evolution evaluator had also begun to mix state orchestration, bounded
history, random-domain construction, and every operator's musical semantics in
one file.

## Decision

Four versioned `EvolutionOperator` variants are stored in project data:

- `ApproachTarget` moves by an authored amount without overshooting its target.
- `RetreatFromTarget` moves away from a target toward the lane bounds; when it
  starts exactly on the target it chooses the side with more available range,
  preferring the upper side on a tie.
- `Oscillate` reflects at explicit lower and upper bounds without dwelling for
  an extra cycle at either endpoint.
- `RiseThenReset` rises by an authored amount and jumps to an explicit reset
  value when the reset threshold is reached.

Every operator has an exact integer cycle interval. Project validation proves
its values against the target lane's legal range before save or playback.
Scene Preserve/Reset, rewind, finite rendering, project reopen, and freeze use
the existing evolution runtime unchanged.

`liminal-evolution/src/operators.rs` now owns operator memory, seeded choice,
and value-transition semantics. `state.rs` owns cycle traversal, bounded
history, sparse-recovery orchestration, snapshots, and lane resolution. The
desktop exposes a typed Directed Trajectory editor instead of serialized JSON.

## Consequences

The same authored trajectory produces the same values during preview, live
playback, headless rendering, reopening, and frozen-take conversion. New
operators can be added without expanding the state machine's orchestration
loop, while cross-operator rules remain visible at that loop boundary.

The trajectory editor currently targets Euclidean pulse count, matching the
existing evolution UI. The schema and evaluator already support the same
operators on other validated integer targets; broader target selection remains
future UI work.

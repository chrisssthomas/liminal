# ADR 0022: Inspectable dynamics and articulation transforms

## Status

Accepted.

## Context

The required catalogue includes accent maps, ghost-note derivation, ties, release shaping, and velocity-dependent articulation. These operations affect more than note-on velocity: they create attacks, remove tied attacks, write release velocity, and reshape duration. Implementing them as display-only tracker commands would bypass graph ordering, provenance, parameter patterns, freeze, and deterministic replay.

## Decision

LIMINAL stores five typed transforms:

- `AccentMap { steps, step_mask }` raises selected cell velocities halfway toward 127 without moving events.
- `GhostDerive { probability_milli, velocity_milli, seed_offset }` makes an independently seeded decision per source/cycle and adds a half-duration, quieter copy with a -20 ms performance offset.
- `TieAdjacent { maximum_gap_milli }` joins overlapping or sufficiently close equal pitches, extending the first note and exposing every absorbed attack as a removal explanation.
- `ReleaseShape { amount_milli }` writes release velocity as a fixed-point ratio of note-on velocity.
- `VelocityArticulation { threshold, gate_milli }` gates duration only when velocity is below the threshold.

All numerical fields use the existing deterministic integer parameter-pattern IR. Accent-mask ranges are validated against every possible step count. Ghost identities and decisions are scoped by project, graph, node, source event, cycle, and seed offset. Tie gaps are exact rational fractions of pattern length; the 20 ms ghost offset is deliberately a performance offset rather than score-time mutation.

## Consequences

Dynamics and articulation remain ordered, explainable graph operations. Ghost notes replay and freeze with stable identities, ties cannot silently erase authored attacks, release velocities reach live MIDI and SMF export through the ordinary event model, and low-velocity articulation can evolve independently from accent generation. Existing projects remain compatible because no prior variant changed.

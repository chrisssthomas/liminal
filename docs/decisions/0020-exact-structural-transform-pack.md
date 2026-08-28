# ADR 0020: Exact structural relationship transforms

## Status

Accepted.

## Context

The required transform library names Crop, polymetric remapping, event redistribution, and interlocking complements as first-class operations. Existing Fragment, Stretch, and Mask nodes could approximate parts of those ideas, but the approximation hid musically important distinctions: Fragment relocates material, Stretch uses a scalar rather than named metric roles, and Mask retains selected cells rather than their complement.

## Decision

LIMINAL stores four explicit typed transforms:

- `Crop { parts, index }` retains attacks in one exact equal region and preserves their authored positions.
- `PolymetricRemap { source_steps, target_steps }` scales starts and durations by the exact rational ratio `target_steps/source_steps`, wrapping attacks into the pattern length.
- `EventRedistribute` stably sorts attacks by exact start and event identity, then places them at `index/event_count` of the pattern while preserving every other note property.
- `InterlockingComplement { steps, step_mask }` retains attacks in cells whose corresponding mask bit is clear.

All arithmetic remains rational. Numerical fields participate in the existing validated integer parameter-pattern IR where applicable. Crop and Interlocking Complement emit removal explanations; surviving operations use the ordinary changed-field provenance path. Preview, playback, freeze, save/reopen, export, reusable graphs, and headless rendering continue to share one evaluator.

## Consequences

The operations are inspectable and have stable semantics rather than being UI aliases for subtly different nodes. Interlocking parts can share the same authored mask without duplicating it inversely by hand. Projects gain new tagged enum variants, while older JSON remains compatible because no existing variant changed.

# Decision 0027: Pure deterministic motif development with explicit identity

## Status

Accepted.

## Context

Stage 6 requires generated phrases to reuse recognisable motifs rather than replace them with unrelated seeded notes. Preview, playback, export, tension analysis, and freeze must not implement separate musical semantics. Motif development also needs enough freedom for fragmentation, answers, ornaments, and cadence while retaining measurable identity and hard pitch constraints.

## Decision

Persist validated motif definitions in `liminal-core`. A motif owns 2–8 attacks represented by anchor-relative intervals, exact rhythm and durations, accents, scale and register constraints, maximum leap, explicit weighted variation operations, a minimum identity threshold, bounded recent memory, and a seed offset.

Implement all variation and selection semantics as pure code in `liminal-music`. The ten operations are exact repeat, transpose, rhythmic displacement, interval scaling, contour remap, fragmentation, completion, answer, ornamental insertion, and cadence adjustment. Each candidate is constrained before scoring. Identity combines source coverage, source order, and ornamental purity; candidates below the persisted threshold are ineligible. Selection exposes identity, base/effective weights, recent occurrence count, attack count, and pitches.

Let `liminal-engine` own stable generated IDs, shared render integration, project-aware preview, late-window replay, and freeze to normal editable notes. Desktop and CLI adapters call those engine APIs. Do not persist opaque runtime history.

## Consequences

- The musical algorithm has no Tauri, React, renderer, MIDI-port, filesystem, or scheduler dependency.
- A new seed changes deterministic choices without changing the authored identity or variation grammar.
- Late-window rendering may replay from cycle zero, trading bounded predictable work for exact equivalence and simpler persisted state.
- Freeze disables the source lane and emits `Frozen` notes, preventing doubled output.
- Authored pattern transform graphs do not implicitly transform a live motif lane; freeze is the explicit bridge into editable/transformed source material.
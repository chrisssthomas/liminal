# ADR 0021: Exact Euclidean, tuplet, and phrase-fill transforms

## Status

Accepted.

## Context

LIMINAL already had a persistent Euclidean source generator and generic Ratchet and Density Fill nodes. The required transform library also calls for Euclidean redistribution, Euclidean accents, arbitrary tuplets, and phrase-boundary fills. Treating these as aliases would lose important behavior: transforms must operate on authored contours, tuplets express `N in the space of M`, and a phrase fill must occupy only the ending region.

## Decision

The graph gains four typed transforms:

- `EuclideanRedistribute { pulses, steps }` sorts the source, places exactly `pulses` attacks on the deterministic Euclidean set, cycles source notes when more pulses are requested, and clips each duration to one output cell.
- `EuclideanAccent { pulses, steps }` preserves every event and raises velocities halfway toward 127 only on the same deterministic Euclidean set.
- `TupletSubdivision { notes, in_space_of }` creates `notes` equal attacks across exactly `in_space_of` source durations.
- `PhraseBoundaryFill { steps, count }` examines the final `count` cells and adds articulated copies only in unoccupied cells.

Pulse/count and step/space fields use the existing independent integer parameter-pattern IR. Validation conservatively proves the complete ranges compatible before save. All generated identities derive from project, graph, node, source, cycle, and copy position. The transforms use exact rational arithmetic and the shared preview/playback/freeze/export evaluator.

## Consequences

Authored pitch, velocity, duration, and articulation contours can acquire mathematically distributed rhythm without becoming unrelated generated material. Tuplets do not depend on display PPQN. Phrase fills remain structurally tied to the phrase boundary and do not duplicate existing attacks. Older projects remain compatible because existing variants are unchanged.

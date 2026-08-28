# ADR 0010: Exact polymetric scene boundaries and explicit evolution policy

Status: accepted.

## Context

A global scene switch needs one unambiguous musical instant. Beat and bar quantization cannot express the point where active patterns of different rational lengths all return to phase zero. Rounding a custom quantum to the scheduler's normal look-ahead window can also apply the old scene past the requested point or omit events on the new boundary. Evolution memory adds a separate choice: changing patterns must not silently decide whether accumulated state continues.

## Decision

`LaunchQuantization` supports Immediate, sixteenth-note Step, Beat, Bar, fixed Bars, CommonPatternBoundary, and a positive custom `MusicalTime`. The engine calculates the common period of every unmuted active pattern as the exact rational LCM:

```text
common numerator   = lcm(all normalized numerators)
common denominator = gcd(all normalized denominators)
```

The next boundary is an exact ceiling multiple of that interval. Arithmetic is checked and returns an error on overflow or non-positive input. For example, patterns of 15, 16, and 21 sixteenth notes have lengths 15/4, 16/4, and 21/4 beats; their common period is 420 beats.

The native scheduler owns boundary planning because its project clone is authoritative for what is currently sounding. If a target falls inside the ordinary look-ahead window, that window is split at the exact rational target. The old scene renders only to the target; the worker wakes there, releases active notes, applies the scene, and begins the new render window at the target.

Each scene stores an `EvolutionStatePolicy`: Preserve is the migration/default behavior, while Reset sets targeted evolution definitions' phase origin to the exact launch cycle. Live playback, captured performance replay, finite freeze, and MIDI export call the same time-aware scene activation path.

A bounded live-status snapshot exposes scheduler position, active scene, earliest pending scene, exact target, quantum, and state policy. The UI reads this snapshot; it does not predict transport time itself.

## Consequences

Very different coprime pattern lengths can intentionally produce a long wait. The UI shows the exact target rather than disguising it as a bar launch. Muted tracks do not extend the common period. Existing project scenes preserve evolution because the new field has a Serde default and a migration test. Custom rational launches remain exact even when they do not align with a sixteenth-note scheduling window.
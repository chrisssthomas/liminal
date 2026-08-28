# ADR 0011: Phrase-coherent density and bounded no-repeat choice

## Status

Accepted.

## Context

A cycle-seeded thinning transform produces useful variation, but changing the probability on the next cycle also changes every event's random rank. A rising probability therefore cannot guarantee that material develops by addition; it can replace one subset with another. Scenario B requires a recognisable motif to increase in density while retaining identity, and its fragment selector must avoid immediate repeats without unbounded mutable history or sequential warm-up.

Maximum-leap enforcement must also compose with scale quantization. Clamping raw semitones after quantization can create notes outside the selected pitch collection.

## Decision

Add three typed IR operations:

1. ShuffledBag is a numerical parameter pattern containing 2–256 unique values and a seed offset. Each deterministic bag fixes a seeded anchor as its first item and shuffles the remaining items. Because the last item cannot equal the unique anchor, bag boundaries cannot repeat. Under an Every condition, its evaluation index is the count of eligible applications, so bypassed cycles do not consume choices.
2. PhraseDensity assigns each candidate event one stable seeded rank for a bounded phrase of 1–256 cycles. Probability parameter automation compares against that stable rank, making a rising threshold retain a monotonic superset. A new phrase deliberately derives new ranks.
3. LimitLeap processes exact start/ID order and resolves each note to the nearest octave-equivalent pitch within the configured interval of the previous resolved pitch. It preserves pitch class, reports impossible MIDI-boundary constraints, and remains bounded by the note count and MIDI's 128-note range.

Preview, playback, export, explanations, and freeze continue to use the same engine evaluator. Pattern-cycle freeze is exposed as a headless engine API; Tauri no longer duplicates the mutation.

## Consequences

- Controlled density growth preserves recognisable event identity within a phrase.
- No-repeat choices support random-access preview and deterministic replay without retaining unbounded history.
- Scale Quantize followed by Maximum Leap cannot introduce an out-of-scale pitch.
- Shuffled bags require unique values and at least two choices.
- Maximum Leap uses deterministic ID order for simultaneous notes and may reject an impossible constraint near MIDI boundaries.
- Phrase boundaries intentionally permit a new density ranking; stateful cross-phrase memory remains the evolution engine's responsibility.
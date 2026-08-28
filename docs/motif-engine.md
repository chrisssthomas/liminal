# Motif development engine

LIMINAL motif lanes turn a recognisable 2–8-attack musical identity into deterministic, evolving phrases. A lane belongs to one track and pattern. Its authored identity contains an anchor pitch, relative semitone intervals, exact rational attack times and durations, accents, a scale mask, register bounds, and a hard maximum leap. Variation never silently replaces that identity: every candidate receives a visible 0–1000 identity score and candidates below the configured minimum are excluded.

The motif runtime is pure and seed-scoped. Preview, live playback, finite rendering, tension analysis, MIDI export, save/reopen, and freeze all use the same engine path.

## Desktop workflow

1. Stop transport and select the target track/pattern.
2. In **MOTIF ENGINE**, enter the anchor pitch and interval list. Four attacks use three intervals, for example `2, -1, 4`.
3. Enter one rational rhythm position per attack, such as `0/1, 1/4, 1/2, 3/4`.
4. Enter either one duration (reused for all attacks) or one duration per attack, plus one MIDI accent per attack.
5. Set the 12-bit scale mask, note range, and maximum adjacent leap. The default mask `2741` is the major-scale pitch-class set.
6. Configure the variation grammar. **Statement / exact repeat** is mandatory; use positive integer weights to shape selection.
7. Set **MIN IDENTITY**, memory, repeat penalty, seed offset, and MIDI channel, then press **CREATE MOTIF** or **UPDATE MOTIF**.
8. Use **PREVIEW CYCLE** to inspect the selected operation, generated attacks, identity, pitches, effective weights, and recent-history counts.
9. Use **FREEZE TO NOTES** to make one cycle ordinary editable `Frozen` notes and disable the live lane, avoiding doubled playback.

Changes are validated transactionally. An invalid rhythm, missing exact repeat, duplicate ID, impossible range, out-of-pattern attack, or malformed operation leaves the existing project unchanged.

## Variation grammar

| Operation | Arguments in desktop | Effect |
| --- | --- | --- |
| `exact_repeat` | none | Repeats the authored identity exactly. |
| `transpose` | semitones | Moves the contour, then re-applies scale/range/leap constraints. |
| `rhythmic_displacement` | rational offset | Rotates attack time within the pattern cycle. |
| `interval_scale` | ratio, for example `3/2` | Compresses or expands intervals around the anchor. |
| `contour_remap` | semitone span | Maps the contour into a new bounded vertical span. |
| `fragment` | start, count | Selects a contiguous identity fragment. |
| `completion` | count | Keeps the opening attacks and restores a completion from the identity. |
| `answer` | transpose, invert | Creates a transposed optional contour inversion. |
| `ornament_insertion` | every, interval | Inserts constrained passing attacks without discarding source attacks. |
| `cadence_adjustment` | pitch class | Pulls the final attack toward an explicit pitch class. |

All operations pass through the same scale-mask, MIDI-range, maximum-leap, time, duration, and identity checks. The candidate diagnostics show the post-constraint pitches actually used for selection.

## Determinism and memory

A cycle choice is derived from project seed, lane ID, cycle, and lane seed offset. Selection uses integer weights only. The recent-history penalty is bounded by `recent_history_capacity`; resolving a later window reconstructs the same history from cycle zero. Reopening a project or rendering only a late window therefore produces the same notes as filtering a full render.

Changing the project seed changes eligible details and selection order. It does not change the persisted motif identity, operation grammar, or constraints. Keeping a meaningful exact-repeat weight and a non-trivial minimum identity makes repetition audible without producing a mechanical loop.

## CLI

Preview a cycle as diagnostic JSON:

```powershell
cargo run -p liminal-cli -- preview-motif project.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- preview-motif project.json --lane-id 1 --cycle 12 --output motif.json
```

Freeze one cycle into a new project:

```powershell
cargo run -p liminal-cli -- freeze-motif project.json frozen.json --lane-id 1 --cycle 12
```

Enabled lanes are evaluated automatically by normal render/export/play commands:

```powershell
cargo run -p liminal-cli -- render project.json --bars 16
cargo run -p liminal-cli -- export-midi project.json motif.mid --bars 16
```

## Musical guidance

For a living Aphex-adjacent polyphonic context, avoid making every operation a clocked gate. Start with an asymmetric rhythm, give exact repeat and answer meaningful weights, use fragments as punctuation, and keep ornaments relatively rare. A memory capacity of 4–8 with a 150–350 repeat penalty usually produces recurrence without a fixed 16th-note pulse. Use the tension analyzer next to the motif preview to compare density, register, interval size, dissonance, and phrase instability on the actual generated cycle.

Motif lanes generate notes alongside authored/transformed pattern notes. If you want a motif result to become source material for manual editing or a transform graph, freeze it first.
# Transparent tension model

LIMINAL's tension model is an inspectable analysis layer. It does not classify emotion, select a style, or change MIDI events by itself. For a selected track and active-pattern cycle it reads the same deterministic pre-tuning render used by the engine and returns ten normalized feature values, their user weights, their weighted contributions, sample counts, and plain-language evidence.

## Workflow

1. Select a track and set **PREVIEW CYCLE** in the pattern graph inspector.
2. In **TRANSPARENT TENSION**, configure the harmony reference and feature weights.
3. Press **APPLY WEIGHTS** while transport is stopped. The edit is validated, undoable, and autosaved when the project has a path.
4. Press **ANALYZE CYCLE**. Analysis is read-only and may be repeated at any cycle without advancing evolution state.
5. Inspect the total score and every feature row. A row shows normalized value x configured weight = contribution, followed by its evidence and sample count.

**ENABLE MODEL** records whether later relationship/evolution rules may consume the score. In the current vertical slice it does not silently connect the score to a mutation; analysis remains read-only whether the flag is enabled or disabled.

## Configuration

All values are persisted as integers. There are no floating-point score fields in project files.

- **Harmony root** is a MIDI pitch class from 0 to 11.
- **Pitch-class mask** is a non-zero 12-bit collection relative to the root. Decimal `2741` is the default major collection; the UI also shows its 12-bit representation.
- **Density saturation** is the attack count that normalizes density to 100%.
- **Phrase cycles** chooses how far back the phrase-instability comparison looks.
- Every feature weight is between 0 and 1000. At least one weight must be non-zero. Weights do not need to sum to 1000 because the analyzer divides by their actual total.

The total is:

```text
score = sum(featureValue x featureWeight) / sum(featureWeight)
```

Every feature value and the total are clamped to the fixed-point range 0..1000, displayed as 0.0%..100.0%.

## Feature definitions

| Feature | Normalization and visible evidence |
| --- | --- |
| Density | Note attacks divided by the configured saturation reference. |
| Syncopation | Mean metrical displacement: beat=0, eighth=500, sixteenth=750, other exact positions=1000. Rational positions are tested without converting to floating point. |
| Average velocity | Mean note-on velocity divided by MIDI 127. |
| Register | Mean MIDI note number divided by 127. |
| Dissonance | Mean circular semitone distance to the nearest enabled harmony pitch class, saturated at six semitones. |
| Chromatic alteration | Fraction of attacks outside the configured harmony pitch classes. |
| Interval size | Mean successive attack interval, saturated at 12 semitones. |
| Event-rate acceleration | Absolute attack-count change from the preceding cycle divided by the density reference. |
| Phrase instability | Jaccard distance between exact `(rational onset, pitch)` signatures at the current cycle and the same phrase position `phrase_cycles` earlier. It is zero until a complete comparison distance exists. |
| Controller intensity | Mean authored CC, channel/poly pressure, and pitch-bend distance from centre, normalized to 127. Program changes are not continuous intensity. |

Analysis uses the untuned render stream so pitch bends generated solely to realise Scala/MPE notes do not masquerade as authored controller tension. Generated procedural notes, transform output, and resolved stateful evolution are included because they are part of the audible cycle. Muted tracks correctly analyze as silence.

## Determinism and safety

- The analyzer never mutates the Project, scheduler, evolution runtime, or performance capture.
- Tauri clones the Project and releases the application-state lock before analysis.
- Project validation bounds harmony, phrase, density, and weight fields before save or playback.
- Legacy version-1 projects without a `tension` object receive documented defaults.
- Reopening a project and analyzing the same track/cycle produces an identical report.
- Analysis has no filesystem, MIDI-port, native-clock, or UI dependency; only the CLI wrapper optionally writes its JSON report.

## Headless report

```powershell
cargo run -p liminal-cli -- analyze-tension project.json --track-id 3 --cycle 12
cargo run -p liminal-cli -- analyze-tension project.json --track-id 3 --cycle 12 --output tension.json
```

The command loads and validates the project, emits the same serialized report as the desktop, and does not save or alter the source project.

## Current boundary

This milestone implements the transparent analyzer required by Stage 6. Direct tension-driven mutations, combined multi-track tension, harmony progression generation, motif generation, voice leading, drum-role generation, and cross-track relationship rules remain separate explicit systems still to be implemented. They must consume this visible score through validated configuration rather than recomputing a hidden alternative.
# LIMINAL project file format

LIMINAL projects are UTF-8 JSON documents. The current `schema_version` is `1`. Files should be written through LIMINAL rather than edited by hand: the application validates cross-references, ranges, graph topology, routing, tuning, and timing before accepting a project.

## Compatibility and migration

- `schema_version` is mandatory. A version newer than the running application is rejected instead of being guessed at.
- Additive fields marked with defaults can be absent in older version-1 files. Loading fills those defaults and the next save writes the current canonical representation.
- Unknown or invalid references are rejected. IDs and `root_seed` are unsigned 64-bit values; UI adapters transport full-width event IDs and the project seed as decimal strings to avoid JavaScript precision loss.
- Saves use a temporary file plus atomic replacement, with a recovery sidecar retained for interrupted-write recovery.

## Exact musical time

Every musical position, duration, loop endpoint, pattern length, and custom launch interval is a reduced rational number in beats:

```json
{ "numerator": 7, "denominator": 12 }
```

The denominator must be positive. Durations, pattern lengths, and custom launch intervals must also be greater than zero. Keeping time rational means tuplets and polymeters do not accumulate floating-point drift.

## Top-level project

The top-level object contains:

| Field | Meaning |
| --- | --- |
| `schema_version` | File schema discriminator; currently `1`. |
| `name`, `root_seed` | Project identity and deterministic root seed. |
| `tempo_bpm` | Playback tempo. Musical event time remains rational. |
| `loop_start`, `loop_end` | Exact loop range. |
| `tuning` | Project Scala/KBM tuning definition. |
| `tracks` | Track, route, pattern, and optional tuning-override data. |
| `scenes`, `active_scene` | Scene slots and current scene. |
| `performance`, `performance_origin`, `performance_replay_enabled` | Captured performance take and replay state. |
| `procedural_lanes`, `evolution_lanes`, `harmony_lanes`, `motif_lanes` | Generative definitions, deterministic phase, explicit chord/voice-leading graphs, and identity-scored motif grammar. |
| `controller_mappings` | Versioned native MIDI-controller assignments. |
| `tension` | Transparent fixed-point tension configuration and feature weights. |
| `pattern_transforms`, `reusable_transform_graphs` | Ordered per-pattern and reusable transform graphs. |
| `send_midi_clock`, `midi_clock_destination`, `midi_clock_slave`, `link` | Synchronization configuration. |

## Tracks, patterns, and events

A track owns a stable `id`, display `name`, `muted` state, MIDI `route`, `active_pattern`, `patterns`, and optional `tuning_override`. A route records destination name, optional channel override, latency compensation in microseconds, and tuning-output mode.

A pattern owns an `id`, name, exact positive `length`, deterministic `seed`, and an event array. On save, events are canonicalized by start time and event ID.

Events use externally tagged variants such as `Note`, `ControlChange`, `PitchBend`, `ChannelPressure`, `PolyPressure`, and `ProgramChange`. All carry a stable ID, exact start, channel, signed microtiming offset, and provenance. Notes additionally carry exact duration, pitch, attack velocity, and optional release velocity.

Provenance is one of `Authored`, `Recorded`, `Generated`, `Transformed`, `Frozen`, or `Imported`.

## Scenes and launch quantization

A scene contains an ID, name, track-to-pattern `slots`, and an `evolution_policy`:

- `Preserve` keeps each targeted evolution lane's phase.
- `Reset` aligns targeted evolution phases to the scene's actual launch time.

Launch quantization is serialized as one of the unit variants `Immediate`, `Step`, `Beat`, `Bar`, or `CommonPatternBoundary`, or as a data variant:

```json
{ "Bars": 2 }
```

```json
{ "Custom": { "numerator": 7, "denominator": 12 } }
```

`CommonPatternBoundary` uses the exact least-common boundary of all unmuted active pattern lengths. A 15/16/21-step polymeter therefore meets after 420 beats when each step is a quarter beat.

## Transparent tension configuration

`tension` stores configuration, not a cached or opaque score:

```json
{
  "enabled": false,
  "harmony_root": 0,
  "harmony_pitch_class_mask": 2741,
  "density_reference": 16,
  "phrase_cycles": 4,
  "weights": {
    "density": 180,
    "syncopation": 120,
    "average_velocity": 100,
    "register": 80,
    "dissonance": 150,
    "chromatic_alteration": 100,
    "interval_size": 90,
    "event_rate_acceleration": 70,
    "phrase_instability": 60,
    "controller_intensity": 50
  }
}
```

The harmony root must be 0..11, the pitch-class mask must be a non-zero 12-bit value, density/phrase bounds must be 1..256, and each weight must be 0..1000 with at least one non-zero weight. Reports are always recomputed from deterministic rendered material and are not serialized. Older version-1 files without this field receive the defaults above. See the [tension-model reference](tension-model.md) for the exact feature definitions.
## Harmony lanes

harmony_lanes stores enabled deterministic graph generators. Each lane targets one existing track/pattern, owns 2..32 explicit chord definitions and 1..64 directed weighted transitions, starts at initial_chord, and resolves 1..16 changes per pattern cycle. The tension_curve contains either one 0..1000 value or one value per change. Recent-history capacity/penalty and the full-width seed_offset make repetition shaping explicit and replayable.

Each chord stores a stable lane-local ID, display symbol, root pitch class, non-zero 12-bit pitch-class mask, optional slash-bass pitch class, and intrinsic tension. Each transition stores source/target IDs, positive weight, and an inclusive eligible tension range. Every chord requires an outgoing edge.

voice_leading stores 1..8 voices, MIDI range, adjacent spacing bounds, preferred maximum leap, movement/leap/common-tone/parallel/root-doubling/bass-motion terms, and exactly one optional pin per voice. Generated runtime choices and recent history are derived, not serialized. Older files without harmony_lanes receive an empty list.

## Motif lanes

`motif_lanes` stores deterministic 2–8-attack identities attached to existing track/pattern targets. `anchor_pitch` plus `intervals` defines relative contour; `rhythm`, `durations`, and `accents` define exact timing, articulation, and emphasis. A duration array may contain one reusable duration or one duration per attack. Rhythm and accent arrays must contain exactly one entry per attack.

`scale_root`, a non-zero 12-bit `scale_pitch_class_mask`, `lowest_note`, `highest_note`, and `maximum_leap` bound every generated candidate. `variations` contains 1..32 stable lane-local IDs, names, positive weights, and one of the ten typed operations documented in the [motif-engine reference](motif-engine.md). An `ExactRepeat` variation is mandatory. `minimum_identity_milli` is 100..1000; bounded recent-history capacity/penalty and full-width `seed_offset` make recurrence shaping deterministic and inspectable.

Runtime choices, effective weights, identity diagnostics, and recent history are derived rather than serialized. Older files without `motif_lanes` receive an empty list.
## Determinism and runtime state

Procedural output is derived from persisted IDs, seeds, cycle numbers, definitions, and captured actions. Do not regenerate IDs when rearranging JSON: identity is part of the deterministic seed domain. Evolution lanes also persist `phase_offset_cycles`; changing it intentionally changes subsequent stateful output. A `WeightedUrn` evolution operator persists unique integer `values`, parallel positive base `weights`, `fatigue_milli`, `recovery_milli`, and `seed_offset`. Transform parameters may persist `WeightedChoice` with integer `values`, one positive `weights` entry per value, and a seed offset; this is the graph IR emitted by PulseScript `choose(...)`. Directed trajectory operators persist their exact integer cadence plus target, bounds, or reset values as applicable. Effective urn weights, weighted selections, oscillation direction, and choice/value history are runtime-derived and therefore absent from project JSON. The initial PulseScript source document is not embedded in the project; its compiled visual graph is persisted normally.

Performance events store exact rational time and a `SceneLaunch`, `MacroMovement`, or `TrackMute` action. `performance_origin` records the optional captured root seed plus the patterns, macros, mutes, and active scene from which replay begins. Legacy origins without `root_seed` leave the current project seed unchanged.

## Transform graphs

`pattern_transforms` select a track and pattern and contain ordered nodes. Each node has a stable ID, enabled flag, input edge, condition, optional primary and secondary numerical parameter patterns, and a typed transform kind. Inputs may use the previous node, source events, a named earlier node, or a merge of earlier nodes. Cycles, missing references, and invalid parameter ranges are rejected.

Reusable graphs have their own stable graph ID and may be applied by transform nodes. LIMINAL bounds reusable nesting and rejects recursive graph cycles.

## Safe manual inspection

For diagnostics, copy the project before editing it. Preserve numeric IDs exactly, use rational time objects rather than decimals, keep referenced track/pattern/scene/lane IDs valid, and let LIMINAL load and validate the edited copy before replacing the original. A valid JSON document can still be an invalid LIMINAL project when a cross-reference or musical invariant is broken.

See the [user guide](user-guide.md) for normal workflows and the [architecture overview](architecture/overview.md) for the runtime boundaries around this persisted model.
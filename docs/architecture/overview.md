# Architecture overview

The musical domain is independent of Tauri and React.

~~~text
liminal-import ------ SMF Type 0/1 -> validated editable Project
    |
liminal-time
    |
liminal-core -------- project schema, IDs, routes, scenes, transform definitions
    |
liminal-tuning ----- Scala parsing, fixed-point pitch resolution, channel allocation
    | \
    |  +-- liminal-evolution -- deterministic bounded cross-cycle state
    |  +-- liminal-control --- MIDI bytes + persisted mappings -> typed actions
    |
liminal-music ------- pure tension + harmony/voice-leading + motif-development algorithms
    |
liminal-engine ------ deterministic render/take freeze, transforms, persistence, transport
    |
    +-- liminal-export -- rendered Project -> Type 1 SMF
    |
liminal-midi -------- native Windows MIDI I/O and short-window scheduler
    |
liminal-link -------- isolated official Ableton Link adapter
    |
Tauri command adapter <-> strict TypeScript desktop UI

liminal-cli --------- headless import, render, export, tension/harmony/motif inspection, harmony/motif freeze, playback, ports, loopback, Link probe
~~~

## Internal module boundaries

Crate roots are deliberately thin public facades. Downstream crates continue to import stable names from `liminal_core` and `liminal_engine`; implementation files remain private unless a type is intentionally part of that API.

- `liminal-core`: `model` owns the serialized project schema, `validation` owns structural and cross-reference invariants, and `seed` owns deterministic scoped seed derivation.
- `liminal-tuning`: owns bounded SCL/KBM parsing, fixed-point persisted tuning data, deterministic pitch/bend resolution, and stable channel-per-note/MPE allocation. It has no scheduler, UI, file-system, or platform dependency.
- `liminal-evolution`: `state` owns deterministic cycle traversal, bounded history, rewind/replay, sparse-recovery orchestration, and typed per-generator target values; `operators` owns transition semantics, operator-local memory, and seeded choice domains for accumulation, random walks, weighted urns, directed approach/retreat, bounded oscillation, and rise/reset. The crate has no scheduler, UI, or platform dependency.
- `liminal-script`: separate bounded lexer, parser, and compiler modules turn safe text pipelines, pure named definitions, typed conditions, and seeded weighted choices into the same validated transform-node IR used by the visual graph. It has no filesystem, network, MIDI, scheduler, clock, or Tauri dependency.
- `liminal-music`: owns pure deterministic musical-coherence algorithms. `tension` analyzes engine-independent material into fixed-point feature values, configured weights, contributions, evidence, and sample counts. `harmony` owns weighted directed-graph traversal, bounded recent memory, candidate diagnostics, and beam-search polyphonic voice leading; `motif` owns ten constrained development operations, explicit identity scoring, weighted selection, bounded anti-repeat memory, and rewind/replay. It has no engine, scheduler, port, UI, filesystem, or mutation dependency.
- `liminal-import`: parses untrusted Type 0/1 metrical SMF data, pairs notes, reports recoveries, and constructs a validated editable Project. It has no Tauri, scheduler, or native MIDI dependency.
- `liminal-control`: is a platform-neutral, stateful edge evaluator for learned MIDI CC and Note sources. It turns validated project mappings into typed probability, quantized-scene, and track-mute actions without opening ports, scheduling MIDI, touching disk, or knowing about React.
- `liminal-engine`: `transform` coordinates the pure graph evaluator and its `catalog` and `musical` modules own focused note-stream algorithms; `harmony` adapts pure graph/voicing results into stable generated/frozen note events; `motif` adapts pure motif cycles into stable generated/frozen note events; `analysis` adapts shared pre-tuning render material into the pure tension API; `render` turns evaluated notes, procedural/harmony/motif lanes, and captured actions into ordered finite takes; `take` reconstructs editable Frozen timeline patterns; `transport` owns transport/note-ledger safety; `persistence` owns atomic project storage; and `event`, `error`, and `time_math` contain shared primitives.
- `liminal-midi`: `port` owns discovery and native output connections, `clock` owns external-clock state, `input` owns bounded native input monitoring and its stable-ID reconnect worker, `reconnect` owns the bounded off-scheduler output connection worker, `routing` owns startup-tolerant multi-destination delivery and route/note state, `playback/recovery` owns route-return safety and Clock resynchronization, `diagnostics` owns timing/report DTOs, and `playback` owns the scheduler session and worker.
- `src-tauri`: `lib` is the thin crate facade; `app` owns runtime construction and auditable command registration. Domain handlers are grouped into controller, tuning, MIDI/recording, notes/history, expression, transforms, procedural/evolution, project/scene, performance timeline, seed control, PulseScript, harmony, motif, transparent tension, import, transport, and settings modules. `runtime_state`, `project_state`, `ui_dto`, and `ui` separately own lifetimes, validated transactional commits, serialized adapter shapes, and projection. React keeps `LiminalDesktop` as an orchestration container; DTO contracts, lossless seed control, expression metadata, rational-time input, tracker editing, shared-event step-grid editing, route health, tuning, scenes, structured performance-timeline editing, parameter-pattern editing, PulseScript, motif development, transparent tension analysis, and typed transform-catalog metadata live in focused feature modules with typed callback boundaries.
- Large unit suites live in dedicated `tests.rs` modules so production facades remain readable while private invariants stay testable.

Internal command functions use crate-scoped visibility and the Tauri handler table uses module-qualified names. Musical semantics do not move into the adapter layer.

## State boundaries

- Authored state lives in versioned Project data: patterns, notes, typed channel-expression events, scenes, routing, controller mappings, graphs, procedural, evolution, harmony and motif lanes, transparent tension configuration, explicit harmony graphs/voice-leading costs, and performance takes.
- Tracker and Grid are projections over the same rational NoteEvent collection. The Grid derives exact cells from pattern length and sends validated Rust commands; it does not persist a parallel quantized representation.
- Imported SMF material enters that same event model with exact rational positions and `Imported` provenance; no parallel MIDI-file editor model is retained.
- Procedural definitions remain serialized; playback does not replace them with baked notes.
- Evolution definitions carry explicit value bounds, history capacity, operator parameters, enabled state, and phase origin. Weighted urns persist unique choices, base weights, fatigue/recovery ratios, and a scoped seed offset; current effective weights and history are reconstructed deterministically and never serialized as opaque process state.
- Performance origin, its optional captured root seed, and rational-time actions reproduce scene, macro, and track-mute decisions. The structured editor changes this single Project-owned list through typed, validated transactions; list indices are adapter selections only and each refreshed projection reflects the exact-time sort.
- Scene launches use engine-owned exact rational boundary planning. The MIDI worker publishes bounded live position/pending/active state, and scene evolution reset is applied through the same time-aware project transition used by replay and export.
- Runtime-only state includes controller edge/toggle state, learn arming, the reconnecting input slot and its preserved fan-out queues, bounded scheduler/output-reconnect queues, per-route connection state and counters, active-note ledgers, input monitors, Link sessions, Clock trackers, and diagnostic rings.
- Freeze explicitly turns evaluated procedural, transformed, or finite performance-take note/expression output into editable events with Frozen provenance while subtracting route latency before storage.

## Evaluation and scheduling

For each rolling scheduling window:

1. Select each active track pattern from an immutable project snapshot.
2. Evaluate its ordered pattern-transform graph for the current cycle.
3. Resolve stateful evolution targets for the cycle using scoped seeds, bounded operator memory, and bounded diagnostic history.
4. Evaluate persistent procedural lanes using those resolved pulse, probability, and ratchet values.
5. Resolve enabled harmony lanes through their explicit weighted graph, tension curve, bounded history, and voice-leading cost model.
6. Resolve enabled motif lanes through constrained identity-scored variation and bounded deterministic history.
7. Resolve track channel and latency routing.
8. Sort note-off, note-on, Control Change, Pitch Bend, pressure, and Program Change messages deterministically by rational time, microtiming, kind, route, and MIDI data; source identity is the final stable tie-breaker.
9. Convert rational musical time to monotonic host offsets.
10. Send through one native connection per distinct destination.
11. Record scheduled and actual send time in a bounded diagnostic ring.

Transparent tension analysis runs outside this scheduling path. It clones a validated Project, uses the same pre-tuning rendered material for a requested track/cycle, and returns read-only diagnostics; no tension score silently changes an event.

Router construction records unavailable configured outputs as reconnecting slots and submits one bounded background job per missing endpoint, so partial or total startup outage does not reject transport. The scheduler thread performs no UI or disk work. Commands arrive through bounded channels. Stop and route recovery use a route-aware active-note ledger, tracked note-offs, and CC 123. Application Panic uses a bounded request/reply command: it releases that ledger, clears tuning ownership, then broadcasts sustain/sound/controller/note resets and centred bend across all channels and configured routes. The stopped command uses the same isolated per-destination broadcast directly.

Controller input follows the same real-time boundary. The native MIDI callback only clones each short packet into bounded Clock, recording/UI, and controller queues. A background controller worker evaluates mappings independently of React repainting and sends nonblocking scheduler commands for live probability, quantized scene launch, and track mute. Muting recovers that track's active notes. Actions applied during playback enter the same rational-time performance capture used for replay and finite-take freeze; stopped-state edits use coalesced autosave. Queue drops and the latest action/error remain visible as diagnostics.

## Transform graph

PatternTransformGraph stores a track/pattern target and an ordered list of typed nodes. Each node has:

- a stable ID;
- enabled/bypassed state;
- an Always, Cycle-Modulo, or Seeded condition;
- optional independent primary and secondary serializable integer parameter patterns;
- one serializable transform definition.

The evaluator is pure for project seed, pattern, graph, and cycle. Constant, finite/looped Sequence, Seeded Range, Shuffled Bag, Seeded Weighted Choice, Linear Ramp, and Triangle LFO share one bounded integer parameter IR. Primary and secondary slots evaluate independently with distinct seeded domains, and validation proves their full ranges and cross-slot invariants before playback. That IR is deliberately independent of React and is the serialization/evaluation layer that the visual editor and PulseScript compiler target instead of implementing separate musical semantics. Repeat, Slice Stutter, Ratchet, Density Fill, and Flam derive stable event IDs from project/graph/node/source/cycle/copy scope. The evaluator returns the note stream, one TransformTrace per node, one EventExplanation per surviving note, and explicit removal explanations for Slice Stutter, Fragment, Step Mask, Pitch-Class Mask, and Seeded Thin decisions. Explanations preserve authored source identity through derived Repeat/Ratchet IDs and reusable-call boundaries, with input/output IDs, resolved values, and field-level changes. Removal provenance is accumulated across evaluated branches rather than inferred from final output differences, so branch selection is not mislabeled as filtering. Preview, playback, MIDI export, and freeze call this same implementation.

The current graph is a bounded acyclic dataflow graph. Each ordered node consumes the previous result, authored source, one earlier node, or a deterministic merge of 2–8 earlier nodes; backward-only references make cycles structurally invalid, and the final node is the graph output. Named reusable subgraphs are stored once in the Project and invoked by stable graph ID. Calls may nest to eight levels; validation rejects missing targets, cycles, invalid internal branch references, and duplicate global node identities. Save/update operations clone definitions with fresh node IDs and remap internal edges, while nested evaluation composes existing authored lineage with call-boundary and internal-node explanations.

## Clock ownership

Internal, Ableton Link, MIDI Clock master, and external MIDI Clock follower are mutually constrained in project validation.

- Link uses the official native engine and a 20 ms coordinator monitor.
- MIDI Clock master emits Start, 24 PPQN Clock, and Stop to a dedicated or planned destination set.
- External Clock input copies callback bytes into a bounded queue; a worker parses Clock, Start, Continue, Stop, and Song Position Pointer. A native monitor applies synchronized tempo and transport to an armed scheduler.

## Persistence and UI

Tauri commands clone and validate candidate projects, append a bounded undo snapshot, atomically replace live state, and autosave when a path exists. Performance-timeline and stopped-state seed commands use that same commit path and are rejected while transport or MIDI recording owns the live timeline. Save uses a temporary file plus backup recovery. Schema additions use Serde defaults and migration tests.

React receives immutable summaries and sends commands. Focused PulseScript, harmony/voice-leading, motif-development, and transparent-tension components keep language editing and musical diagnostics outside the orchestration container. It contains display and interaction state only; musical and evolution evaluation is not duplicated in TypeScript. Its evolution inspector requests a typed cycle snapshot, and reset/preserve actions edit the persisted definition through the same transactional boundary. Full-width Rust event IDs cross JSON as decimal strings so JavaScript never rounds derived identities.
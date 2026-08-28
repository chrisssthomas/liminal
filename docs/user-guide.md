# LIMINAL usage guide
Start with the [getting-started guide](getting-started.md) for the shortest first-run and Ableton path, and [updating LIMINAL](updating.md) for in-place installer upgrades.

The Windows MSI and NSIS installers include this guide together with the Ableton Live setup, transform, PulseScript, harmony/voice-leading, motif, role-aware rhythm, cross-track relationship, tension-model, project-format, timing-diagnostic, stuck-note troubleshooting, implementation-status, licence, and third-party-notice references in the installed application resources. The standalone EXE remains portable; keep the repository `docs` folder beside your development checkout for the same references.

LIMINAL is developed from Ubuntu WSL and built as a native Windows application so it can use the same MIDI ports as Ableton Live.

## Develop in Ubuntu WSL

```sh
cd /mnt/c/Users/nikea/Documents/Coproduction/liminal
bash scripts/check-wsl          # Linux UI/core tests and strict Clippy
bash scripts/from-wsl check     # Native Windows compile
bash scripts/from-wsl test      # Native Windows UI, tests, and Clippy
bash scripts/from-wsl dev       # Launch native Windows app
bash scripts/from-wsl bundle    # EXE, MSI, and NSIS installers
bash scripts/from-wsl install   # Install or upgrade the generated MSI
```

The Windows commands still originate in Ubuntu. The wrapper deliberately invokes Windows Node, Rust/MSVC, WebView2, and the Tauri bundler because a Linux binary cannot see Ableton's Windows MIDI ports.

## Start a project

- The example opens with four routed-by-channel tracks, two scenes, polymetric patterns, and an evolving Euclidean hat lane.
- Press **NEW** for an empty Drums/Bass/Harmony/Lead project.
- Save to an absolute path in Documents. After the first Save or Load, edits autosave.
- If a save is interrupted, Load can recover the valid `.bak` sidecar.

## Seeds and deterministic reroll

The header seed is locked project state: LIMINAL never changes it merely because playback loops or the project is reopened. Stop transport, enter any decimal value from `0` through `18446744073709551615`, and press **SET**, or press **REROLL** to derive a deterministic next seed from the current value. Both operations are validated in Rust, undoable, and autosaved after a path is established.

The UI transports the seed as decimal text so JavaScript cannot round a 64-bit value. The seed controls are disabled while **REPLAY CAPTURED ACTIONS** is enabled because a performance take restores the seed captured at its origin. Disable replay before selecting a new working seed; replaying the take will continue to use its recorded seed.

## Route to Ableton

1. Open the native Windows app and confirm **Built-in MIDI Port** reports **Online**. If it reports **Runtime Required**, choose **Open Microsoft Download**, install the matching x64 Windows MIDI Services runtime only if you accept its pre-release/unsigned status, then restart LIMINAL or press **Refresh MIDI Ports**. The same refresh button discovers ordinary MIDI ports added after launch.
2. In Live Settings > Link, Tempo & MIDI, enable **Track** for the `LIMINAL To Live` Input.
3. On four Live MIDI tracks, choose `LIMINAL To Live` as MIDI From and select channels 10, 1, 2, and 3 for Drums, Bass, Harmony, and Lead.
4. Put instruments on the tracks and set Monitor to In (or arm with Auto monitoring).
5. A new LIMINAL project selects its owned endpoint automatically. Saved projects preserve their routes; choose `LIMINAL To Live` and press **ROUTE ALL TRACKS HERE** when updating an older project.
6. Press Start, then Stop. The native scheduler opens every distinct configured destination once; if an output is temporarily absent it arms that route as **RECONNECTING** instead of rejecting Start. Stop tracks and releases active notes per route with note-offs plus CC 123 recovery.

The owned endpoint exists only while LIMINAL runs and is output-only. A third-party MIDI 1.0 loopback remains a supported fallback, and a separate input cable is required when LIMINAL follows Clock sent by Live.

See [Ableton Live setup](ableton-live.md) for Clock, runtime, and virtual-port details.

## Emergency MIDI Panic

Press the red **PANIC** button whenever a receiving instrument holds a note, sustain state, or bend. It is available during playback and while stopped. During playback LIMINAL first releases every note in its route-aware ownership ledger, then sends Sustain Off, All Sound Off, Reset All Controllers, All Notes Off, and centred Pitch Bend on all 16 channels to every configured native track or Clock destination. Playback remains running after the reset.

The status line reports routes reached, messages sent, and whether any owned notes remain unresolved. A disconnected route is reported without preventing Panic from reaching healthy outputs. Panic is intentionally broader than Stop: do not share a destination with another performance source if its sustained notes or controller state must remain untouched.

## Independent hardware routing

Each track may select its own Windows MIDI output and channel. This supports a
virtual cable to Ableton on one track and USB/DIN hardware on another during the
same playback pass. Muted tracks send no scheduled events, but configured native routes remain open during playback so Panic can reach them. Per-track latency
compensation is applied to scheduled event offsets, and the active-note ledger
keeps route identity so identical notes on different devices are released
independently.

**CLOCK OUTPUT** chooses a dedicated sync destination. Leave it at **All active
track outputs** to broadcast Start/24-PPQN Clock/Stop once to every distinct
active destination, or select a drum machine/clock cable to keep sync isolated.

During playback, **OUTPUT HEALTH** shows every configured destination. **ONLINE** means sends are active; **RECONNECTING** means only that output is temporarily isolated while a bounded background worker opens or reopens it. You may press Start with one or every output missing; healthy routes begin immediately and absent routes join without restarting transport. The counters show recovered connections, dropped packets, and attempts. When an endpoint returns, LIMINAL safely releases notes held in that route ledger before resuming it; healthy routes never stop for another device's failure.

## Tracker, grid and variations

- Select a track and pattern.
- Add or delete notes and typed MIDI expression events: Control Change, 14-bit Pitch Bend, Channel Pressure, Polyphonic Pressure, and Program Change.
- Edit Start and Len as exact fractions such as `1/3`, `7/12`, or `5/4`.
- Edit MIDI note, velocity, and signed microseconds independently. In the expression section, choose the event type before **+ ADD EXPRESSION**. Each row edits exact Start, context-labelled parameters, MIDI channel 1-16, and signed microtiming. Pitch Bend uses its raw 14-bit range 0-16383 with 8192 as centre; other data values use 0-127.
- **DUPLICATE VARIATION** copies the pattern with fresh event identities and `Transformed` provenance.
- Undo and Redo keep a bounded 128-snapshot history.
### Step grid

Press **GRID** to edit the active pattern visually without creating a second pattern format. Existing tracker notes appear as velocity-labelled cells; click an empty cell to add an authored note and click an occupied cell to remove that exact event. Both operations use the same undo/autosave transaction path as tracker edits.

- **STEPS** accepts any value from 1 to 64. Patterns with an integral sixteenth length open naturally: 15/4 beats opens as 15 steps, 4/1 as 16, and 21/4 as 21.
- **LOW NOTE** and **ROWS** choose the visible MIDI pitch range without deleting hidden events. The initial view begins at the active pattern’s lowest authored pitch.
- **VELOCITY** sets newly created cells. Each cell’s exact rational start and duration are shown in the header/readout.
- Changing grid resolution does not quantize or move existing notes. Off-grid notes remain authoritative in the tracker.
- An evaluated transform graph is read-only in both visual projection and tracker. Use **FREEZE THIS CYCLE** before direct cell editing.

## MIDI input recording

1. Choose an Input Monitor port. The input may be temporarily absent: the status shows **RECONNECTING** and the same stable endpoint joins automatically when it returns.
2. Select the destination track and active pattern.
3. Press **RECORD MIDI INPUT** and play.
4. Press **STOP RECORDING**.

Note-on/off pairs plus incoming Control Change, Pitch Bend, Channel Pressure, Polyphonic Pressure, and Program Change messages are converted at 960-PPQN capture resolution into rational project time, marked `Recorded`, committed as one undoable edit, and autosaved when a path is configured. Program Change and Channel Pressure are parsed as their native two-byte MIDI packets.

## Controller mapping and MIDI learn

Controller mappings use the selected **INPUT MONITOR** port and run on a native background worker, so learned controls continue to affect playback when the UI is minimized or repainting slowly. Input hot reconnect preserves the controller tap, UI/recording receiver, and Clock queue rather than rebuilding those consumers.

1. Stop transport, choose an input port, and move the intended hardware control once to confirm the native message counter advances.
2. In **CONTROLLER MAPPING**, choose Probability, Scene Launch, or Track Mute and select its lane, scene, or track. Scene mappings retain the selected launch quantization.
3. For Probability, set the minimum and maximum macro range. Scene Launch uses a rising-edge trigger; Track Mute uses a rising-edge toggle.
4. Enter a useful name, press **ARM MIDI LEARN**, then move a CC or press a note. Learn records the exact MIDI channel by default.
5. Use **OMNI** when the same controller number or note should match on every channel. A mapping can be disabled without deleting it, or removed permanently.

The status shows native input messages, applied actions, bounded-queue drops, and the latest action or error. A positive Note On triggers a note mapping; Note Off or velocity-zero Note On rearms its edge. Absolute CC/Note values scale into the validated probability range and suppress duplicates.

During playback, probability, quantized-scene, and track-mute changes travel through the bounded scheduler command queue. Muting immediately recovers active notes on that track. These actions are captured at musical time and reproduce during performance replay and **FREEZE TAKE**. When stopped, applicable project changes autosave on a short coalesced delay instead of writing from the MIDI callback.

## Scenes and performance

- Click a scene to launch it.
- Choose Immediate, next sixteenth Step, Beat, Bar, 2 Bars, 4 Bars, **Common polymetric boundary**, or a positive custom rational quantum.
- Common polymetric mode waits until every unmuted active pattern returns to phase zero. This is an exact rational LCM, not the longest pattern. For 15-, 16-, and 21-sixteenth patterns the common period is 420 beats, so use the visible waiting target to decide whether that musically long alignment is intended.
- A custom quantum is entered as numerator/denominator in quarter-note beats. A value of `7/12` remains exact even though it falls between the scheduler's normal sixteenth windows.
- Choose **Preserve evolution phase** or **Reset evolution at launch** before **CAPTURE**. Preserve continues accumulated memory. Reset makes the launch cycle local cycle zero for evolution lanes targeted by that scene.
- **CAPTURE** stores the current active-pattern assignment and evolution policy as a new scene.
- While playing, the scene button remains marked Waiting until the native scheduler reaches its target. The status shows current rational position, exact target, quantum, and reset/preserve policy; the active highlight changes only after the launch actually happens.
- The scheduler closes active notes at the switch and records the exact applied musical time. Captured replay, finite freeze, and MIDI export apply the same time-aware scene policy.
- The first non-replay Start captures an origin snapshot of active patterns and probability macros.
- Stop persists scene launches and live macro movements into the project performance log.
- The **PERFORMANCE TIMELINE** is an editable structured action list. **+ SCENE**, **+ PROBABILITY**, and **+ MUTE** add actions at the last event time and capture an origin automatically when the list was empty. Enter an exact rational time, select the action target, edit the probability/mute/scene quantization fields, then press **SAVE**. **DELETE** removes only that indexed action. Editing is deliberately stopped-state only; each valid create, update, or delete is validated in Rust, undoable, and autosaved when the project has a path.
- Enable **REPLAY CAPTURED ACTIONS** to restore the captured origin and reproduce the edited list in the Rust scheduler. Events are always re-sorted by exact rational time after save; custom scene quantization also remains an exact rational value.
- Set **TAKE BARS** and press **FREEZE TAKE** to replay that finite range without waiting in real time and replace each track with one ordinary editable Frozen timeline pattern. Scene, procedural, graph, and performance state is removed from the frozen project; the operation remains undoable. **CLEAR TAKE** removes the origin and actions so the next Start begins a fresh capture.

## Pattern transform graph

1. Select a track and active pattern.
2. Append a structural, rhythm/dynamics, or pitch node.
3. Choose its **INPUT**: Previous Result for a chain, Authored Source to fork, Earlier Node to continue a branch, or Merge Branches to combine 2–8 earlier results. References are backward-only; use **UP** or **DOWN** to change valid saved evaluation order.
4. To reuse the whole graph on other tracks, enter a name and press **SAVE CURRENT GRAPH**. Select that definition on another track and press **APPEND CALL**. **UPDATE FROM CURRENT** replaces the central definition and refreshes every caller.
5. For a node with a primary numeric value, choose Constant, Sequence, Seeded Range, Shuffled Bag / No Repeat, Linear Ramp, or Triangle LFO. Enter list values as comma-separated integers. A shuffled bag requires unique values and advances on each eligible Cycle Modulo application; finite sequences and ramps hold their last value, while **LOOP** restarts them.
6. Choose Every Cycle, Cycle Modulo, or Seeded Condition. For “every fourth cycle,” use period 4 and offset 3.
7. Change **PREVIEW CYCLE** to inspect multi-bar behavior. Each node reports applied/bypassed, input → output event count, changed-event count, and the resolved **VALUE**.
8. Inspect the evaluated notes in the tracker. Derived preview fields are read-only. Press **WHY** beside any evaluated note to see its authored source ID and the exact applied-node chain, including resolved values, identity derivations, and changed fields. When Slice Stutter, Fragment, Step Mask, Pitch-Class Mask, or Seeded Thin filters notes, select an entry under **REMOVED THIS CYCLE** to inspect the exact removal node and its full prior lineage.
9. For Slice Stutter, Step Mask, Fragment, Ratchet, Swing, Density Fill, Flam, Phrase Density, Interval Remap, Pitch-Class Mask, Scale Quantize, or Register Fold, use the second pattern editor to animate source Index, mask bits, Gate, swing Amount, fill Probability, copy Velocity, Phrase Cycles, target Interval, pitch mask, or High independently from the primary value. For a controlled motif, put Fragment Index on a Shuffled Bag, ramp Phrase Density from 250 to 1000 over eight cycles, then use Scale Quantize followed by Maximum Leap.
10. Press **FREEZE THIS CYCLE** to commit the selected cycle as ordinary editable notes and remove the graph.

Playback and MIDI export evaluate the same Rust graph. Crop Region, Polymetric Remap, Event Redistribution, and Interlocking Complement are available in the Structural catalog and use exact score time. Euclidean Redistribute/Accent, Tuplet Subdivision, Phrase-Boundary Fill, Accent Map, Ghost-Note Derive, Tie Adjacent, Release Shape, and Velocity Articulation are available under Rhythm and Dynamics. Repeat, Slice Stutter, Ratchet, Density Fill, and Flam create stable scoped event identities; probability and node conditions are scoped by project, graph, node, cycle, and event. See the [Pattern transform graph reference](pattern-graph.md) for every implemented node’s parameters, determinism, edge cases, and examples.

## Procedural lane

The inspector edits a persistent Euclidean lane on the selected pattern:

- Pulses/Steps distribute onsets without forcing a fixed 16-step model.
- Rotate changes phase.
- Note and Velocity control generated MIDI.
- Probability Macro uses a project/lane/cycle/step-scoped deterministic seed.
- + Ratchet / Every Cycles / Ratchet Max create bounded cycle-driven accumulation.

**UPDATE GENERATOR** commits definitions, not baked notes. Move Probability during playback to send a live bounded command and capture it in the performance log. **FREEZE TO NOTES** evaluates one pattern cycle, creates editable notes with `Frozen` provenance, and disables the lane while preserving its definition.

## PulseScript

PulseScript is the safe textual front end to the selected pattern's visual transform graph. Open **PULSESCRIPT** in the graph inspector, enter a pipeline, and press **CHECK** for bounded compilation without mutation. Errors include line and column. **REPLACE GRAPH FROM SCRIPT** validates a project clone and atomically replaces only that active-pattern graph; stop transport before applying.

```text
def lift = transpose(semitones=7) |> scale_quantize(root=2, mask=2741);
seed |> use(name=lift)
  |> ratchet(count=choose([2, 3], weights=[8, 2], seed=17), gate=700)
     when cycle % 4 == 3;
```

The result appears as normal visual nodes with the same cycle diagnostics, WHY provenance, playback, export, save/reopen, and freeze behavior. **Seeded Weighted Choice** is also available in each supported visual parameter editor: enter one positive weight per value and an explicit seed offset.

Compilation has fixed source, token, list, definition, recursion-depth, and expanded-node budgets. No script interpreter, filesystem, network, subprocess, clock, or MIDI operation runs on the scheduler. See the [PulseScript reference](pulse-script.md) for syntax, supported built-ins, CLI use, safety limits, and the current language boundary.

## Transparent tension analysis

The pattern inspector's **TRANSPARENT TENSION** panel analyzes the selected track at **PREVIEW CYCLE** without changing notes, evolution state, playback, or the performance take.

1. Set **HARMONY ROOT** from 0 to 11 and a non-zero 12-bit **PITCH-CLASS MASK**. The decimal mask is shown as binary underneath so its enabled classes remain inspectable.
2. Set **DENSITY SATURATION** to the attack count that should read as 100% density, and **PHRASE CYCLES** to the recurrence distance used by phrase instability.
3. Give each visible feature a 0..1000 weight. At least one must be non-zero; weights do not need to sum to 1000.
4. Press **APPLY WEIGHTS** while stopped. This is a validated, undoable, autosaved project edit.
5. Press **ANALYZE CYCLE N**. The total is followed by all ten normalized values, configured weights, weighted contributions, evidence text, and sample counts.

**ENABLE MODEL** allows an evolving-harmony lane to consume the selected earlier track as an automatic tension-feedback source. The harmony editor shows that source and the 1..1000 blend influence explicitly; disabled feedback remains read-only, and validation prevents self, later-track, or circular dependencies.

Density, syncopation, velocity, register, harmony distance, chromatic alteration, interval size, event-rate acceleration, phrase instability, and authored controller intensity all use integer 0..1000 normalization. Procedural/evolved/transform output is included through the normal engine render. Scala/MPE bends created solely by tuning are excluded from controller intensity. See the [transparent tension-model reference](tension-model.md) for exact formulas, defaults, safety, and current Stage 6 boundaries.

From the CLI:

```powershell
cargo run -p liminal-cli -- analyze-tension project.json --track-id 3 --cycle 12
cargo run -p liminal-cli -- analyze-tension project.json --track-id 3 --cycle 12 --output tension.json
```

## Evolving harmony and voice leading

Select a track and active pattern, stop transport, and open **EVOLVING HARMONY** in the inspector. A new lane starts with a four-chord chromatic graph that demonstrates weighted alternatives, a moving tension curve, slash-bass handling, bounded anti-repeat memory, and a four-voice cost model. Edit the chord table and explicit directed transitions, then press **CREATE HARMONY**. Invalid masks, references, tension bounds, voicing ranges, spacing, or pin counts are rejected without changing the project.

**PREVIEW CYCLE** resolves from the project seed and shows the selected chord/pitches plus every eligible candidate's effective weight and voice-leading cost. Playback, Type 1 export, finite takes, Scala/MPE rendering, and transparent tension analysis use that same resolution path. **FREEZE TO NOTES** writes the selected cycle as ordinary editable Frozen notes and disables the live lane to prevent doubling.

From the CLI:

~~~sh
cargo run -p liminal-cli -- preview-harmony project.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- freeze-harmony project.json frozen.json --lane-id 1 --cycle 12
~~~

See the [harmony and voice-leading reference](harmony-engine.md) for table syntax, constraints, the cost terms, determinism, and current Stage 6 boundaries.

Choose **TENSION FEEDBACK SOURCE** to blend an earlier track's measured ten-feature score into the authored curve on every cycle. Preview, late-window playback, export, and freeze replay the same cycle-specific measurements. The tension model must be enabled first.

## Motif development

1. Stop transport and select a track/pattern.
2. In **MOTIF ENGINE**, define a 2–8-attack identity with anchor pitch, relative intervals, rational rhythm, duration, and accents.
3. Set the scale mask, register, and hard maximum leap. These constrain every generated operation.
4. Keep the mandatory exact-repeat row and weight any transpose, displacement, contour, fragment, completion, answer, ornament, or cadence operations you want.
5. Set a minimum identity threshold, bounded memory/repeat penalty, and seed offset, then create or update the lane.
6. Preview a cycle to see the chosen operation, identity score, constrained attacks, effective candidate weights, and recent occurrences.
7. Freeze the cycle when you want ordinary editable notes. Freeze disables the lane to prevent doubled output.

Use asymmetric authored rhythm and varied operation weights when you want evolving texture rather than a fixed 16th-note pulse. Preview and tension analysis inspect the same material used by playback and MIDI export. See the [motif-development reference](motif-engine.md) for every operation, constraints, CLI commands, and deterministic behaviour.

## Role-aware rhythm

Create one or more drum-role lanes on the selected pattern. Anchor, backbeat, subdivision, ghost, ornament, fill, counter-rhythm, and texture each rank the same exact rational grid differently. Set onset bounds, density, syncopation, regularity, burstiness, rests, phrase length, accent map, tuplets, velocities, and ratchets, then preview the candidate score strip before freezing to editable notes. See [role-aware rhythm](rhythm-engine.md).

## Cross-track relationships

Select a target track, choose one or more source tracks, and add an align, fill-gap, avoid, answer, density-to-CC, or near-miss-ghost rule. Invalid or circular dependencies are rejected without changing the project. **TRACE DECISIONS** reports the source/target counts and each bounded alignment, removal, or generated event. See [cross-track relationships](cross-track-relationships.md).

## Stateful evolution

Select a procedural lane and use **STATEFUL EVOLUTION** to make its Euclidean density develop across cycles without baking the result into notes.

- **+ PULSES** and **EVERY CYCLES** define gradual density growth.
- **MAX** is a hard musical and computational bound.
- **HIGH AT** and **HIGH CYCLES** define how long dense activity may persist before recovery.
- **RECOVERY PULSES** and **RECOVERY CYCLES** create a temporary sparse passage, after which growth resumes.
- **MEMORY** bounds the state history retained for inspection; it does not change deterministic replay.
- **INSPECT CYCLE** shows the resolved value, latest step, high-density counter, recovery remaining, and recent bounded history for any cycle.

**USE DENSITY RECOVERY** validates and commits the gradual rise/sparse recovery definition. The **WEIGHTED URN + FATIGUE** editor is an alternative evolution mode for the same lane:

- **PULSE CHOICES** is a comma-separated list of 2–32 unique densities within the Euclidean step count.
- **BASE WEIGHTS** supplies one positive integer weight per choice.
- **FATIGUE /1000** reduces the selected choice's effective weight after it occurs; **RECOVERY /1000** moves every choice back toward its base weight each cycle.
- **SEED OFFSET** scopes the urn independently and supports the complete unsigned 64-bit range as decimal text.
- The cycle inspector displays each choice's live derived effective weight alongside the bounded choice history.

The **DIRECTED TRAJECTORY** editor adds four non-random phrase shapes:

- **Approach target** moves toward a pulse count without overshooting it.
- **Retreat from target** moves away from a pulse count toward the available lane range.
- **Oscillate between bounds** reflects at explicit Lower and Upper values without adding an endpoint pause.
- **Rise then reset** creates a repeatable saw-shaped density phrase using Reset At and Reset To.

**INITIAL PULSES**, **AMOUNT**, and **EVERY CYCLES** make every trajectory explicit. Invalid bounds, reset order, or values outside the Euclidean step count are rejected before the project changes.

Applying any mode replaces only that procedural lane's pulse-count evolution while preserving its stable evolution ID, enabled state, and phase origin. **PRESERVE / RUN** pauses or resumes its effect while retaining configuration and phase. **RESET HERE** makes the inspected cycle the new local cycle zero. Evolution edits are stopped-state only.

Evolution is derived from the project seed and absolute cycle, so preview, playback, export, save/reopen, and rewind agree. Freezing a lane or finite take evaluates the evolution first, writes ordinary editable events, and removes the applicable live definition so the frozen output does not evolve twice.

## External MIDI Clock follower

Use this mode when Live, a drum machine, or another sequencer is the clock master.

1. Stop LIMINAL.
2. In **INPUT MONITOR**, choose the dedicated clock input.
3. Enable **FOLLOW EXTERNAL MIDI CLOCK**.
4. Route each LIMINAL track to its note destination.
5. Press LIMINAL **START** once to arm its MIDI routes.
6. Start the external master. LIMINAL follows MIDI Start, Continue, Stop, 24-PPQN Clock tempo, and Song Position Pointer.
7. Watch the live BPM, median clock jitter, tick count, and connection state in the routing panel.

External Clock follower, Ableton Link, and LIMINAL's MIDI Clock master are mutually exclusive. A saved follower project arms its exact native input when loaded; if the endpoint is absent, **INPUT RECONNECTING** remains visible and Clock parsing resumes automatically when it returns. Scheduler bridge errors remain visible in the clock readout. Press LIMINAL **STOP** to disarm and close output routes.

The input callback only copies messages into bounded queues. Clock parsing and scheduler control happen on native worker threads; overflowing Clock messages are counted in diagnostics. Start/transport response and long-duration drift still require measurement with the intended physical or virtual ports.

## Ableton Link

1. Enable Link in Ableton Live.
2. In LIMINAL's **ABLETON LINK** panel, enable **ENABLE LINK**.
3. Use a 4-beat quantum for bar-aligned 4/4 starts.
4. Wait until the readout shows a peer, shared BPM, and moving phase.
5. Optionally enable **START / STOP SYNC** in both applications.

Starting LIMINAL schedules its first MIDI window on the shared Link quantum.
A native 20 ms Link monitor applies tempo changes from either peer to subsequent short scheduler windows even when the UI is minimized.
With Start/Stop Sync enabled, the app polls Link transport intent and reconciles
the native MIDI transport. Link carries no MIDI notes: the virtual cable and Live
Track input remain necessary. Do not also enable Live EXT/MIDI Clock when using
Link.

See [Ableton Live setup](ableton-live.md) for the exact Live controls and the
separate MIDI routing path.

## Scala microtuning and MPE

1. Stop playback and select a track.
2. In **SCALA / MPE TUNING**, enter an `.scl` path. Add the matching `.kbm` path when the tuning uses a custom keyboard map; leaving it blank keeps the existing map.
3. Choose **Project tuning** to affect every track without an override, or **Selected track override** for one instrument, then import. UTF-8 and legacy Latin-1 Scala files are accepted. Invalid or oversized definitions are rejected without changing the project.
4. Choose an output mode on each track:
   - **12-TET / no bend** maps to the nearest MIDI note without microtonal bends;
   - **Monophonic pitch bend** is suitable only when notes do not overlap;
   - **Channel per note** uses the inclusive channel range you enter;
   - **MPE lower/upper zone** uses the configured number of member channels.
5. Set the bend range to exactly the value configured in the receiving synth. For MPE, configure the same zone and member-channel count in both LIMINAL and the instrument.
6. Press **CALCULATE PITCH ERRORS**. Every key in the selected preview range shows its scale degree, target frequency, outgoing MIDI note, 14-bit bend, and signed residual error in cents. A disabled KBM key is shown as `x` and emits no MIDI.
7. Start playback. LIMINAL bends before note-on, keeps each active voice on a stable channel, sends note-off on that exact channel, and centres the bend after release. If a chord exceeds zone capacity, playback reports the failure instead of stealing another active note's channel.

MIDI export writes the same ordered bend/note/release/reset stream used by live playback. When importing an `.mid` into Live, place an MPE-capable instrument on the destination track and retain its matching zone and bend-range configuration.

## MIDI Clock master

1. Stop transport.
2. Enable **MIDI CLOCK** in LIMINAL.
3. In Live, enable **Sync** for the virtual cable Input and enable Live's **EXT** switch.
4. Start LIMINAL.

LIMINAL sends MIDI Start, 24 clock ticks per quarter note, and MIDI Stop. Ableton recommends a dedicated sync-only port for best stability; a shared notes/clock cable is supported for a simple setup but should be measured. Do not enable a feedback loop.

## Timing and diagnostics

After Stop, the status shows p99.9 absolute local send error. The playback JSON report includes scheduled and actual offsets plus median, p95, p99, p99.9, maximum, failures, dropped input, Clock count, and active-note recovery state. The diagnostic ring is bounded to 4,096 events.

Run a port probe from WSL:

```sh
bash scripts/from-wsl check
```

Then in a Windows-target shell or through the wrapper environment:

```powershell
cargo run -p liminal-cli -- ports
cargo run -p liminal-cli -- loopback --output-port "output:LIMINAL To Live:0" --input-port "input:LIMINAL To Live:0"
```

## Import MIDI

Set **MIDI IMPORT PATH** to a `.mid` or `.midi` file and press **IMPORT MIDI AS PROJECT** while transport and recording are stopped. Import replaces the in-memory project, creates one editable LIMINAL track and pattern per non-empty SMF track, creates an imported arrangement scene, and leaves every output unassigned for deliberate routing.

LIMINAL imports metrical Standard MIDI File Type 0 and Type 1 data. Tick positions and note lengths become exact rational musical times rather than being quantized to the visible grid. It preserves track names, the first chronological valid tempo, channels, notes and release velocities, Control Change, 14-bit Pitch Bend, Channel Pressure, Polyphonic Pressure, and Program Change. Every resulting event carries `Imported` provenance and can be edited or transformed normally.

Overlapping notes with the same channel and pitch are paired in first-in/first-out order. Velocity-zero Note On is handled as Note Off. The status line reports unmatched note-offs, notes safely closed at track end, ignored SysEx/Escape records, and extra tempo changes. Type 2 multi-song and SMPTE/timecode files are rejected with an actionable error because treating either as ordinary PPQN tracks would change their timing semantics.

Import deliberately clears the active project-save path. Choose a `.json` project path and press **SAVE** after checking the result; this prevents an imported file from overwriting the project that was open before it.

From the CLI:

```powershell
cargo run -p liminal-cli -- import-midi source.mid imported-project.json
```

## Export

Set a `.mid` path and press **EXPORT 16 BARS**. Export creates a Type 1 Standard MIDI File with a tempo track and one MIDI track per LIMINAL track. Notes and all five tracker expression types are preserved. Internal rational positions round only at the chosen export PPQN (960 in the desktop).

## Current limitations

Broader controller targets such as transport, seed, and transform/evolution parameters, full graphical timeline editing, numerical transform fields not yet exposed as pattern slots, the remaining transform catalog, richer PulseScript expressions/history queries, the remaining evolution operators, Type 2/SMPTE MIDI import and SysEx/meta-event authoring, and native file-picker dialogs remain under implementation. Native Link, independent simultaneous outputs, and native input/output hot reconnect are implemented but still require real-device acceptance. See [implementation status](implementation-status.md) for the exact verified boundary.
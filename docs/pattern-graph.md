# Pattern transform graph

Each track pattern may own one ordered, serializable transform graph. Nodes evaluate from top to bottom for each pattern cycle in the Rust engine used by preview, playback, freeze, headless rendering, and MIDI export.

The tracker displays the evaluated preview for the selected cycle. Derived notes are read-only. **FREEZE THIS CYCLE** replaces authored events with that evaluated stream, marks the notes Frozen, and removes the graph.

Every node accepts one of these conditions:

- **Every cycle:** unconditional.
- **Cycle modulo:** apply when cycle modulo Period equals Offset. For example, Period 4 and Offset 3 means every fourth cycle.
- **Seeded condition:** a deterministic 0–1000 probability scoped by project, graph, node, and cycle.

The node trace reports whether the condition applied, input and output event counts, and how many events changed. Disabled and condition-false nodes remain visible as bypassed.

Each evaluated note also has a deterministic event explanation. **WHY** shows the authored source event, every node that actually changed that surviving event, stable input/output IDs for derived copies, both resolved numerical parameters when present, and the changed fields. Fragment, Crop Region, Step Mask, Interlocking Complement, Euclidean Redistribute, Tie Adjacent, Pitch-Class Mask, and Seeded Thin additionally report every explicit filter decision in **REMOVED THIS CYCLE**; selecting one shows its complete WHY chain, including reusable-call boundaries. A branch-local removal remains inspectable even when another branch later emits the same authored source. Bypassed nodes and branch input selection are not misreported as removals.

## Parameter patterns

Every supported numerical slot can resolve independently from the same serializable, deterministic pattern IR:

- **Constant:** use the node's ordinary value on every cycle. This is the migration-safe default.
- **Sequence:** step through up to 256 comma-separated integer values. Loop repeats the list; a finite sequence holds its final value.
- **Seeded Range:** choose an inclusive integer between Minimum and Maximum from a seed scoped by project, graph, node, cycle, and Seed Offset. The same project and cycle always replay the same result.
- **Shuffled Bag / No Repeat:** visit each of 2–256 unique integer values exactly once per deterministic bag. Adjacent eligible cycles cannot repeat, including across bag boundaries. With a Cycle Modulo condition, the bag advances on each matching application rather than every bypassed transport cycle.
- **Linear Ramp:** move exactly from Minimum to Maximum over Cycles. Loop includes both endpoints before restarting; a finite ramp holds its endpoint.
- **Triangle LFO:** move between Minimum and Maximum over a cycle period, with an integer phase offset.

The UI reports `VALUE` and `SECONDARY` for the selected preview cycle. Primary and secondary slots may use different sequence lengths, ramps, LFO periods, or seed scopes. Validation checks every possible value—and cross-slot invariants—before the graph can be saved. Primary patterns cover values such as Repeat count, Transpose semitones, and Velocity amount. Secondary patterns cover Step Mask bits, Fragment Index, Ratchet Gate, Flam Velocity, Pitch-Class/Scale Quantize masks, and Register Fold high bound. For example, Ratchet Count `[1, 2, 3]` and Gate `[1000, 500]` form a deterministic six-cycle composite phrase.

## Structural nodes

### Rational Rotate

- Input/output: note stream → note stream.
- Parameters: signed exact numerator and positive denominator.
- State/determinism: stateless exact rational arithmetic.
- Edge: wraps into pattern length; full-length rotation is identity.
- Minimal: 1/4.
- Musical: offset a 15-step bass pattern against a 16-step drum pattern.

### Reverse Onsets

- Input/output: note stream → note stream.
- Parameters: none.
- State/determinism: stateless and exact.
- Edge: time zero remains zero; applying twice restores onsets.
- Minimal: one Reverse node.
- Musical: reverse a fill only on cycle modulo 8 = 7.

### Mirror Note Bodies

- Input/output: note stream → note stream.
- Parameters: none.
- State/determinism: stateless and exact.
- Edge: mirrors the complete note body, unlike Reverse Onsets; applying twice restores the source.
- Minimal: one Mirror node.
- Musical: create an answer whose note endings reflect the seed’s attacks.

### Time Stretch

- Input/output: note stream → time-scaled note stream.
- Parameter: factor 1001–4000, where 1000 would be identity.
- State/determinism: stateless exact rational multiplication; no floating-point timing enters the score.
- Edge: durations may cross the pattern boundary; scaled onsets wrap into the pattern and are sorted again.
- Minimal: 1500.
- Musical: make a short figure breathe into a 3:2-feeling answer while preserving its exact internal proportions.

### Time Compress

- Input/output: note stream → time-scaled note stream.
- Parameter: factor 1–1000, where 1000 is identity.
- State/determinism: stateless exact rational multiplication.
- Edge: very small values can create dense, overlapping material but never quantize or lose rational precision.
- Minimal: 500.
- Musical: compress a bar-long motif into the first half of the bar, then branch another transform from the authored source.

### Repeat

- Input/output: note stream → repeated note stream.
- Parameter: 1–32 repetitions.
- State/determinism: stateless; derived copies receive stable scoped event IDs.
- Edge: time and duration are compressed so all repetitions remain in the pattern.
- Minimal: 2.
- Musical: repeat a one-bar gesture three times inside the same bar before a scene change.

### Slice Stutter

- Input/output: note stream → one selected time slice repeated across the pattern.
- Parameters: 2–32 Slices and a zero-based Source Index smaller than Slices.
- State/determinism: stateless exact rational slicing; repeated attacks receive stable scoped IDs.
- Edge: notes outside the selected slice are explicit removals in WHY; notes in the slice keep their duration and relative offset.
- Minimal: 4 slices, source index 1.
- Musical: turn the second beat of a phrase into a whole-bar insistence, then move the source index with a shuffled bag.

### Step Mask

- Input/output: note stream → filtered note stream.
- Parameters: 1–32 equal pattern steps and a positive bit mask whose active bits select retained onset cells.
- State/determinism: stateless exact rational step classification.
- Edge: bits outside the selected step count are rejected for constants and for the full range of parameter patterns. Removed notes retain inspectable lineage.
- Minimal: 16 steps, mask 43690 (`0xAAAA`) for alternating cells.
- Musical: cycle a mask sequence against a polymetric phrase without baking the rhythm into the authored notes.

### Fragment

- Input/output: note stream → selected fragment.
- Parameters: Parts and zero-based Index.
- State/determinism: stateless and exact.
- Edge: Index must be smaller than Parts; selected events shift to fragment time zero.
- Minimal: Parts 2, Index 1.
- Musical: expose the second half of a motif every seventh cycle.

### Crop Region

- Input/output: note stream → position-preserving cropped note stream.
- Parameters: 1–64 equal Parts and a zero-based Index smaller than Parts.
- State/determinism: stateless exact rational region classification.
- Edge: attacks outside the selected region become inspectable removals; retained attacks do not move and durations may cross the crop boundary.
- Minimal: Parts 4, Index 1 retains the second quarter in place.
- Musical: expose a response region on a source branch while another branch continues to use the complete phrase.

### Polymetric Remap

- Input/output: note stream → exact metric-ratio remapped note stream.
- Parameters: Source Steps and Target Steps, each 1–64 and independently patternable.
- State/determinism: stateless rational multiplication by `target/source`; no floating-point or PPQN quantisation.
- Edge: starts wrap into the pattern after scaling, durations scale without clipping, and an equal step pair is identity.
- Minimal: Source 15, Target 16 stretches a 15-step role across a 16-step span.
- Musical: let a melodic figure breathe against a differently counted drum cycle while preserving its internal proportions.

### Event Redistribution

- Input/output: note stream → evenly spaced attacks with the same events.
- Parameters: none.
- State/determinism: stateless; exact start then event-ID ordering assigns attack `n` to `n/event_count` of the pattern.
- Edge: empty input remains empty, simultaneous attacks resolve by stable ID, and duration, pitch, velocity, channel, and microtiming remain authored.
- Minimal: three irregular attacks move to 0, 1/3, and 2/3.
- Musical: turn a hand-entered pitch and accent contour into an exact evenly distributed rhythmic skeleton without regenerating it.

### Interlocking Complement

- Input/output: note stream → inverse-mask filtered note stream.
- Parameters: 1–32 Steps and a positive in-range bit mask; both slots are independently patternable.
- State/determinism: stateless exact rational cell classification.
- Edge: cells whose mask bits are clear survive, so an all-active in-range mask intentionally emits silence; every removed event retains WHY lineage.
- Minimal: 8 steps with mask 85 (`0x55`) retains the four odd cells.
- Musical: reuse one rhythmic mask on two tracks—Step Mask for the call and Interlocking Complement for the answer—so the parts interlock rather than collide.
## Rhythm and dynamics nodes

### Euclidean Redistribute

- Input/output: note stream → exactly distributed note stream.
- Parameters: Pulses and Steps, each 1–64 with Pulses no greater than Steps; both are independently patternable.
- State/determinism: stateless exact Euclidean cell selection after stable start/ID source sorting; reused contours receive deterministic derived IDs.
- Edge: empty input stays empty, durations clip to one destination cell, unused source notes become inspectable removals, and rotation remains an explicit separate Rotate node.
- Minimal: 5 pulses over 8 steps produces cells 0, 2, 4, 5, and 7.
- Musical: distribute a two-note bass contour over a 13-step role without discarding its authored pitches or accents.

### Euclidean Accent

- Input/output: note stream → velocity-accented note stream with identical attacks and identities.
- Parameters: Pulses and Steps, each 1–64 with Pulses no greater than Steps.
- State/determinism: stateless exact Euclidean cell classification; selected velocities move halfway toward MIDI 127.
- Edge: it never inserts or removes a note, velocity 127 stays 127, and notes between grid attacks retain their authored velocity.
- Minimal: 3 pulses over 8 steps accents cells 0, 3, and 6.
- Musical: place a slow five-accent cycle over a denser authored percussion line, then animate pulse count with a parameter sequence.

### Tuplet Subdivision

- Input/output: note stream → derived tuplet attacks.
- Parameters: Notes 2–32 and In Space Of 1–32, independently patternable.
- State/determinism: stateless exact rational subdivision with project/graph/node/source/cycle-scoped copy IDs.
- Edge: `3 in the space of 2` turns a quarter-duration source into three exact one-sixth durations; attacks may cross a pattern boundary and are not forced onto PPQN.
- Minimal: Notes 3, In Space Of 2.
- Musical: alternate `[3, 5]` tuplets against a four-beat phrase while retaining deterministic freeze and MIDI export.

### Phrase-Boundary Fill

- Input/output: note stream → source plus ending-cell fill attacks.
- Parameters: Steps 1–64 and Ending Cells 1–Steps, independently patternable.
- State/determinism: stateless exact cell occupancy; derived copies use stable scoped identities.
- Edge: only the final requested cells are considered, occupied cells are never duplicated, empty input stays empty, durations clip to one cell, and added velocities are 80% of their preceding source.
- Minimal: 16 steps with 4 ending cells fills only empty cells 12–15.
- Musical: add a controlled end-of-phrase drum answer without applying random density changes throughout the bar.
### Accent Map

- Input/output: note stream → velocity-accented note stream.
- Parameters: 1–32 Steps and a positive in-range bit mask; both are independently patternable.
- State/determinism: stateless exact rational cell classification.
- Edge: selected velocities move halfway toward 127, unselected notes remain authored, and velocity 127 is unchanged.
- Minimal: 16 steps and mask 4369 (`0x1111`) accents four quarter-note downbeats.
- Musical: author a syncopated line once, then animate several deliberate accent masks without regenerating its attacks.

### Ghost-Note Derive

- Input/output: note stream → source plus probabilistically derived pre-strikes.
- Parameters: probability 0–1000, velocity ratio 1–1000, and a persistent seed offset.
- State/determinism: random-access seeded decisions per project, graph, node, cycle, source event, and seed; derived attacks receive stable scoped IDs.
- Edge: each selected ghost shares exact score onset, has half source duration and a -20,000 µs performance offset; overflow is reported, 0 creates none, and 1000 creates one per source.
- Minimal: probability 1000 and velocity 300.
- Musical: add reproducible quiet drum pre-strikes whose density follows a parameter sequence while every authored hit remains visible.

### Tie Adjacent

- Input/output: note stream → same-pitch tied note stream.
- Parameter: maximum gap 0–1000 as a fraction of pattern length.
- State/determinism: bounded local state after pitch/start/ID sorting; exact rational ends and gaps.
- Edge: overlapping or touching equal pitches tie at zero, the first identity survives, absorbed attacks appear under REMOVED THIS CYCLE, and other pitches never merge.
- Minimal: gap 0 joins two touching C4 notes into one longer C4.
- Musical: turn repeated step-entered bass notes into sustained phrases on selected cycles without losing the absorbed notes’ provenance.

### Release Shape

- Input/output: note stream → note stream with explicit release velocity.
- Parameter: 0–1000 ratio of note-on velocity.
- State/determinism: stateless fixed-point MIDI-value calculation.
- Edge: 0 writes release velocity 0, 1000 mirrors note-on velocity, and output always remains 0–127.
- Minimal: 500 gives a velocity-100 note release velocity 50.
- Musical: soften note releases for a hardware instrument while preserving forceful attacks.

### Velocity Articulation

- Input/output: note stream → velocity-conditioned duration-shaped note stream.
- Parameters: threshold 1–127 and gate 1–1000; both are independently patternable.
- State/determinism: stateless exact duration scaling.
- Edge: only notes strictly below the threshold are gated; notes at or above it retain authored duration.
- Minimal: threshold 80 and gate 500 halves quiet-note durations.
- Musical: make ghosted or softly played notes short while accented notes sustain, then alter the gate over a multi-cycle phrase.
### Ratchet

- Input/output: note stream → subdivided note stream.
- Parameters: Count 1–32 and Gate 1–1000.
- State/determinism: stateless; derived attacks receive stable IDs.
- Edge: Gate scales each subdivision and cannot be zero.
- Minimal: Count 3, Gate 800.
- Musical: condition a three-part ratchet to the last cycle of a four-cycle phrase.

### Exact Swing

- Input/output: note stream → rationally displaced note stream.
- Parameters: 2–64 equal Steps and Amount 0–1000.
- State/determinism: stateless exact arithmetic; odd cells move by Amount times half a step.
- Edge: 0 is identity and 1000 reaches a 2:1 long-short pair without converting score time to floating point.
- Minimal: 16 steps, amount 600.
- Musical: animate swing amount over several cycles while keeping every replay and MIDI export sample-identical at the score level.

### Density Fill

- Input/output: note stream → source plus seeded notes in empty grid cells.
- Parameters: 1–32 Steps, probability 0–1000, and a persistent seed offset.
- State/determinism: random-access seeded decisions per graph, cycle, and cell; fills inherit the preceding note's pitch and channel, use 75% velocity, and receive stable IDs.
- Edge: occupied cells are never duplicated; an empty source remains empty; fill duration cannot exceed one cell.
- Minimal: 16 steps, probability 350.
- Musical: let a sparse motif acquire recognisable connective attacks across a phrase rather than rerolling the authored notes.

### Duration Gate

- Input/output: note stream → note stream.
- Parameter: 1–4000, where 1000 is 100%.
- State/determinism: stateless fixed-point arithmetic.
- Edge: values above 1000 may overlap following events or pattern boundaries.
- Minimal: 500.
- Musical: shorten a dense answer to leave space for another track.

### Timing Nudge

- Input/output: note stream → note stream.
- Parameter: signed microseconds.
- State/determinism: stateless integer addition.
- Edge: overflow is reported instead of wrapped.
- Minimal: -2500.
- Musical: move a backbeat slightly early without altering rational score time.

### Flam

- Input/output: note stream → original attacks plus one delayed articulated copy per note.
- Parameters: delay 1–250000 microseconds and copy velocity 1–1000, where 1000 matches the source velocity.
- State/determinism: stateless; copies receive stable project/graph/node/source/cycle-scoped IDs.
- Edge: microtiming overflow is reported; the copy remains on the same exact rational onset and is delayed only at scheduling time.
- Minimal: delay 18000, velocity 650.
- Musical: add human double-strikes whose delay and accent can evolve independently by cycle.

### Velocity Scale

- Input/output: note stream → note stream.
- Parameter: 0–4000, where 1000 is 100%.
- State/determinism: stateless integer rounding with MIDI 127 saturation.
- Edge: zero yields note-on velocity zero, which some devices treat as note-off.
- Minimal: 800.
- Musical: make a transformed answer quieter than its seed.

### Velocity Curve

- Input/output: note stream → dynamically remapped note stream.
- Parameter: output at MIDI velocity 64, from 1–126.
- State/determinism: stateless two-segment integer curve with fixed endpoints 0 and 127.
- Edge: midpoint 64 is identity; lower values expand headroom and higher values raise quieter notes without clipping endpoints.
- Minimal: midpoint 48.
- Musical: soften mid-level accompaniment while preserving intentional full accents.

### Per-Pitch Legato

- Input/output: note stream → duration-shaped note stream.
- Parameter: overlap 0–1000 as a fraction of the distance to the next onset of the same MIDI pitch.
- State/determinism: bounded local look-ahead after stable pitch/time/ID sorting.
- Edge: the last occurrence and simultaneous duplicates keep their authored duration; 0 joins exactly, 1000 overlaps by one full gap.
- Minimal: overlap 100.
- Musical: connect repeated bass or pedal notes independently while chord voices on other pitches retain their articulation.

### Repetition Velocity

- Input/output: time-ordered note stream → dynamically shaped note stream.
- Parameter: ratio 1–2000, where 1000 holds level, below 1000 decays, and above 1000 grows.
- State/determinism: bounded local state stores only the preceding resolved velocity for each MIDI pitch during one evaluation.
- Edge: simultaneous notes use stable start/ID ordering; output clamps to MIDI 1–127 so repeated notes never become accidental note-offs.
- Minimal: 850.
- Musical: let recurring tones fade naturally while unrelated chord tones keep independent dynamic memory.

### Seeded Thin

- Input/output: note stream → filtered note stream.
- Parameters: probability 0–1000 and persistent seed offset.
- State/determinism: no mutable state; decisions are scoped by project, track, pattern, node, cycle, event, and seed.
- Edge: 0 removes all and 1000 retains all.
- Minimal: 750.
- Musical: thin a repeated phrase differently by cycle while preserving exact replay.

### Phrase Density

- Input/output: note stream → coherently filtered note stream.
- Parameters: probability 0–1000, phrase length 1–256 cycles, and persistent seed offset. Probability accepts any numerical parameter pattern.
- State/determinism: bounded and random-access. Each event receives one stable seeded rank per phrase, so raising probability reveals a superset of the preceding material instead of rerolling its identity.
- Edge: phrase boundaries intentionally choose a new rank set; 0 removes all and 1000 retains all. Fragmenting before this node changes the candidate set but not surviving event ranks.
- Minimal: probability ramp 250→1000 over 7 intervals, phrase length 8.
- Musical: grow a four-note motif over eight bars, then use a conditioned Seeded Thin at 0 to force a sparse recovery bar.
## Pitch nodes

### Transpose

- Input/output: note stream → note stream.
- Parameter: signed semitones.
- State/determinism: stateless integer arithmetic.
- Edge: an output outside MIDI 0–127 reports a render error.
- Minimal: +7.
- Musical: apply +7 only when cycle modulo 4 equals 3.

### Invert Around Axis

- Input/output: note stream → note stream.
- Parameter: MIDI-note axis 0–127.
- State/determinism: stateless and exact.
- Edge: an inversion outside MIDI range reports an error.
- Minimal: axis 60.
- Musical: turn an ascending motif into a related descending answer around middle C.

### Octave Displace

- Input/output: note stream → octave-shifted note stream.
- Parameter: -10–10 octaves.
- State/determinism: stateless integer arithmetic.
- Edge: any result outside MIDI 0–127 reports a render error rather than clipping.
- Minimal: +1.
- Musical: sequence `[0, 1, -1, 0]` to move a voicing through registers over four cycles without changing pitch classes.

### Pedal Tone

- Input/output: note stream → one fixed-pitch rhythm with original timing, dynamics, and articulation.
- Parameter: MIDI note 0–127.
- State/determinism: stateless.
- Edge: chords intentionally collapse to simultaneous repeated notes; merge or branch first when the original harmony must remain audible.
- Minimal: 48.
- Musical: derive a bass pedal from a changing chord rhythm while another branch retains the chord pitches.

### Pitch-Class Mask

- Input/output: note stream → filtered note stream.
- Parameters: root pitch class 0–11 and a non-zero 12-bit relative pitch-class mask.
- State/determinism: stateless pitch-class membership; unlike Scale Quantize, disallowed notes are removed instead of moved.
- Edge: invalid masks are rejected and every removal remains available in WHY diagnostics.
- Minimal: root 0, mask 1709.
- Musical: preserve only notes already belonging to the selected mode, exposing rhythmic holes rather than correcting chromatic tension.

### Scale Quantize

- Input/output: note stream → note stream.
- Parameters: root pitch class 0–11 and a non-zero 12-bit relative pitch-class mask.
- State/determinism: stateless; nearest note wins with downward tie-breaking.
- Edge: invalid masks are rejected. The default mask 1709 is Dorian.
- Minimal: root 0, mask 1709.
- Musical: constrain cycle-conditioned transpositions to C Dorian.

### Register Fold

- Input/output: note stream → note stream.
- Parameters: inclusive low and high MIDI notes.
- State/determinism: stateless octave folding.
- Edge: a range unable to contain a pitch’s octave class reports an error.
- Minimal: low 48, high 72.
- Musical: keep transformed bass material inside a playable two-octave hardware range.

### Maximum Leap

- Input/output: time-ordered note stream → note stream with bounded adjacent motion.
- Parameter: maximum interval 1–127 semitones.
- State/determinism: bounded local state consisting only of the preceding resolved pitch in the current evaluation. Each later note moves to the nearest octave-equivalent MIDI pitch, so its pitch class and any preceding scale quantization are preserved.
- Edge: simultaneous notes use stable start/ID order. If MIDI range boundaries make the requested octave-equivalent placement impossible, rendering reports the previous pitch, source pitch, and limit.
- Minimal: 9 semitones, a major sixth.
- Musical: put Scale Quantize before Maximum Leap to keep a transposed motif in Dorian while preventing disruptive registral jumps.

### Interval Remap

- Input/output: time-ordered note stream → interval-substituted note stream.
- Parameters: source and target intervals, each 1–127 semitones.
- State/determinism: bounded local state stores the preceding authored and transformed pitch; direction is preserved and non-matching intervals pass through.
- Edge: accumulated output outside MIDI 0–127 reports an error; simultaneous notes use stable start/ID order.
- Minimal: source 7, target 5.
- Musical: turn every perfect-fifth leap into a fourth while preserving the surrounding contour and smaller motion.
## Branching and merging

A node's **INPUT** is one of:

- **Previous result:** the ordinary linear-chain behavior and the default for older projects.
- **Authored source:** fork directly from the pattern before any transform.
- **Earlier node:** consume one previously evaluated node, allowing a branch to continue independently.
- **Merge branches:** combine 2–8 earlier node outputs in the displayed selection order.

References may only point backward, so graphs are acyclic by construction. Merge never silently drops colliding event IDs: the first identity is preserved and later collisions receive deterministic project/graph/node/cycle-scoped IDs. The WHY view records a Merge step and any identity change. The final node remains the graph output, keeping playback, preview, export, and freeze semantics unambiguous.

## Reusable subgraphs

A named reusable definition stores its transform nodes once in project data. Use **SAVE CURRENT GRAPH** to create one, select it and **APPEND CALL** on any track pattern, or use **UPDATE FROM CURRENT** to replace the definition so every caller receives the change.

Calls may be nested to eight levels. Project validation rejects missing definitions, duplicate IDs, invalid internal branch references, recursion cycles, and deeper call chains before playback. Saving or updating remaps every internal node and branch reference to fresh global IDs. Nested evaluation remains deterministic and preserves authored source lineage; WHY displays each `APPLY REUSABLE` boundary and the nodes evaluated inside it. Preview, playback, freeze, and MIDI export use the same project library.

## Ordering and diagnostics

Transpose → Scale Quantize → Maximum Leap → Register Fold preserves the pitch collection, bounds melodic motion, then confines the final register.

Repeat → Seeded Thin differs from Seeded Thin → Repeat because the former gives each deterministic derived copy its own thinning decision.

Rotate → Reverse differs from Reverse → Rotate. **UP** and **DOWN** alter the saved evaluation order, and the trace updates from the same engine used during playback.

## Current boundary

The production graph now covers exact crop, polymetric remap, event redistribution, interlocking complement, Euclidean redistribution/accent, tuplet subdivision, phrase-boundary fill, accent maps, seeded ghost derivation, ties, release shaping, velocity articulation, and the earlier structural/rhythmic/pitch nodes; cycle conditions, independent deterministic primary and secondary parameter patterns including no-repeat bags, phrase-coherent density, maximum-leap constraints, bounded acyclic source/node branches and merges, reusable subgraphs, derived IDs, per-node diagnostics and surviving/removed-event explanations, preview, playback/export integration, and headless/UI freeze through one engine API. Numerical fields not yet represented as pattern slots, the remaining catalog, and richer PulseScript expressions and history queries are still under implementation.
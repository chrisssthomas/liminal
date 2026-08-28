# Evolving harmony and voice leading

LIMINAL's harmony lane is a deterministic chord generator attached to one track and one pattern. It follows an explicit weighted directed graph, shapes choices with a visible 0..1000 tension curve and bounded recent-history penalty, then chooses an in-range polyphonic voicing with an inspectable cost model. The generator uses the same render path as live playback, MIDI export, finite takes, tension analysis, and freeze.

Harmony lanes are locked to the project key by default. The project key is the root and pitch-class mask in the Harmony tool's **Project Key Context** section. The lock applies consistently to previews, live MIDI, and frozen notes. Turn off **Lock to project key** on a lane only when deliberate chromatic or outside harmony is wanted.

## Desktop workflow

1. Select the target track and active pattern, then stop transport.
2. In **EVOLVING HARMONY**, enter or edit the chord and transition tables.
3. Set changes per cycle and a tension curve containing either one value or one value per change.
4. Optionally choose an earlier **TENSION FEEDBACK SOURCE** and an influence amount. LIMINAL blends that track's transparent measured tension into every target on each cycle. Feedback is accepted only when tension analysis is enabled and the source precedes the harmony target, so evaluation cannot become circular.
5. Open **VOICE-LEADING COST MODEL** to choose voice count, range, spacing, maximum preferred leap, and the relative costs/rewards.
6. Press **CREATE HARMONY** or **UPDATE HARMONY**.
7. Choose **PREVIEW CYCLE** to see the selected symbol, exact MIDI pitches, the resolved feedback-shaped tension, and every eligible candidate's effective weight and voice-leading cost.
8. Use **FREEZE TO NOTES** when you want ordinary editable tracker/grid notes. Freeze disables the live lane so it cannot double the frozen material.

The chord table uses:

~~~text
id|symbol|root pitch class|12-bit pitch-class mask|bass pitch class or -|tension
1|Cmaj9|0|2197|-|180
2|Dm11|2|693|-|420
~~~

The transition table uses:

~~~text
from>to|base weight|minimum tension|maximum tension
1>2|7|0|1000
2>1|5|0|1000
~~~

Chord symbols are labels; pitch classes, masks, and optional bass values define the music. IDs are stable within a lane. Every chord must have at least one outgoing transition, transition endpoints must exist, masks must include their roots, and slash-bass voicings must fit the configured range and spacing.

## What the cost model does

The voicer searches a bounded beam of ordered pitches. Range, voice count, pins, minimum/maximum adjacent spacing, and slash bass are hard constraints. The remaining fields influence ranking:

- movement and bass-movement weights prefer economical motion;
- maximum voice leap is a preferred threshold, with excess movement receiving the leap penalty;
- common-tone reward encourages held chord tones;
- parallel-motion penalty discourages parallel unisons and fifths;
- root-doubling reward can favour fuller tonal voicings.

All values are integers and visible in the project. There is no hidden machine-learning model or background mutation.

## Determinism and history

A choice is scoped by project seed, lane ID, seed offset, cycle, step, and current chord. Recent history is bounded and reconstructed by replay, never saved as opaque state. Requesting a later cycle, reopening a project, live playback, and export therefore resolve the same chord identities and pitches.

The first step begins on initial_chord. Later steps consider only explicit outgoing edges whose tension range contains that step's desired tension. Candidate diagnostics expose base weight, effective weight, tension distance, common pitch classes, recent occurrences, voicing cost, and selected pitches.

## CLI

Preview a cycle as JSON:

~~~sh
cargo run -p liminal-cli -- preview-harmony project.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- preview-harmony project.json --lane-id 1 --cycle 12 --output harmony.json
~~~

Freeze one cycle into a new project:

~~~sh
cargo run -p liminal-cli -- freeze-harmony project.json frozen.json --lane-id 1 --cycle 12
~~~

Export or play the original project normally; enabled harmony lanes are evaluated automatically:

~~~sh
cargo run -p liminal-cli -- export-midi project.json harmony.mid --bars 64
cargo run -p liminal-cli -- play project.json --output-port "output:LIMINAL To Live:0"
~~~

## Automatic feedback semantics

A feedback-enabled lane measures the selected source track over the exact target cycle using the same ten-feature tension model shown in the desktop report. The authored curve and measured score are blended with integer fixed-point arithmetic. Preview replays every prior cycle with its own measured value; playback, late-window rendering, MIDI export, and freeze therefore remain identical.

## Current boundary

This vertical implements weighted chord graphs, tension-conditioned transitions, recent-history shaping, deterministic polyphonic voice leading, diagnostics, persistence, playback/export, and freeze. The lane supports authored curves or validated automatic feedback from an earlier track. Motif development, role-aware drums, and acyclic cross-track collision/response rules share playback, diagnostics, persistence, and freeze/export paths.

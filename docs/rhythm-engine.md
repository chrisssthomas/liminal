# Role-aware rhythm engine

LIMINAL rhythm lanes generate drum parts by musical role rather than applying one pulse template to every instrument. Anchor, backbeat, subdivision, ghost, ornament, fill, counter-rhythm, and texture profiles share exact rational candidate grids but use different visible ranking functions.

## Desktop workflow

1. Select a track and pattern and stop transport.
2. Open **ROLE-AWARE RHYTHM**, choose **NEW LANE**, then select a role and **LOAD ROLE PROFILE**.
3. Set MIDI pitch/channel, exact duration, onset bounds, density, syncopation, regularity, burstiness, rest preference, phrase length, velocity range, ratchet limit, and seed offset.
4. Enter sorted candidate subdivision counts. Enable tuplets before using non-power-of-two divisions such as 12.
5. Enter metrical accents as `time | strength`, one per line.
6. Create the lane, preview a cycle, and inspect the candidate strip. Hovering a position exposes meter, syncopation, role, spacing, burst, and total scores.
7. Freeze a useful cycle to ordinary editable notes. The live lane is disabled automatically.

Multiple role lanes can target the same track and pattern. They remain independent because every decision is scoped by project seed, lane ID, cycle, candidate, and seed offset.

## CLI

~~~sh
cargo run -p liminal-cli -- preview-drum-role project.json --lane-id 1 --cycle 8
cargo run -p liminal-cli -- freeze-drum-role project.json frozen.json --lane-id 1 --cycle 8
~~~

Preview output includes every candidate, the selected hits, phrase position, actual density, ratchet hierarchy, and confidence. Playback, preview, export, tension analysis, reopening, and freeze use the same evaluator.
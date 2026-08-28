# ADR 0004: Native MIDI boundary

Status: accepted.

Use midir behind the isolated liminal-midi crate for platform MIDI access. The
deterministic core and renderer remain unaware of WinMM, CoreMIDI, or ALSA.

On Windows, the desktop application must be built natively. WSL is retained for
portable core testing but is not used as a MIDI bridge to Ableton Live.

Port routes store a direction, human-readable name, and duplicate-name
occurrence rather than a transient global index. A missing or ambiguous route
fails visibly.

MIDI input callbacks write to a bounded queue. Output runs on a dedicated Rust
thread, keeps a bounded diagnostic ring, records send failures, tracks active
notes, and attempts note-off plus CC 123 recovery on stop or worker failure.

Windows virtual-port creation is not implemented because midir does not provide
it. LIMINAL connects to an installed virtual cable or physical output.

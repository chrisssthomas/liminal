# LIMINAL 1.0.4

This update prevents unhealthy Windows MIDI drivers from freezing transport or input controls.

- Opens and closes playback routes on bounded background workers instead of the UI thread.
- Releases playback locks before waiting for native devices.
- Protects Start and Stop against double-clicks and conflicting transitions.
- Shows `STARTING`, `STOPPING`, and `PANICKING` feedback while work is in progress.
- Keeps Panic, MIDI input connection, external Clock setup, and saved Clock reconnection bounded.
- Reports an actionable five-second timeout while keeping LIMINAL interactive.
- Preserves concurrent project edits made while output routes are connecting.

Install 1.0.4 directly over an existing LIMINAL installation with `LIMINAL_1.0.4_x64-setup.exe`; uninstalling first is not required.

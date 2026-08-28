# 0008: Native controller mapping boundary

## Status

Accepted.

## Context

Controller mapping must remain responsive during UI stalls, share MIDI input safely with recording and external Clock, survive project save/reopen, and produce performance actions that replay and freeze identically. Evaluating mappings in React or doing scheduler/disk work in the native MIDI callback would violate those requirements.

## Decision

- Versioned `ControllerMapping` definitions live in `liminal-core` project data and use Serde defaults for older projects.
- `liminal-control` owns source matching, absolute scaling, rising-edge trigger/toggle state, learning, and conversion to typed actions. It has no native I/O, scheduler, Tauri, React, or persistence dependency.
- The native MIDI callback only clones short packets into bounded Clock, recording/UI, and controller queues. It never evaluates projects, schedules notes, locks the UI, or writes disk.
- A Tauri-owned controller worker consumes the controller queue, rereads validated mappings, sends nonblocking scheduler commands, updates runtime diagnostics, and coalesces stopped-state autosave.
- MIDI learn is armed through a command. The worker captures the next supported source; the existing input-status poll commits the mapping through the ordinary undo/validation/autosave boundary. Runtime mapping never depends on that poll.
- V1 targets are procedural probability, quantized scene launch, and track mute. Sources are CC or Note with channel-specific or omni matching. Modes are bounded absolute, rising-edge trigger, and rising-edge toggle.
- Track mute is a first-class performance action. Live mute closes active notes safely, capture stores the exact musical time, replay restores it, and finite-take freeze applies the same boundary.
- Runtime edge/toggle state, learn arming, counters, drops, and latest action/error are not serialized. Mapping definitions are serialized.

## Consequences

Controller behavior is independently testable and remains active without React repainting. Input fan-out is bounded and observable. The architecture adds one small pure crate and one focused adapter module instead of extending the already broad Tauri root or MIDI callback. Transport, seed, and transform/evolution-parameter targets can be added as new typed actions without changing the callback boundary.
# ADR 0015: Application-wide MIDI Panic

## Status

Accepted.

## Context

Route-aware note recovery is precise during ordinary Stop and output reconnect, but it cannot clear voices that a receiving instrument owns outside LIMINAL's current note ledger. A production sequencer also needs an emergency action that remains available while stopped and does not let one disconnected device prevent recovery on healthy outputs.

## Decision

The desktop exposes an always-visible **PANIC** command. During playback the scheduler first sends exact note-offs for its active-note ledger and clears tuning channel ownership. It then broadcasts, on all 16 channels of every configured native destination, Sustain Off (CC 64), All Sound Off (CC 120), Reset All Controllers (CC 121), All Notes Off (CC 123), and centred Pitch Bend.

The playback command uses a bounded request channel and synchronous result with a timeout. When transport is stopped, the command opens each unique configured track or Clock destination directly. Route failures are isolated and returned in a structured report containing attempted/reached routes, successful messages, failures, and unresolved tracked notes.

## Consequences

- Panic can clear Live instruments and hardware even when LIMINAL does not own the stuck voice.
- Muted tracks do not receive scheduled events, but their configured native destinations remain part of an active router so Panic can reach them.
- One failing output does not suppress emergency messages on other outputs.
- Panic is deliberately broader than normal Stop and may reset sustain, controllers, pitch bend, and voices created by another source on the same destination.

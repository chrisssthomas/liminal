# ADR 0022: App-owned Windows MIDI endpoint

## Status

Accepted.

## Context

LIMINAL needs a stable way to send several channelized tracks into Ableton Live
without requiring users to create and maintain a global third-party loopback.
WinMM and `midir` can open existing Windows ports but cannot publish a new one.
Windows MIDI Services provides a Virtual Device App transport whose client
endpoint follows the owning application's lifetime and can expose MIDI 1.0
compatibility to existing DAWs.

## Decision

- The native Windows build hosts one output-only endpoint named `LIMINAL To
  Live` with Windows MIDI Services App SDK RC4.
- Rust owns endpoint discovery, status, routing identity, error projection, and
  reconnection policy. A small C++/WinRT bridge owns only SDK initialization,
  endpoint lifetime, MIDI 1.0-to-UMP conversion, and a bounded batched send
  queue.
- The runtime is a separate, explicit user installation. LIMINAL reports the
  exact unavailable state and official release URL; it does not install an
  unsigned pre-release system component.
- New projects select the owned endpoint only when it is ready. Saved routes are
  never rewritten. Existing MIDI outputs remain supported as fallbacks.
- The endpoint is not used for MIDI input. Live-to-LIMINAL Clock and controller
  paths continue to use a separately selected input endpoint.

## Consequences

The normal Live setup no longer needs a manually created output cable, and the
endpoint disappears cleanly when LIMINAL closes. Builds must retain the pinned
SDK metadata/projection and use matching C++/WinRT headers. Until Windows MIDI
Services reaches a stable runtime supported on the target PC, real-Live
acceptance and installation remain explicit release gates.

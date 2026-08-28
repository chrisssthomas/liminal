# ADR 0012: Bounded output hot reconnect and feature-owned UI modules

## Status

Accepted.

## Context

A native MIDI sink becomes unusable when a Windows MIDI endpoint disappears. Retrying that connection from the scheduler would put device discovery and connection latency on the timing-critical thread; stopping the entire scheduler would also silence unrelated healthy destinations. At the same time, the desktop shell had accumulated transport orchestration, Tauri DTOs, expression metadata, rational-time editing, and tracker rendering in one React module.

## Decision

- Each playback router owns one bounded reconnect worker. Initial connection failure creates a visible reconnecting route instead of rejecting transport; the scheduler reports unavailable sends, continues healthy routes, and exchanges reconnect requests/results through bounded synchronous channels.
- A route has an explicit `connected` or `reconnecting` state plus bounded counters and its last error. Only one outstanding request is allowed per route.
- Reconnection preserves the route-aware active-note ledger. Once a route returns, the scheduler sends exact note-offs and CC 123 for affected tracks, clears only their tuning ownership, and resynchronizes a recovered Clock route with Stop, Song Position Pointer, and Start or Continue.
- Live and final playback DTOs publish route health. React renders that contract without implementing reconnect policy.
- Rust crate roots remain thin façades. Reconnect mechanics live in `reconnect`, route ownership in `routing`, and scheduler recovery policy in `playback/recovery`.
- The React desktop shell remains the orchestration container, while shared DTOs, expression metadata, rational-time input, tracker editing, and route-health rendering live in feature-owned modules with typed callback boundaries.

## Consequences

- A disconnected output does not block timing or terminate playback on healthy outputs.
- Dropped messages and reconnection attempts are visible instead of being treated as successful sends.
- Recovery avoids stuck notes without globally clearing healthy MPE/channel ownership.
- Partial or total initial output outage can arm transport and rejoin in place; input-port hot reconnect is specified separately by ADR 0016.
- The desktop container is smaller and feature code can be tested or changed without editing one monolithic file.

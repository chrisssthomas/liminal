# ADR 0016: Bounded native MIDI input hot reconnect

## Status

Accepted.

## Context

One native input connection feeds four consumers: UI monitoring and recording, external MIDI Clock parsing, controller mapping, and MIDI learn. Recreating those consumers whenever a Windows endpoint disappears would lose queued state, terminate controller workers, and risk opening competing handles to one device. Reconnection and port enumeration also must not occur in the native MIDI callback.

## Decision

`InputMonitor` owns one reconnect worker and stable-ID connection slot. The callback only timestamps and copies each short packet into the existing bounded primary, Clock, and controller-tap queues. Every 250 ms the worker checks whether the exact input ID remains available. It drops a stale connection, updates Clock connection ownership, records diagnostics, and retries the same identity. It never substitutes another index or similarly named endpoint.

Initial absence is also a valid armed state. Saved external-Clock projects and explicitly selected inputs can open as **RECONNECTING**, then recover without replacing the UI/recording receiver, Clock worker, or controller tap. Tauri exposes one status object and an explicit disconnect command; React renders status without implementing reconnection policy.

## Consequences

- Recording, MIDI learn, controller mappings, and Clock parsing resume on their original queues after recovery.
- Missing saved Clock inputs no longer prevent a project from loading.
- Reconnection is unambiguous and bounded, but a device that remains enumerated while internally malfunctioning may require an explicit disconnect/reconnect.
- Physical Windows/virtual-cable disappearance and recovery still require real-device acceptance in addition to deterministic connector tests.

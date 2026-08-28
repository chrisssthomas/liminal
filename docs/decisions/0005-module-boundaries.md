# ADR 0005: Thin crate facades and domain-owned modules

Status: accepted.

## Context

The core, engine, and Tauri adapter accumulated unrelated responsibilities in single `lib.rs` files. This made ownership unclear, increased merge conflicts, and encouraged adapter concerns to reach into musical logic.

## Decision

Crate roots expose intentional APIs through explicit re-exports and contain no implementation beyond module wiring. Modules are divided by responsibility rather than by type size:

- core schema, validation, and deterministic seed derivation;
- engine events/errors, transform evaluation, rendering, transport safety, time math, and persistence;
- MIDI errors, ports, Clock tracking, input monitoring, routing/note recovery, diagnostics, and playback scheduling;
- Tauri runtime construction plus domain-grouped commands and isolated UI, recording, starter-project, and transactional-state helpers.

Tauri handler registration uses module-qualified command paths. Cross-module visibility stays private or `pub(super)`; public visibility is reserved for the crate API. Tests move to dedicated module files and continue exercising private invariants.

## Consequences

Existing downstream imports remain stable. Pure musical code remains independently testable without Tauri. New behavior has an obvious owner, command registration remains auditable in one place, and large changes touch fewer unrelated regions. The module boundary does not change serialized project data or runtime behavior.
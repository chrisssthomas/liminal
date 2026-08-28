# Decision 0028: Feature-sliced desktop composition and thin crate entry point

## Status

Accepted.

## Context

The Tauri crate entry point had accumulated runtime construction, a large command registry, broad shared imports, and adapter exports. React orchestration was also at risk of absorbing motif parsing, command-shape conversion, and feature state. This made independent testing harder and encouraged unrelated code to depend on a monolithic file.

## Decision

Keep `src-tauri/lib.rs` as a thin module/public-facade boundary. Move runtime construction and auditable command registration to `app.rs`. Place each new domain adapter in a focused command module with explicit imports; motif mutation/preview/freeze lives in `motif_commands.rs`, while motif project projection lives in `motif_ui.rs`.

On the React side, split the feature into:

- `MotifPanel.tsx` for interaction and rendering;
- `motifModel.ts` for draft conversion, rational-time parsing, and request construction;
- `useMotifController.ts` for Tauri calls and feature state;
- `desktop/contracts.ts` for transport DTO contracts.

Musical evaluation remains in Rust. TypeScript may parse editor text and map command casing, but must not reproduce selection, constraint, identity, or render logic.

Existing legacy Tauri modules that use the root shared import surface may be migrated incrementally; new feature modules must use explicit imports and may not expand that surface.

## Consequences

- Application composition, adapter commands, projection, UI state, parsing, and musical algorithms are independently testable.
- The Tauri entry point drops from a long executable module to a small facade; the command table remains centralized and auditable in `app.rs`.
- Motif changes do not add state or parsing branches to `LiminalDesktop` beyond one composed hook and panel.
- The remaining legacy wildcard imports are visible technical debt rather than a pattern to copy.
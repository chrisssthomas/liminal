# ADR 0013: Step grid as a projection of rational authored events

## Status

Accepted.

## Context

The product requires both an authoritative tracker and a fast visual step grid, but explicitly prohibits incompatible editor formats and fixed 16-step assumptions. A client-only grid model would lose arbitrary tuplets, polymetric lengths, event identities, undo history, and deterministic persistence.

## Decision

- The grid reads the same `NoteEvent` projection as the tracker and never stores a parallel step pattern.
- Pattern summaries expose their normalized rational length. Cell position and default duration are exact fractions of that length.
- A pattern whose length is an integral number of sixteenths opens at that natural resolution: for example 15/4, 4/1, and 21/4 beats open as 15, 16, and 21 steps. The musician may choose any resolution from 1 through 64.
- Cell insertion is a validated Rust transaction. It assigns a stable event ID, creates authored provenance, uses the track channel policy, rejects duplicate pitch/onset cells and invalid bounds, and enters the normal undo/autosave path.
- Cell removal uses the existing event deletion command. Transform-evaluated previews stay read-only until frozen.
- The React grid is a feature module with a typed callback boundary. Exact musical validation and project mutation remain in Rust.

## Consequences

- Tracker and grid edits are immediately interchangeable and export identically.
- Polymetric patterns do not undergo forced bar-length conversion.
- Changing visual resolution changes cell placement only; it does not quantize existing off-grid authored notes.
- Existing notes outside the visible pitch range remain intact, and the grid initially frames the active pattern’s lowest pitch.

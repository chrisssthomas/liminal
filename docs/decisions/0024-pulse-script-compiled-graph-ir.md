# ADR 0024: Compile PulseScript into the visual graph IR

## Context

The product brief requires a safe textual musical language with deterministic
randomness, bounded execution, reusable pure definitions, useful compiler
errors, and visual-node parity. Implementing an interpreter alongside the graph
evaluator would create two musical engines and put unbounded work near the
scheduler.

The existing transform graph already supplies validation, conditions, seeded
domains, preview diagnostics, provenance, playback, export, persistence, and
freeze. It lacked weighted parameter choice and a text compiler.

## Decision

Create an isolated `liminal-script` crate with separate lexer, parser, and
compiler modules. The crate has no filesystem, network, MIDI, Tauri, scheduler,
or clock dependency. It accepts source text and a first node ID, enforces fixed
source/token/list/definition/depth/node budgets, rejects recursion, type-checks
built-in arguments, and returns ordinary `TransformNode` values.

Named definitions are pure bounded compile-time expansions. Cycle modulo and
seeded probability conditions compile to existing `TransformCondition` values.
`choose(values, weights, seed)` compiles to a new serializable
`IntegerParameterPattern::WeightedChoice`, evaluated by the existing seeded
parameter path and exposed in the visual parameter editor.

Desktop CHECK compiles and validates without mutation. Apply compiles into a
cloned project, validates the complete graph, and commits atomically while
transport is stopped. The CLI can apply the same source to a project file.

## Consequences

PulseScript cannot perform arbitrary operating-system actions or block the
scheduler because no script interpreter runs during playback. Script-generated
material has the same WHY traces and freeze/export semantics as visual nodes.

The initial compiler intentionally supports a strict subset of the eventual
language and transform catalogue. History queries and richer expressions will
require explicit typed IR additions; they will not be emulated with hidden
state or a second evaluator.

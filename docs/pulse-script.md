# PulseScript reference

PulseScript is LIMINAL's bounded textual front end for the visual pattern graph.
It compiles to the same `TransformNode` representation used by preview,
playback, diagnostics, MIDI export, freeze, save/reopen, and the visual editor.
It is not a general-purpose scripting runtime.

## First program

```text
# Define a reusable, pure compile-time pipeline.
def lift = transpose(semitones=7)
  |> scale_quantize(root=2, mask=2741);

# The main pipeline always starts from the selected pattern's seed events.
seed |> use(name=lift)
  |> ratchet(
       count=choose([2, 3], weights=[8, 2], seed=17),
       gate=700
     ) when cycle % 4 == 3;
```

Use **CHECK** to compile without changing the project. A successful check shows
the node, definition, and bounded instruction counts. **REPLACE GRAPH FROM
SCRIPT** validates a cloned project and atomically replaces only the selected
track's active-pattern graph. The resulting visual nodes can be reordered,
configured, previewed, or frozen normally.

The CLI provides the same compiler:

```sh
cargo run -p liminal-cli -- apply-script project.json phrase.pulse output.json --track-id 3
```

## Syntax

- `# comment` and `// comment` are ignored.
- A pipeline is a transform call or calls joined by `|>`.
- `seed |> ...` explicitly names the authored pattern source.
- End a top-level pipeline with a newline or `;`.
- `def name = ...` creates a pure named compile-time definition.
- `use(name=name)` expands a definition. Forward references are accepted;
  recursive definitions are rejected.
- Arguments are named and integer-valued. Unknown, missing, duplicate, or
  out-of-range arguments are compile errors with line and column.

## Conditions

Apply a transform on one cycle position:

```text
reverse() when cycle % 8 == 7
```

Apply it with a scoped deterministic probability in thousandths:

```text
seeded_thin(probability=700, seed=10)
  when chance(probability=350, seed=44)
```

These compile directly to the visual **Every** and **Seeded Probability** node
conditions.

## Seeded weighted choice

Any supported numerical transform slot can use a weighted choice:

```text
ratchet(
  count=choose([2, 3, 5], weights=[8, 3, 1], seed=17),
  gate=700
)
```

One positive integer weight is required per value. Selection is scoped by the
project seed, graph target, node, parameter slot, cycle, and explicit seed.
The result is stored as the visual **Seeded Weighted Choice** parameter pattern,
so text and graphical editing use one evaluator.

## Built-ins in the current compiler slice

| Function | Required arguments |
| --- | --- |
| `transpose` | `semitones` |
| `reverse` | none |
| `rotate` | `numerator`, `denominator` |
| `repeat` | `times` |
| `fragment` | `parts`, `index` |
| `ratchet` | `count`, `gate` |
| `swing` | `steps`, `amount` |
| `velocity_scale` | `amount` |
| `duration_gate` | `amount` |
| `timing_nudge` | `micros` |
| `scale_quantize` | `root`, `mask` |
| `limit_leap` | `max` |
| `register_fold` | `low`, `high` |
| `seeded_thin` | `probability`, `seed` |
| `ghost_derive` | `probability`, `velocity`, `seed` |

`amount`, `count`, pitch fields, and other graph-parameter slots accept either
an integer or `choose(...)`. Rotate's rational denominator and seed fields are
compile-time integers.

## Safety limits

Compilation performs no file, network, MIDI, subprocess, or clock access.
Only the desktop/CLI adapter reads the explicitly selected script file.

- source: at most 65,536 UTF-8 bytes;
- tokens: at most 4,096;
- named definitions: at most 64;
- arguments per call: at most 16;
- list values: at most 256;
- expanded graph: at most 64 nodes;
- definition expansion: at most eight levels;
- recursion: prohibited.

There is no runtime interpreter on the scheduler thread. Compilation happens
before project commit, and playback only evaluates the prevalidated graph IR.

## Current boundary

This is the first Stage 4 vertical slice. Maps, ranges, general arithmetic and
Boolean expressions, event/track references, scale/chord lookup by name,
history queries, parameterised user functions, the rest of the transform
catalogue, and project-persisted source documents remain under implementation.
The compiled graph itself is persisted and reopens deterministically; keep the
`.pulse` source file when using the CLI or copy editor text separately.

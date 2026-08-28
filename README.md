# LIMINAL

LIMINAL is a deterministic, evolving MIDI sequencer for composed algorithmic music. The current implementation includes four-track independent multi-output sequencing, tracker note and channel-expression editing, MIDI input recording, native MIDI learn and controller mapping, exact beat/bar/custom/common-polymetric scenes with selectable evolution reset, an editable replayable performance-action timeline and finite takes, native Ableton Link tempo/phase/transport sync, MIDI Clock master and slave modes, an ordered typed pattern-transform graph with branching, reusable subgraphs, exact polymetric/crop/redistribution/interlock, Euclidean accent/redistribution, tuplet, phrase-fill, accent-map, ghost, tie, release, and velocity-articulation operators, diagnostics, and freeze, lossless explicit project-seed control, a bounded PulseScript compiler/editor/CLI that emits the visual graph IR with cycle conditions, pure named definitions, and seeded weighted choices, deterministic procedural and stateful evolution with inspectable weighted-urn fatigue/recovery plus directed approach, retreat, bounded-oscillation, and rise/reset trajectories, a fixed-point transparent tension analyzer with ten user-weighted feature contributions, plus explicit weighted harmony graphs with tension curves, bounded anti-repeat memory, diagnostic polyphonic voice leading, and an identity-scored motif-development grammar with ten constrained operations, role-aware drum generation with eight musically distinct profiles, acyclic multi-source cross-track alignment/gap/answer/density/ghost rules, automatic transparent tension feedback for harmony, bounded anti-repeat memory, candidate diagnostics, shared playback/export, and freeze in the desktop and CLI, crash-safer autosave, timing percentiles, and deterministic Standard MIDI File Type 0/1 import plus Type 1 export, and Scala SCL/KBM microtuning with pitch-bend, channel-per-note, and MPE output.

The native Windows build can publish its own app-lifetime `LIMINAL To Live` endpoint through Microsoft Windows MIDI Services RC4; the UI and CLI report whether the separately installed runtime is ready. The broader transform, evolution, controller-target, and graphical editing systems remain under implementation. Native Ableton Link, external MIDI Clock following, independent multi-device routing, application-wide MIDI Panic, and the first production controller-mapping vertical are implemented; real-device acceptance is still required. The verified boundary is maintained in the implementation-status document.

Start with the [15-minute getting-started guide](docs/getting-started.md) and [updating guide](docs/updating.md). See the [full usage guide](docs/user-guide.md), [PulseScript reference](docs/pulse-script.md), [harmony/voice-leading reference](docs/harmony-engine.md), [motif-development reference](docs/motif-engine.md), [tension-model reference](docs/tension-model.md), [project file format](docs/project-file-format.md), [architecture overview](docs/architecture/overview.md), and [Ableton Live setup](docs/ableton-live.md).

## Develop from Ubuntu WSL

WSL is the primary development shell. From Ubuntu:

```sh
cd /mnt/c/Users/nikea/Documents/Coproduction/liminal
bash scripts/check-wsl          # Linux UI/core build, tests, strict Clippy
bash scripts/from-wsl check     # Windows MSVC/Tauri compile
bash scripts/from-wsl test      # Complete Windows test/lint matrix
bash scripts/from-wsl dev       # Launch the Windows app from WSL
bash scripts/from-wsl bundle    # Build .exe, MSI and NSIS installers
bash scripts/from-wsl install   # Install or upgrade the generated MSI in place
```

The Windows-target commands are launched from WSL but intentionally use the Windows Rust/MSVC, Node, WebView2, and installer toolchain. The resulting application accesses the same native MIDI ports as Ableton Live without requiring a Windows development workflow. Linux and Windows dependencies are refreshed with `npm ci` so native Node packages are not reused across operating systems.

A matching GitHub Actions workflow at `.github/workflows/windows.yml` builds the Linux core and publishes the Windows executable and installers on a Windows runner.

## Headless tools

```sh
cargo run -p liminal-cli -- import-midi source.mid imported-project.json
cargo run -p liminal-cli -- apply-script project.json phrase.pulse scripted.json --track-id 3
cargo run -p liminal-cli -- analyze-tension scripted.json --track-id 3 --cycle 12
cargo run -p liminal-cli -- preview-harmony scripted.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- freeze-harmony scripted.json frozen.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- preview-motif scripted.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- freeze-motif scripted.json motif-frozen.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- preview-drum-role scripted.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- freeze-drum-role scripted.json drums-frozen.json --lane-id 1 --cycle 12
cargo run -p liminal-cli -- preview-relationships scripted.json --bars 8
cargo run -p liminal-cli -- render imported-project.json --bars 16
cargo run -p liminal-cli -- export-midi imported-project.json output.mid --bars 16
cargo run -p liminal-cli -- ports
cargo run -p liminal-cli -- ports  # includes built-in endpoint/runtime status
```

See [implementation status](docs/implementation-status.md) for incomplete features and the exact acceptance gates.
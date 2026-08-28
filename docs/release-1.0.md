# LIMINAL 1.0 release boundary

LIMINAL 1.0 is the first supported standalone Windows release for composing,
performing, recording, and exporting deterministic generative MIDI. Development
remains WSL-first; the shipped application is a native Windows desktop app.

## Supported 1.0 workflow

- Windows 11 x64 with Ableton Live or another MIDI-capable host.
- Native MSI in-place install and upgrade, NSIS setup, or portable executable.
- App-owned `LIMINAL To Live` output when the matching Microsoft Windows MIDI
  Services runtime is installed; ordinary hardware and virtual MIDI outputs are
  supported from the same routing selector.
- Four independent tracks, scenes, exact rational timing, tracker/grid editing,
  typed MIDI expression, generative rhythm/harmony/motif/evolution systems,
  transforms and PulseScript, controller learn, Link, MIDI Clock, MPE, project
  save/recovery, MIDI import/export, Panic, and route reconnection.
- Ableton Link for tempo/phase synchronization and MIDI for notes/controllers.
  LIMINAL is a standalone sequencer; a VST is not required for the 1.0 workflow.

## Release gates

The 1.0 version and tag are created only after all of these pass:

1. Ubuntu WSL build, core tests, and strict Clippy.
2. Native Windows production UI build, full Rust test suite, and strict Clippy.
3. Clean GitHub Actions Linux and Windows jobs, including a Windows installer
   artifact and a high-severity npm audit gate.
4. MSI in-place upgrade from the previous installed version without removing
   projects or requiring a manual uninstall.
5. `LIMINAL To Live` appears in Ableton Live, sends notes on the four starter
   channels, and performs Start/Clock/Stop without stuck notes.
6. Ableton Link joins a real Live session and follows tempo/phase.
7. Five-minute playback/replay smoke with zero unresolved active notes and a
   retained timing report.

## Deliberately after 1.0

Type-2/SMPTE MIDI import, SysEx/meta-event authoring, native file pickers,
broader controller targets, deeper graphical automation lanes, remaining
research transforms/evolution operators, a companion plug-in, eight-hour soak
automation, and signed public distribution are roadmap work. Their absence does
not make the supported 1.0 sequencing workflow partial or unsafe; unsupported
features remain explicit rather than being silently approximated.

See [Getting started](getting-started.md), [Ableton Live setup](ableton-live.md),
and [Implementation status](implementation-status.md).

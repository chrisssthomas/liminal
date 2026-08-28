# Ableton Live 12 setup

LIMINAL connects to Live as a standalone external MIDI sequencer. Its app-owned `LIMINAL To Live` endpoint carries notes and controllers; Ableton Link separately synchronizes tempo, beat phase, and optionally start/stop.

LIMINAL should not run as a VST for this workflow. The desktop owns multiple independent tracks, MIDI channels and hardware ports, while Link supplies tight synchronization without coupling the sequencer lifecycle to a Live track.

## Built-in Windows MIDI endpoint

The native Windows build hosts `LIMINAL To Live` with Microsoft Windows MIDI Services' Virtual Device App transport. It creates a device-side endpoint for LIMINAL and a client endpoint for Live, and removes both when LIMINAL exits. The endpoint advertises MIDI 1.0 compatibility so WinMM clients such as Live can use it. Microsoft describes this app-lifetime model in its [Virtual Device App documentation](https://microsoft.github.io/MIDI/kb/virtual-device-app/).

The host API depends on the matching Windows MIDI Services App SDK Runtime. LIMINAL currently targets Microsoft's [RC4 runtime](https://github.com/microsoft/MIDI/releases/tag/rc-4). RC4 is a pre-release, its installer is unsigned, and Microsoft notes ABI compatibility requirements; installing it is an explicit system-level choice. LIMINAL therefore reports **Runtime Required** with the official release URL rather than installing it silently. Restart Windows after installing or updating this runtime before opening LIMINAL or Live; this ensures the service and its WinMM bridge load the same installed version.

When the runtime is available, new projects route to the owned endpoint automatically. Saved projects retain their explicit routing. If the runtime is unavailable or inappropriate for the machine, install a third-party MIDI 1.0 loopback and select it in the same output list. A separate loopback input is still required when LIMINAL must follow MIDI Clock sent by Live, because the built-in endpoint is intentionally output-only.

## Configure Live
1. Open Settings, then Link, Tempo and MIDI, then MIDI.
2. Locate `LIMINAL To Live` under MIDI Ports.
3. For its Input, enable Track.
4. Leave Sync off for note-only routing.
5. Enable Remote only if the cable controls mapped Live parameters.
6. Create a MIDI track and load an instrument.
7. Set MIDI From to `LIMINAL To Live`.
8. Select the channel, or All Channels during testing.
9. Set Monitor to In, or arm the track and use Auto.

Ableton's MIDI port reference is:
<https://help.ableton.com/hc/en-us/articles/209774205-Live-s-MIDI-Settings>

Do not enable Sync input and output on both ends of one cable. Ableton warns
that this creates feedback.

## Configure LIMINAL

1. Run the native Windows desktop build and confirm **Built-in MIDI Port** says **Online**.
2. New projects select `LIMINAL To Live` automatically. For an older saved project, choose it in MIDI Routing and use **Route All Tracks Here**.
3. Confirm each track shows **Native MIDI**.
4. Press Start and confirm Live's MIDI activity indicator flashes.
5. Press Stop and verify no notes remain active. If Live still holds a voice or controller state, press LIMINAL **Panic**; it works during playback or while stopped.

LIMINAL never guesses a third-party hardware or synthesizer output. It only selects its own endpoint automatically; saved routes remain unchanged.

### If the endpoint disconnects

While transport is active, the **OUTPUT HEALTH** list shows each configured destination as **ONLINE** or **RECONNECTING**. Start remains available when a saved Live cable is temporarily missing: LIMINAL arms that route and joins it when the same endpoint appears. It also retries a route lost during playback on a bounded background worker while other destinations continue. When the same named endpoint returns, LIMINAL releases the affected active-note ledger with exact note-offs and CC 123 before resuming that route. Dropped packets and attempt/recovery counts remain visible.

For acceptance testing, unplug or disable only the dedicated endpoint after a sustained chord, confirm the row changes to **RECONNECTING**, restore it, and confirm it returns to **ONLINE** without restarting LIMINAL. Then press **PANIC**, confirm the status reports the restored route, press Stop, and verify `active_notes_remaining` is zero. This software path is automated, but the exact Windows MIDI Services/Live combination must still pass this real Live test.

## Make Live follow LIMINAL MIDI Clock

1. Use a dedicated virtual cable where possible.
2. In Live Settings > Link, Tempo & MIDI, enable Sync for that cable's Input.
3. Enable Live's EXT transport switch.
4. In LIMINAL, choose that cable under CLOCK OUTPUT and enable MIDI CLOCK while stopped.
5. Start LIMINAL. It emits Start, 24 PPQN Clock, and Stop messages.
6. Adjust Live's MIDI Clock Sync Delay only after measuring the metronomes.

Ableton notes that Live's Play/Stop controls do not control transport while EXT sync is active and recommends a dedicated port for clock stability. Do not enable Sync back from Live to LIMINAL on the same cable.

## Make LIMINAL follow Live MIDI Clock

Use this only when Live must be the transport master and Link is unsuitable.

1. Create a second dedicated virtual cable from Live to LIMINAL.
2. In Live Settings > Link, Tempo & MIDI, enable **Sync** for that cable's Output.
3. In LIMINAL, select the matching native port under **INPUT MONITOR**.
4. Enable **FOLLOW EXTERNAL MIDI CLOCK** while stopped.
5. Press LIMINAL **START** to arm its output routes.
6. Start, continue, reposition, or stop Live. LIMINAL consumes MIDI Start, Continue, Stop, Song Position Pointer, and 24-PPQN Clock.
7. Confirm the LIMINAL readout reaches **RUNNING**, reports the expected BPM, and shows bounded jitter.
8. Disable and restore only the Live-to-LIMINAL cable. Confirm **INPUT RECONNECTING** becomes **INPUT ONLINE** and Clock/controller messages resume without reselecting the port.

Do not return Clock to Live on the same path. Enabling follower mode automatically disables LIMINAL's Clock master and Link modes. This path has automated parser, scheduler, and input disappearance/recovery tests, but its end-to-end transport latency and drift must still be recorded with the chosen virtual cable before timing acceptance.

## Receive polyphonic microtuning and MPE

For a microtonal chord instrument, use an MPE-capable Live instrument or plug-in:

1. Route one LIMINAL track to the virtual cable and set the corresponding Live MIDI track to **All Channels**. Do not filter it to a single channel.
2. Enable MPE in the instrument and choose the same lower/upper zone and member-channel count configured in LIMINAL.
3. Set the instrument's per-note pitch-bend range to the exact LIMINAL value. A mismatch produces consistently wrong pitches even though MIDI activity appears normal.
4. Set Monitor to **In**, play a chord, release it, and confirm no voice remains held. LIMINAL assigns a stable channel to every active note and resets bend after its note-off.
5. Use the tuning diagnostic table before playback to confirm the outgoing MIDI note, bend value, and residual cents error for each key.

Live's MIDI track may record this as channelized notes plus pitch bends. The Scala definition itself is stored in the LIMINAL project; it is not transmitted through MIDI 1.0, so keep the receiving instrument preset and bend-zone settings with the Live Set.

## Verify the endpoint

List stable port IDs and the built-in endpoint state:

~~~powershell
cargo run -p liminal-cli -- ports
~~~

A healthy native Windows run reports `Managed virtual output: Ready` and lists `output:LIMINAL To Live:managed`. The managed endpoint is output-only, so the CLI loopback probe applies only to an optional bidirectional third-party cable.

## Probe Link peer discovery

The headless probe joins a Link session without opening a MIDI port or sending
notes:

~~~powershell
cargo run -p liminal-cli -- link-probe --seconds 10
~~~

It prints the native Link snapshot and exits successfully when at least one peer
is found. A probe while Live 12 was running on this PC returned zero peers. Enable Link
in Live and rerun; if it still returns zero, check the Windows network/firewall
permissions before completing the real-peer acceptance capture.

## Synchronize with Ableton Link

Link is the preferred sync mode when Live and LIMINAL run on the same machine or
local network. It does not carry notes, so keep the `LIMINAL To Live` endpoint configured
with Track enabled.

1. In Live Settings > Link, Tempo & MIDI, enable **Show Link Toggle**.
2. Turn on Live's **Link** button.
3. In LIMINAL's Ableton Link panel, enable **Enable Link**.
4. Leave Quantum at 4 beats for bar-aligned 4/4 starts, or choose another shared
   launch quantum.
5. Wait for the LIMINAL readout to show at least one peer. It displays session
   tempo and current phase.
6. Press Start in either application. LIMINAL maps its scheduler epoch to the
   next shared quantum and follows session tempo changes.
7. To share Play/Stop intent, enable **Start / Stop Sync** in LIMINAL and the
   corresponding Start Stop Sync option in Live.

Use either Link or MIDI Clock/EXT for musical synchronization, not both at once.
With Link, leave Live's EXT switch off and normally leave MIDI CLOCK off in
LIMINAL. The native adapter uses Ableton's official Link engine:
<https://ableton.github.io/link/>

Link has automated local-session coverage on Windows and WSL. The peer count,
phase, tempo propagation, quantized delayed scheduler start, and transport intent
paths are implemented. The remaining acceptance step is a captured run against a
real Live peer on this machine.

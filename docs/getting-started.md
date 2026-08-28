# Getting started with LIMINAL

This is the shortest route from a fresh install to hearing LIMINAL drive Ableton Live. LIMINAL runs as a native Windows desktop sequencer even when you build and maintain it from Ubuntu WSL.

## 1. Install or update

Close LIMINAL, then run the newest `LIMINAL_*_x64-setup.exe`. It updates the current-user installation in place; do not uninstall first. MSI is reserved for administrator-managed deployment. Developers can build and install from Ubuntu WSL:

```sh
cd /mnt/c/Users/nikea/Documents/Coproduction/liminal
bash scripts/from-wsl bundle
bash scripts/from-wsl install
```

The second command installs or upgrades the current-user setup package. Projects are ordinary JSON files and are not removed by an upgrade.

## 2. Connect notes to Ableton Live

LIMINAL is a standalone MIDI sequencer. On Windows it publishes an app-owned endpoint named `LIMINAL To Live`; the endpoint exists while LIMINAL is open and carries notes, controllers, and optional outgoing MIDI Clock.

1. Open LIMINAL and check **MIDI Routing → Built-in MIDI Port**.
2. If it says **Runtime Required**, use **Open Microsoft Download** and install the x64 package from Microsoft's matching [Windows MIDI Services RC4 release](https://github.com/microsoft/MIDI/releases/tag/rc-4). RC4 is currently a pre-release and its installer is unsigned; review Microsoft's release notes and Windows warning before installing it. Restart Windows after installing this system runtime, then open LIMINAL and press **Refresh MIDI Ports** if needed.
3. In Live, open **Settings → Link, Tempo & MIDI**.
4. Under MIDI Ports, enable **Track** for the `LIMINAL To Live` input.
5. Create MIDI tracks in Live and load instruments on them.
6. On each Live track, set **MIDI From** to `LIMINAL To Live`, select the intended channel, and set **Monitor** to **In**.
7. New LIMINAL projects route all tracks to the built-in endpoint automatically when it is online. For an older project, choose it under **MIDI Routing** and press **Route All Tracks Here**.
8. Press **Start**. The Live MIDI indicator should flash and each track should receive its assigned channel.

Start and Stop show an explicit transition state while native ports connect or close. If a Windows MIDI driver does not answer within five seconds, LIMINAL reports a timeout and remains interactive. Refresh the MIDI list or choose another output, then retry; restarting the app is not required.

The starter project uses separate channels for Drums, Bass, Harmony, and Lead. During first testing, select **All Channels** on one Live track to rule out a channel mismatch. If you do not want to install the preview runtime, an existing MIDI 1.0 loopback such as loopMIDI remains a supported fallback and appears in the same output selector.

## 3. Synchronize transport

Ableton Link is the recommended clock mode when LIMINAL and Live run on the same PC.

1. In Live, show and enable the **Link** toggle.
2. In LIMINAL, open **Perform** in the lower tool dock and enable Link.
3. Use a four-beat quantum for bar-aligned 4/4 launches.
4. Keep Live's **EXT** switch off and LIMINAL's **MIDI CLOCK** switch off.

Link carries tempo, phase, and optional start/stop intent. It does not carry MIDI notes, so the virtual cable remains necessary. Use MIDI Clock only for devices or workflows that cannot use Link. Never run Link and MIDI Clock as competing masters.

## 4. Learn the workspace

- The left column holds tracks, scenes, MIDI outputs, input monitoring, and controller learn.
- The upper workspace is the pattern editor. **Tracker** gives exact rational timing and expression data; **Grid** gives fast visual note editing.
- The lower tool dock shows one musical system at a time: transforms, rhythm, harmony, motif, cross-track relations, long-form evolution, performance, project files, or this guide.
- The header keeps transport, Panic, undo/redo, tempo, seed, and Clock visible.

A useful first pass is: choose Harmony, preview a voice-led cycle, freeze it when you like the result, add a Transform, capture a Scene, then save the project.

## 5. Save, export, and recover

Open **Project** in the tool dock. Save LIMINAL projects as JSON so every generator, seed, scene, route, and edit remains reproducible. Export MIDI when you want fixed clips in Live. LIMINAL writes a backup sidecar and can recover it after an interrupted save.

## 6. If nothing plays

1. Confirm the selected LIMINAL output says **ONLINE**.
2. Confirm Live has **Track** enabled for the virtual cable input.
3. Use **Monitor In**, or arm the Live track with Auto monitoring.
4. Temporarily use **All Channels** in Live.
5. Confirm an instrument is loaded and Live's MIDI activity indicator flashes.
6. Press LIMINAL's red **Panic** button if a receiver holds notes or controller state.

See [Ableton Live setup](ableton-live.md) for Clock, Link, MPE, reconnection, and diagnostic details.

## Why LIMINAL is not a VST

The standalone app is the best fit for the current design: it owns multiple sequencer tracks, independent MIDI channels, hardware outputs, scenes, files, input recording, and synchronization. Putting that entire application inside one Live plug-in would complicate routing and lifecycle behaviour without improving note delivery.

Live can route MIDI produced by a VST plug-in to another track, but that workflow is most useful for a small single-track MIDI effect. A future LIMINAL companion plug-in should therefore expose the headless engine for one track or pattern while sharing project data with the desktop app. It should not replace the standalone sequencer.

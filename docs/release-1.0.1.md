# LIMINAL 1.0.1

LIMINAL 1.0.1 is the Windows startup hotfix for the initial 1.0 package.

## Fixed

- Release executables now use the Windows GUI subsystem and do not open a console window.
- The desktop window is created without synchronously initializing Windows MIDI Services.
  A stopped, restarting, or unavailable MIDI service can no longer prevent the application UI
  from appearing.
- New projects retain the stable `LIMINAL To Live` route without querying the runtime during
  project creation. The existing port refresh and route-reconnection paths bring it online when
  the service is available.
- The higher patch version guarantees that the MSI replaces 1.0.0 through the existing in-place
  upgrade path; no uninstall is required.

## Verification

- 51 native application tests pass, including managed default routing without a runtime probe.
- Strict application Clippy passes with warnings denied.
- The production Vite build and Tauri Windows bundles complete successfully.
- The final bundled executable reports PE subsystem `2` (`Windows GUI`).
- A native smoke test creates a responding window titled `LIMINAL` while `MidiSrv` is unavailable,
  then exits cleanly without a console.

# LIMINAL 1.0.3

This update makes application startup independent from Windows MIDI driver health.

- Loads the project and desktop before MIDI discovery finishes.
- Moves native MIDI input/output enumeration onto bounded background workers.
- Makes virtual-port status inspection non-blocking.
- Initializes the built-in Windows MIDI Services endpoint in the background.
- Returns a clear timeout after three seconds while leaving the application responsive.
- Avoids waiting on a stuck MIDI Services call during application shutdown.

Install 1.0.3 directly over 1.0.2 with `LIMINAL_1.0.3_x64-setup.exe`; uninstalling first is not required. The WSL install script now uses this current-user updater instead of requiring an administrator-managed MSI removal.

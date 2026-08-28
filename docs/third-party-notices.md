# Third-party notices

LIMINAL uses open-source dependencies recorded in Cargo.lock and
package-lock.json.

The native Ableton Link adapter vendors:

- rusty_link 0.4.9, licensed GPL-2.0-or-later. Its complete license is at
  vendor/rusty_link/LICENSE.
- Ableton Link, licensed GPL-2.0-or-later. Its license and attribution are at
  vendor/rusty_link/link/LICENSE.md and
  vendor/rusty_link/link/GNU-GPL-v2.0.md.
- Standalone Asio components used by Link; their license is retained at
  vendor/rusty_link/link/modules/asio-standalone/asio/COPYING.

The vendored adapter was locally changed only to replace build-time bindgen with
checked-in minimal C declarations, allowing WSL-first development and Windows
MSVC builds without requiring a separate LLVM installation. Upstream source and
license files remain in the vendor directory.
The app-owned Windows MIDI endpoint builds against Microsoft Windows MIDI Services App SDK 1.0.17-rc.4.25 and generated Microsoft C++/WinRT projection headers, both under the MIT License. Provenance, version information, and the retained license are in `vendor/windows-midi-services/`.

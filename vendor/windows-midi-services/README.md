# Windows MIDI Services build inputs

LIMINAL's native Windows virtual endpoint is compiled against Microsoft Windows
MIDI Services App SDK `1.0.17-rc.4.25` (NuGet package
`Microsoft.Windows.Devices.Midi2`). The package is MIT licensed.

`sdk/` contains the unpacked official SDK package. `projection/` contains the
C++/WinRT projection generated from its WinMD with the Windows 11 SDK 10.0.26100
`cppwinrt.exe` version 2.0.250303.1. Generated headers must match the C++/WinRT
headers supplied by the Windows SDK used to compile the application.

Source package SHA-256:

`D0A420E724154AAF707CBCEEFDE0E355B0B6D9DCD37160F767BFAC6A9C9A86E6`

Runtime binaries are not bundled or installed by LIMINAL. Users who choose the
app-owned endpoint install Microsoft's matching RC4 App SDK Runtime separately:
<https://github.com/microsoft/MIDI/releases/tag/rc-4>.

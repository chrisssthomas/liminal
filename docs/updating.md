# Updating LIMINAL on Windows

LIMINAL 0.2.0 and later Windows packages are configured for in-place upgrades.

## Normal update

1. Save the current project and close LIMINAL.
2. Download or build a newer version.
3. Run the newer `LIMINAL_*_x64-setup.exe` over the installed version.
4. Start LIMINAL and load the project.

Do not uninstall the old version. The setup executable runs in current-user mode, replaces the superseded application files in `%LOCALAPPDATA%\LIMINAL`, and retains user project files.

The current-user setup executable is the canonical package for normal installs and updates. MSI remains available for administrator-managed deployment, but updating an administrator-managed MSI requires elevation. Switching installer families can leave a stale Windows installer record even though the application files update correctly.

## Update from Ubuntu WSL

```sh
cd /mnt/c/Users/nikea/Documents/Coproduction/liminal
bash scripts/from-wsl bundle
bash scripts/from-wsl install
```

`bundle` runs the UI build, Rust test suite, strict Clippy, and native Tauri packaging. `install` selects the newest generated current-user setup executable and runs its silent in-place update mode. It refuses to continue while LIMINAL is running.

## Why there is no automatic updater yet

A trustworthy network updater requires signed update artifacts, a protected signing key, and an HTTPS release endpoint. Those release credentials do not belong in the repository. Until that release infrastructure exists, the manually downloaded current-user setup executable is the safe update path; the application must not download or execute an unsigned package.

The stable application identifier and MSI upgrade code must never be changed as part of a rename or visual redesign. If either identity needs to change, treat it as an installer migration and test old-to-new upgrade behaviour explicitly.

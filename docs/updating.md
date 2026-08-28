# Updating LIMINAL on Windows

LIMINAL 0.2.0 and later Windows packages are configured for in-place upgrades.

## Normal update

1. Save the current project and close LIMINAL.
2. Download or build a newer version.
3. Run the newer MSI over the installed version.
4. Start LIMINAL and load the project.

Do not uninstall the old version. The MSI uses the stable upgrade code `9468005f-3826-5792-a040-a79614704c84`, so Windows recognizes a newer package as the same product, removes the superseded application files, and retains user project files.

Prefer staying with the installer family you originally chose. MSI is the canonical package for development and managed upgrades. NSIS remains available as a current-user installer, but switching between MSI and NSIS can create separate Windows installer records.

## Update from Ubuntu WSL

```sh
cd /mnt/c/Users/nikea/Documents/Coproduction/liminal
bash scripts/from-wsl bundle
bash scripts/from-wsl install
```

`bundle` runs the UI build, Rust test suite, strict Clippy, and native Tauri packaging. `install` selects the newest generated MSI and invokes Windows Installer in passive, no-restart mode. It refuses to continue while LIMINAL is running.

## Why there is no automatic updater yet

A trustworthy network updater requires signed update artifacts, a protected signing key, and an HTTPS release endpoint. Those release credentials do not belong in the repository. Until that release infrastructure exists, the signed/manual MSI upgrade is the safe update path; the application must not download or execute an unsigned package.

The stable application identifier and MSI upgrade code must never be changed as part of a rename or visual redesign. If either identity needs to change, treat it as an installer migration and test old-to-new upgrade behaviour explicitly.

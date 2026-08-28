param(
    [ValidateSet("check", "test", "dev", "bundle", "install")]
    [string]$Task = "test"
)

$ErrorActionPreference = "Stop"
$ProjectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$CargoExecutable = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$TargetDirectory = Join-Path $ProjectRoot "target-win"

if (-not (Test-Path -LiteralPath $CargoExecutable)) {
    throw "Windows Rust is missing. Install it with rustup before building the Windows target."
}
if (-not (Get-Command npm.cmd -ErrorAction SilentlyContinue)) {
    throw "Windows Node.js/npm is missing."
}

$env:CARGO_TARGET_DIR = $TargetDirectory
$env:CARGO_HOME = Join-Path $env:USERPROFILE ".cargo"
$env:Path = "$(Join-Path $env:CARGO_HOME 'bin');$($env:Path)"

function Assert-NativeSuccess([string]$Step) {
    if ($LASTEXITCODE -ne 0) {
        throw "$Step failed with exit code $LASTEXITCODE."
    }
}

Push-Location $ProjectRoot
try {
    switch ($Task) {
        "check" {
            & npm.cmd ci
            Assert-NativeSuccess 'npm ci'
            & npm.cmd run build
            Assert-NativeSuccess 'UI build'
            & $CargoExecutable check --workspace --all-targets
            Assert-NativeSuccess 'cargo check'
        }
        "test" {
            & npm.cmd ci
            Assert-NativeSuccess 'npm ci'
            & npm.cmd run build
            Assert-NativeSuccess 'UI build'
            & $CargoExecutable test --workspace --all-targets
            Assert-NativeSuccess 'cargo test'
            & $CargoExecutable clippy --workspace --all-targets -- -D warnings
            Assert-NativeSuccess 'cargo clippy'
        }
        "dev" {
            & npm.cmd ci
            Assert-NativeSuccess 'npm ci'
            & npm.cmd run tauri -- dev
            Assert-NativeSuccess 'Tauri dev'
        }
        "bundle" {
            & npm.cmd ci
            Assert-NativeSuccess 'npm ci'
            & npm.cmd run build
            Assert-NativeSuccess 'UI build'
            & $CargoExecutable test --workspace --all-targets
            Assert-NativeSuccess 'cargo test'
            & $CargoExecutable clippy --workspace --all-targets -- -D warnings
            Assert-NativeSuccess 'cargo clippy'
            & npm.cmd run tauri -- build
            Assert-NativeSuccess 'Tauri bundle'
        }
        "install" {
            $RunningApp = Get-Process -Name "liminal-app" -ErrorAction SilentlyContinue
            if ($RunningApp) {
                throw "Close LIMINAL before installing an update."
            }

            $MsiDirectory = Join-Path $TargetDirectory "release\bundle\msi"
            $Installer = Get-ChildItem -LiteralPath $MsiDirectory -Filter "LIMINAL_*_x64_en-US.msi" -File -ErrorAction SilentlyContinue |
                Sort-Object {
                    if ($_.BaseName -match '^LIMINAL_(?<version>\d+\.\d+\.\d+)_') {
                        [version]$Matches.version
                    }
                    else {
                        [version]'0.0.0'
                    }
                } -Descending |
                Select-Object -First 1
            if (-not $Installer) {
                throw "No MSI exists in $MsiDirectory. Run 'bash scripts/from-wsl bundle' first."
            }

            Write-Host "Installing or upgrading from $($Installer.FullName)"
            $InstallProcess = Start-Process -FilePath "msiexec.exe" -ArgumentList @(
                "/i", "`"$($Installer.FullName)`"", "/passive", "/norestart"
            ) -Wait -PassThru
            if ($InstallProcess.ExitCode -notin @(0, 1641, 3010)) {
                throw "Windows Installer failed with exit code $($InstallProcess.ExitCode)."
            }
            if ($InstallProcess.ExitCode -in @(1641, 3010)) {
                Write-Warning "The update succeeded and Windows requested a restart."
            }
        }
    }

}
finally {
    Pop-Location
}

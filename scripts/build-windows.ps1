# Build a portable native preview; no installation, signing or system changes.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
if ($env:OS -ne 'Windows_NT') { throw 'AsterDock needs Windows and the MSVC toolchain.' }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install Rust stable (MSVC) and Visual Studio C++ Build Tools first.' }
# Without this the program holds the path of your user folder.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$cargo=cargo"
cargo build --locked --release --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'Rust build failed. No new portable package was created.' }
$bin = Join-Path $PWD 'target/x86_64-pc-windows-msvc/release/asterdock.exe'
if (-not (Test-Path $bin)) { throw 'Build output was not found.' }
$dist = Join-Path $PWD 'dist/AsterDock'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $dist 'data') | Out-Null
Copy-Item $bin (Join-Path $dist 'AsterDock.exe') -Force
Copy-Item hooks $dist -Recurse -Force
Copy-Item desktop $dist -Recurse -Force
Copy-Item Start-AsterDock.ps1,FEATURE-MATRIX.md,WINDOWS-VALIDATION.md,GOOGLE-DRIVE.md $dist -Force
Copy-Item licenses $dist -Recurse -Force
Copy-Item README.md,LICENSE,QUICKSTART.md $dist -Force
# Preserve your configuration/history when repeating a build.
if (-not (Test-Path (Join-Path $dist 'data/config.toml'))) {
  Copy-Item portable/data/config.toml (Join-Path $dist 'data/config.toml')
}
# The same program under this name sets itself up.
Copy-Item $bin (Join-Path $PWD 'dist/AsterDock-Setup.exe') -Force
Write-Host "Portable build: $dist"
Write-Host 'One file that installs it: dist/AsterDock-Setup.exe'
Write-Host 'Close upstream PixelPerch or Islet before running the preview.'

# Makes the two per-user installers from dist/AsterDock. Unsigned.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
if (-not (Test-Path 'dist/AsterDock/AsterDock.exe')) { throw 'Run scripts/build-windows.ps1 first.' }
$iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
if (-not (Test-Path $iscc) -and $env:CI) { choco install innosetup --no-progress -y | Out-Host }
if (-not (Test-Path $iscc)) { throw 'Install Inno Setup 6 first.' }
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
foreach ($name in 'dock', 'santa') {
  & $iscc /Qp "/DVersion=$version" "installer/$name.iss"
  if ($LASTEXITCODE -ne 0) { throw "The $name installer failed." }
}
Get-ChildItem dist/installers | Select-Object Name, Length

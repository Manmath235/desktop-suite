# Installs both without a window, starts them, installs over them while they
# run, force stops and starts them again, and removes them. For a test PC or
# CI only: it ends a running AsterDock.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'For CI only.' }
Set-Location (Split-Path -Parent $PSScriptRoot)
Add-Type 'using System;using System.Runtime.InteropServices;public static class Win{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,IntPtr t);}'
function Wait-For([scriptblock]$What, [string]$Name) {
  foreach ($i in 1..60) { if (& $What) { return }; Start-Sleep -Milliseconds 250 }
  throw "Never happened: $Name"
}
function Invoke-Quietly([string]$File, [string[]]$More) {
  $p = Start-Process $File -ArgumentList (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $More) -PassThru
  if (-not $p.WaitForExit(90000)) { throw "$File hangs" }
  if ($p.ExitCode -ne 0) { throw "$File ended with $($p.ExitCode)" }
}
$all = @(
  @{ Setup = 'AsterDock-Complete-Setup.exe'; Dir = 'AsterDock'; Exe = 'AsterDock'; Class = 'AsterDockOverlay'; Link = 'AsterDock' },
  @{ Setup = 'Santa-Pet-Setup.exe'; Dir = 'SantaPet'; Exe = 'SantaPet'; Class = 'SantaPetHost'; Link = 'Santa Pet' }
)
foreach ($a in $all) {
  $setup = Join-Path $PWD "dist/installers/$($a.Setup)"
  $dir = Join-Path $env:LOCALAPPDATA "Programs\$($a.Dir)"
  $exe = Join-Path $dir "$($a.Exe).exe"
  $there = { [Win]::FindWindow($a.Class, [IntPtr]::Zero) -ne [IntPtr]::Zero }
  $gone = { -not (Get-Process $a.Exe -ErrorAction SilentlyContinue) }
  Invoke-Quietly $setup
  foreach ($link in (Join-Path ([Environment]::GetFolderPath('Programs')) "$($a.Link).lnk"), (Join-Path ([Environment]::GetFolderPath('Desktop')) "$($a.Link).lnk")) {
    if (-not (Test-Path $link)) { throw "No shortcut: $link" }
  }
  Start-Process $exe -WorkingDirectory $dir
  Wait-For $there "$($a.Exe) starts"
  Start-Sleep 3
  Get-Process $a.Exe | Stop-Process -Force
  Wait-For $gone "$($a.Exe) is force stopped"
  Start-Process $exe -WorkingDirectory $dir
  Wait-For $there "$($a.Exe) starts again"
  Start-Sleep 3
  if (& $gone) { throw "$($a.Exe) didn't stay" }
  if ($a.Exe -eq 'SantaPet') { Wait-For { [Win]::FindWindow('DesktopPet', [IntPtr]::Zero) -ne [IntPtr]::Zero } 'Santa is there' }
  Add-Content (Join-Path $dir 'data\config.toml') '# kept'
  Invoke-Quietly $setup
  Wait-For $gone 'installing over it ends it'
  if (-not (Select-String -Path (Join-Path $dir 'data\config.toml') -Pattern '# kept' -Quiet)) { throw 'The settings were replaced.' }
  Start-Process $exe -WorkingDirectory $dir
  Wait-For $there "$($a.Exe) starts after an update"
  Invoke-Quietly (Join-Path $dir 'unins000.exe')
  Wait-For { (& $gone) -and -not (Test-Path $exe) } "$($a.Exe) is removed"
  Write-Host "$($a.Setup): installs, starts, starts again after a force stop, updates and is removed."
}

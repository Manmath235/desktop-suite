# Unified launcher for the native app and optional desktop companion.
param([switch]$NativeOnly,[switch]$DesktopOnly)
$ErrorActionPreference='Stop'
if($NativeOnly -and $DesktopOnly){throw 'Choose one launch mode.'}
if(!$DesktopOnly){
 $exe=Join-Path $PSScriptRoot 'AsterDock.exe'
 if(!(Test-Path $exe)){$exe=Join-Path $PSScriptRoot 'target\x86_64-pc-windows-msvc\release\asterdock.exe'}
 if(!(Test-Path $exe)){throw 'Build the portable package first, or use -DesktopOnly to test the companion.'}
 Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe)
}
if(!$NativeOnly){
 $ps=Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
 $script=Join-Path $PSScriptRoot 'desktop\Desktop.ps1'
 Start-Process -FilePath $ps -ArgumentList @('-NoLogo','-NoProfile','-STA','-File',(''+[char]34+$script+[char]34)) -WindowStyle Hidden
}

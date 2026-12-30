# Installs the portable build (dist/AsterDock) for this user: no administrator,
# no download. A copy of this script stays with the program and removes it:
# Settings > Apps, or -Remove (-Data also deletes the settings and history).
param([switch]$Remove, [switch]$Data)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\AsterDock'
$exe = Join-Path $dir 'AsterDock.exe'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'AsterDock.lnk'
$list = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AsterDock'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

# Ends a running copy the clean way, so that it gives Windows' taskbar back.
function Stop-Dock {
  Add-Type -Namespace AsterDock -Name Win -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);'
  $w = [AsterDock.Win]::FindWindow('AsterDockOverlay', [IntPtr]::Zero)
  if ($w -ne [IntPtr]::Zero) { [void][AsterDock.Win]::PostMessage($w, 0x800B, [IntPtr]::Zero, [IntPtr]::Zero) }
  foreach ($i in 1..50) {
    if (-not (Get-Process AsterDock -ErrorAction SilentlyContinue)) { return }
    Start-Sleep -Milliseconds 200
  }
  throw 'AsterDock is still running. Quit it, then try again.'
}

if ($Remove) {
  Stop-Dock
  Remove-ItemProperty $run AsterDock -ErrorAction SilentlyContinue
  Remove-Item $link -ErrorAction SilentlyContinue
  # Claude Code must not start a program that is gone.
  if (Test-Path $exe) { Start-Process $exe '--forget-claude' -Wait }
  if (Test-Path $dir) {
    Set-Location $env:TEMP
    Get-ChildItem $dir | Where-Object { $Data -or $_.Name -ne 'data' } | Remove-Item -Recurse -Force
    if (-not (Get-ChildItem $dir)) { Remove-Item $dir }
  }
  Remove-Item $list -Recurse -ErrorAction SilentlyContinue
  Write-Host 'AsterDock is removed.'
  return
}

$from = Join-Path (Split-Path -Parent $PSScriptRoot) 'dist\AsterDock'
if (-not (Test-Path (Join-Path $from 'AsterDock.exe'))) { throw 'Run scripts/build-windows.ps1 first.' }
Stop-Dock
New-Item -ItemType Directory -Force (Join-Path $dir 'data') | Out-Null
Get-ChildItem $from | Where-Object Name -ne 'data' | Copy-Item -Destination $dir -Recurse -Force
Copy-Item $PSCommandPath $dir -Force
# Settings already there are kept.
if (-not (Test-Path (Join-Path $dir 'data\config.toml'))) { Copy-Item (Join-Path $from 'data\config.toml') (Join-Path $dir 'data') }

$s = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$s.TargetPath = $exe
$s.WorkingDirectory = $dir
$s.Save()

New-Item $list -Force | Out-Null
$size = [int]((Get-ChildItem $dir -Recurse -File | Measure-Object Length -Sum).Sum / 1KB)
$own = Join-Path $dir (Split-Path -Leaf $PSCommandPath)
$values = @{
  DisplayName = 'AsterDock'; Publisher = 'AsterDock contributors'; DisplayIcon = $exe; InstallLocation = $dir
  DisplayVersion = (Select-String (Join-Path (Split-Path -Parent $PSScriptRoot) 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
  UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$own`" -Remove"
}
foreach ($v in $values.GetEnumerator()) { New-ItemProperty $list -Name $v.Key -Value "$($v.Value)" -Force | Out-Null }
foreach ($n in @{ EstimatedSize = $size; NoModify = 1; NoRepair = 1 }.GetEnumerator()) { New-ItemProperty $list -Name $n.Key -Value $n.Value -PropertyType DWord -Force | Out-Null }

# From Explorer, so that it belongs to no terminal. It sets its own start at sign-in.
Start-Process explorer.exe "`"$exe`""
Write-Host "AsterDock is installed in $dir and starting."

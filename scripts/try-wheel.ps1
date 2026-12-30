# Temporary, CI only: starts AsterDock with the Alt+Tab wheel on, presses real
# keys, and takes pictures of the screen.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'For CI only.' }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct KI { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size=40)] public struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI ki; }
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l,t,r,b; }
  delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern uint SendInput(uint n, IN[] i, int size);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool EnumWindows(EP p, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static uint Key(ushort vk, bool up) { var i = new IN[1]; i[0].type = 1; i[0].ki.vk = vk; i[0].ki.flags = up ? 2u : 0u; return SendInput(1, i, Marshal.SizeOf(typeof(IN))); }
  public static string Title(IntPtr h) { var s = new StringBuilder(200); GetWindowText(h, s, 200); return s.ToString(); }
  public static string Class(IntPtr h) { var s = new StringBuilder(200); GetClassName(h, s, 200); return s.ToString(); }
  public static List<string> All() { var o = new List<string>(); EnumWindows((h, l) => { if (IsWindowVisible(h)) { R r; GetWindowRect(h, out r); o.Add(Class(h) + " | " + Title(h) + " | " + r.l + "," + r.t + " " + (r.r - r.l) + "x" + (r.b - r.t)); } return true; }, IntPtr.Zero); return o; }
}
'@
[void][W]::SetProcessDPIAware()
$ALT = 0xA4; $TAB = 9; $ESC = 27; $DOWN = 40
$script:bad = 0
function Press($vk) { [void][W]::Key($vk, $false); Start-Sleep -Milliseconds 25; [void][W]::Key($vk, $true); Start-Sleep -Milliseconds 25 }
function Hold { if ([W]::Key($ALT, $false) -ne 1) { Write-Host 'SendInput refused' }; Start-Sleep -Milliseconds 25; Press $TAB }
function Let-Go { [void][W]::Key($ALT, $true); Start-Sleep -Milliseconds 700 }
function Front { $h = [W]::GetForegroundWindow(); "$([W]::Class($h)) | $([W]::Title($h))" }
function Wheel { $h = [W]::FindWindow('AsterDockWheel', [IntPtr]::Zero); ($h -ne [IntPtr]::Zero) -and [W]::IsWindowVisible($h) }
function Check($ok, $what) { if ($ok) { Write-Host "PASS $what" } else { Write-Host "FAIL $what"; $script:bad++ } }
New-Item -ItemType Directory -Force shots | Out-Null
function Shot($name, [switch]$Log) {
  $s = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height
  $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.Left, $s.Top, 0, 0, $b.Size); $g.Dispose()
  $b.Save((Join-Path $PWD "shots/$name.png"))
  if ($Log) {
    $enc = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
    $q = New-Object System.Drawing.Imaging.EncoderParameters 1; $q.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 70L
    $m = New-Object System.IO.MemoryStream; $b.Save($m, $enc, $q); $t = [Convert]::ToBase64String($m.ToArray())
    for ($i = 0; $i -lt $t.Length; $i += 4000) { Write-Host "@@$name@@$($t.Substring($i, [Math]::Min(4000, $t.Length - $i)))" }
  }
  $b.Dispose()
}

Write-Host "Windows: $((Get-CimInstance Win32_OperatingSystem).Caption); screen $([System.Windows.Forms.SystemInformation]::VirtualScreen)"
$cfg = 'app/data/config.toml'
$text = Get-Content $cfg -Raw
Check ($text -match '\[switcher\]\r?\nenabled = false') 'the wheel is off in the shipped settings'
Set-Content $cfg ($text -replace '(\[switcher\]\r?\nenabled = )false', '${1}true') -NoNewline
Set-Content one.txt 'one'; Set-Content two.txt 'two'
Start-Process notepad.exe one.txt; Start-Sleep 2
Start-Process notepad.exe two.txt; Start-Sleep 2
Start-Process charmap.exe; Start-Sleep 2
Start-Process explorer.exe 'C:\Windows'; Start-Sleep 3
Start-Process msinfo32.exe; Start-Sleep 3
Start-Process (Join-Path $PWD 'app/AsterDock.exe') -WorkingDirectory (Join-Path $PWD 'app')
foreach ($i in 1..60) { if ([W]::FindWindow('AsterDockOverlay', [IntPtr]::Zero) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep 5
Check ([bool](Get-Process AsterDock -ErrorAction SilentlyContinue)) 'AsterDock runs'
Write-Host '--- windows'; [W]::All() | ForEach-Object { Write-Host "  $_" }

$a = Front; Write-Host "front: $a"
Hold; Let-Go; $b = Front; Write-Host "after a quick press: $b"
Check ($b -ne $a) 'a quick press goes to another window'
Hold; Let-Go; $c = Front; Write-Host "after another: $c"
Check ($c -eq $a) 'and another goes back'

Hold; Start-Sleep -Milliseconds 900
Check (Wheel) 'held, the wheel is there'
Check ((Front) -eq $c) 'and has not taken the front'
Shot 'wheel-1' -Log
Press $TAB; Press $TAB; Start-Sleep -Milliseconds 300; Shot 'wheel-2' -Log
Press $ESC; Start-Sleep -Milliseconds 200
Check (-not (Wheel)) 'Esc closes it'
Let-Go; Check ((Front) -eq $c) 'and the front stays'

$seen = @()
foreach ($n in 1..5) {
  Hold; Start-Sleep -Milliseconds 400; foreach ($i in 1..$n) { if ($i -gt 1) { Press $TAB } }
  Let-Go; $f = Front; $seen += $f; Write-Host "  $n x Tab: $f"
}
Check (($seen | Select-Object -Unique).Count -ge 3) 'Tab reaches several apps'
Check (-not (Wheel)) 'letting go closes it'

$before = Front
Hold; Start-Sleep -Milliseconds 700
$r = New-Object W+R; [void][W]::GetWindowRect([W]::FindWindow('AsterDockWheel', [IntPtr]::Zero), [ref]$r)
$cx = ($r.l + $r.r) / 2; $cy = ($r.t + $r.b) / 2; $rad = ($r.r - $r.l) / 2 * 0.71
Write-Host "wheel at $($r.l),$($r.t) $($r.r - $r.l) wide"
foreach ($k in 0..10) { [void][W]::SetCursorPos([int]($cx - $rad * $k / 10), [int]$cy); Start-Sleep -Milliseconds 20 }
Start-Sleep -Milliseconds 300; Shot 'wheel-mouse' -Log
[W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 500
Check (-not (Wheel)) 'a click closes it'
$after = Front; Write-Host "click went from [$before] to [$after]"
Let-Go; Check ((Front) -eq $after) 'letting go afterwards changes nothing'

Get-Process AsterDock | Stop-Process -Force; Start-Sleep 1
Hold; Start-Sleep -Milliseconds 600; Shot 'windows-own'; Check (-not (Wheel)) "without AsterDock it is Windows' own"; Let-Go
if (Test-Path app/data/*.log) { Get-Content app/data/*.log -Tail 30 | ForEach-Object { Write-Host "log: $_" } }
Write-Host "failures: $script:bad"
exit $script:bad

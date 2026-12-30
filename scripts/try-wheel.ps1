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
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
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
  $s = [System.Windows.Forms.SystemInformation]::VirtualScreen; $s = New-Object System.Drawing.Rectangle 0, 0, ([W]::GetSystemMetrics(0)), ([W]::GetSystemMetrics(1))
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

Add-Type 'using System;using System.Runtime.InteropServices;public static class V{[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);[DllImport("user32.dll")]public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int g,bool r);}'
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null; Start-Sleep 3 } catch { Write-Host "screen size: $_" }
Write-Host "Windows: screen $([W]::GetSystemMetrics(0))x$([W]::GetSystemMetrics(1))"
$cfg = 'app/data/config.toml'
Set-Content $cfg ((Get-Content $cfg -Raw) -replace '(\[switcher\]\r?\nenabled = )false', '${1}true') -NoNewline
function Page($file, $title, $colour) { Set-Content "$file.html" "<title>$title</title><body style='margin:0;background:$colour;color:white;font:bold 90px Segoe UI;display:grid;place-items:center;height:100vh'>$title" ; 'file:///' + (Join-Path $PWD "$file.html").Replace('\', '/') }
$a = Page a 'Invoices' '#B3402E'; $b = Page b 'Holiday plans' '#1F7A4D'; $c = Page c 'Team mail' '#2F4FA8'
$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
$flags = @('--no-first-run', '--no-default-browser-check', "--user-data-dir=$PWD\profile", '--window-size=960,600')
Set-Content one.txt 'one'
Start-Process notepad.exe one.txt; Start-Sleep 2; $note = [W]::GetForegroundWindow()
Start-Process explorer.exe 'C:\Windows'; Start-Sleep 3
Start-Process $chrome ($flags + @('--new-window', $a, $b)); Start-Sleep 7
Start-Process $chrome ($flags + @('--new-window', $c, (Page d 'Budget' '#7A3FA0'))); Start-Sleep 5
[void][V]::ShowWindow($note, 6); Start-Sleep 1
Start-Process (Join-Path $PWD 'app/AsterDock.exe') -WorkingDirectory (Join-Path $PWD 'app')
foreach ($i in 1..60) { if ([W]::FindWindow('AsterDockOverlay', [IntPtr]::Zero) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep 5
Write-Host '--- windows'; [W]::All() | Where-Object { $_ -match 'Chrome|Notepad|Cabinet|CASC' } | ForEach-Object { Write-Host "  $_" }
$start = Front; Write-Host "front: $start"

[void][W]::Key(0x11, $false); Press $TAB; [void][W]::Key(0x11, $true); Start-Sleep 1
$now = Front; Write-Host "after another tab: $now"; Check ($now -ne $start) 'the tab changed'
function Rect($class) { $h = [W]::FindWindow($class, [IntPtr]::Zero); if ($h -eq [IntPtr]::Zero -or -not [W]::IsWindowVisible($h)) { return $null }; $r = New-Object W+R; [void][W]::GetWindowRect($h, [ref]$r); $r }
function Beside($name) {
  $w = Rect 'AsterDockWheel'; $v = Rect 'AsterDockWheelView'
  if (-not $v) { Write-Host "  ${name}: no preview"; return $false }
  $cx = ($w.l + $w.r) / 2; $cy = ($w.t + $w.b) / 2; $rad = ($w.r - $w.l) / 2
  $dx = [Math]::Max([Math]::Max($v.l - $cx, $cx - $v.r), 0); $dy = [Math]::Max([Math]::Max($v.t - $cy, $cy - $v.b), 0)
  $gap = [Math]::Sqrt($dx * $dx + $dy * $dy) - $rad
  Write-Host "  ${name}: preview at $($v.l),$($v.t) $($v.r - $v.l)x$($v.b - $v.t), $([int]$gap) px from the wheel"
  ($gap -ge 8) -and ($v.l -ge 0) -and ($v.t -ge 0)
}
Hold; Start-Sleep -Milliseconds 900; Check (Wheel) 'held, the wheel is there'
Check (Beside 'other Chrome window') 'its preview is outside the wheel'; Shot 'o1' -Log
Press $DOWN; Start-Sleep -Milliseconds 400; Check (Beside 'this Chrome window') 'Down: outside too'; Shot 'o2'
Press $TAB; Start-Sleep -Milliseconds 400; Check (Beside 'next app') 'the next app: outside too'; Shot 'o3' -Log
Press $TAB; Start-Sleep -Milliseconds 400; Check (Beside 'the app after') 'the one after: outside too'; Shot 'o4' -Log
Press $TAB; Start-Sleep -Milliseconds 400; Check (-not (Rect 'AsterDockWheelView')) 'minimised: no preview'; Shot 'o5' -Log
Press $ESC; Start-Sleep -Milliseconds 200; Check (-not (Wheel) -and -not (Rect 'AsterDockWheelView')) 'Esc closes both'; Let-Go
Check ((Front) -eq $now) 'and the front stays'
Hold; Start-Sleep -Milliseconds 700; $v = Rect 'AsterDockWheelView'
[void][W]::SetCursorPos([int](($v.l + $v.r) / 2), [int](($v.t + $v.b) / 2)); Start-Sleep -Milliseconds 300
Check ((Rect 'AsterDockWheelView').l -eq $v.l) 'the pointer on the preview chooses nothing else'
[W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 600
$other = Front; Write-Host "after a click on the preview: $other"; Check ($other -ne $now -and $other -match 'Chrome') 'a click on the preview switches to it'; Let-Go
Hold; Let-Go; Check ((Front) -eq $now) 'a quick press goes back'
$t = [Diagnostics.Stopwatch]::StartNew(); Hold; while (-not (Wheel) -and $t.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 5 }; Write-Host "the wheel is up after $($t.ElapsedMilliseconds) ms"; Press $ESC; Let-Go
Check ([bool](Get-Process AsterDock -ErrorAction SilentlyContinue)) 'AsterDock still runs'
Write-Host "failures: $script:bad"
exit $script:bad

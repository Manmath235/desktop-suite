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

Add-Type 'using System;using System.Runtime.InteropServices;public static class V{[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);[DllImport("user32.dll")]public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int g,bool r);}'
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
Start-Process $chrome ($flags + @('--new-window', $c)); Start-Sleep 5
[void][V]::ShowWindow($note, 6); Start-Sleep 1
Start-Process (Join-Path $PWD 'app/AsterDock.exe') -WorkingDirectory (Join-Path $PWD 'app')
foreach ($i in 1..60) { if ([W]::FindWindow('AsterDockOverlay', [IntPtr]::Zero) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep 5
Write-Host '--- windows'; [W]::All() | Where-Object { $_ -match 'Chrome|Notepad|Cabinet|CASC' } | ForEach-Object { Write-Host "  $_" }
$start = Front; Write-Host "front: $start"

Hold; Start-Sleep -Milliseconds 900; Check (Wheel) 'held, the wheel is there'; Shot 'p1-other-chrome-window' -Log
Press $DOWN; Start-Sleep -Milliseconds 300; Shot 'p2-down' -Log
Press $DOWN; Let-Go; $f = Front; Write-Host "after letting go: $f"
Check ($f -ne $start -and $f -match 'Chrome') 'letting go brings the other Chrome window'
# Another tab in it, and the picture follows.
[void][W]::Key(0x11, $false); Press $TAB; [void][W]::Key(0x11, $true); Start-Sleep 1
$tab = Front; Write-Host "after another tab: $tab"; Check ($tab -ne $f) 'the tab changed'
Hold; Let-Go; Check ((Front) -eq $start) 'a quick press goes back'
Hold; Start-Sleep -Milliseconds 700; Shot 'p3-its-new-tab' -Log
foreach ($n in 1..3) { Press $TAB; Start-Sleep -Milliseconds 300; Shot "p4-tab-$n" -Log:($n -ne 2) }
Press $ESC; Start-Sleep -Milliseconds 200; Check (-not (Wheel)) 'Esc closes it'; Let-Go
Check ((Front) -eq $start) 'and the front stays'
$t = [Diagnostics.Stopwatch]::StartNew(); Hold; while (-not (Wheel) -and $t.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 5 }; Write-Host "the wheel is up after $($t.ElapsedMilliseconds) ms"; Press $ESC; Let-Go
Check ([bool](Get-Process AsterDock -ErrorAction SilentlyContinue)) 'AsterDock still runs'
Write-Host "failures: $script:bad"
exit $script:bad

# Installs the pets, uses them with a real mouse, and takes them off again.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Runtime, System.Collections -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class U {
  public struct R { public int L, T, Rt, B; }
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool EnumWindows(E f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point p);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr p, uint f);
  public static List<IntPtr> Pets() { var o = new List<IntPtr>(); EnumWindows((h, l) => { var s = new StringBuilder(64); GetClassName(h, s, 64); if (s.ToString() == "CatDogPetsPet" && IsWindowVisible(h)) o.Add(h); return true; }, IntPtr.Zero); return o; }
}
'@
[void][U]::SetProcessDPIAware()
New-Item -ItemType Directory -Force shots | Out-Null
$ScreenW = [U]::GetSystemMetrics(0); $ScreenH = [U]::GetSystemMetrics(1); "screen $ScreenW x $ScreenH"
function Shot($n) {
  $b = [Drawing.Bitmap]::new($ScreenW, $ScreenH); $g = [Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
  $b.Save("$PWD\shots\$n.png"); $g.Dispose(); $b.Dispose()
}
function Rect($h) { $r = [U+R]::new(); [void][U]::GetWindowRect($h, [ref]$r); $r }
function Must($ok, $what) { if (!$ok) { Shot 'failed'; throw "FAILED: $what" }; "ok: $what" }
# a point on a pet's body
function Body($h) { $r = Rect $h; $w = $r.Rt - $r.L; $t = $r.B - $r.T; ,@([int]($r.L + $w * .5), [int]($r.T + $t * .74)) }

$app = "$env:LOCALAPPDATA\Programs\CatDogPets"
$setup = "$PWD\dist\Surprise.exe"
$desk = [Environment]::GetFolderPath('Desktop'); $menu = [Environment]::GetFolderPath('Programs')
# as an older version left them
'' | Set-Content "$desk\Cat and Dog Pets.lnk"; '' | Set-Content "$menu\Cat and Dog Pets.lnk"
Start-Process $setup /S -Wait
Must (Test-Path "$app\CatDogPets.exe") 'installed'
Must ((Test-Path "$desk\Surprise.lnk") -and (Test-Path "$menu\Surprise.lnk")) 'shortcuts named Surprise'
Must (!(Test-Path "$desk\Cat and Dog Pets.lnk") -and !(Test-Path "$menu\Cat and Dog Pets.lnk")) 'shortcuts with the old name are gone'
Must ((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CatDogPets).DisplayName -eq 'Surprise') 'Surprise in the list of apps'
Must (!(Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -Name CatDogPets -ErrorAction Ignore)) 'does not start at sign in unless asked'

$p = Start-Process "$app\CatDogPets.exe" -PassThru
$front = [U]::GetForegroundWindow()
Start-Sleep 4
if ($p.HasExited) { "exit code {0:x}" -f $p.ExitCode; Get-Content $env:TEMP\CatDogPets-error.txt -ErrorAction Ignore; Get-WinEvent -FilterHashtable @{LogName='Application'; ProviderName='Application Error'} -MaxEvents 1 -ErrorAction Ignore | ForEach-Object Message }
Must (!$p.HasExited) 'runs'
$pets = [U]::Pets(); Must ($pets.Count -eq 2) "two pets on the screen ($($pets.Count))"
Must ($pets -notcontains [U]::GetForegroundWindow()) 'did not take the keyboard'
Shot '1-hello'
$q = Start-Process "$app\CatDogPets.exe" -PassThru; Start-Sleep 2
Must $q.HasExited 'a second start leaves again'
Must ([U]::Pets().Count -eq 2) 'still two pets'

# petting
$h = $pets[0]; $c = Body $h
Must ([U]::WindowFromPoint([Drawing.Point]::new($c[0], $c[1])) -eq $h) 'the body takes clicks'
$r = Rect $h
Must ([U]::WindowFromPoint([Drawing.Point]::new($r.L + 3, $r.T + 3)) -ne $h) 'clicks beside it go through'
[void][U]::SetCursorPos($c[0], $c[1]); [U]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 60; [U]::mouse_event(4, 0, 0, 0, 0)
Start-Sleep -Milliseconds 900; Shot '2-petted'

# picking up and dropping
$c = Body $h; $y0 = (Rect $h).T
[void][U]::SetCursorPos($c[0], $c[1]); [U]::mouse_event(2, 0, 0, 0, 0)
for ($i = 1; $i -le 25; $i++) { [void][U]::SetCursorPos($c[0] - 6 * $i, $c[1] - 9 * $i); Start-Sleep -Milliseconds 16 }
Start-Sleep -Milliseconds 400; $up = (Rect $h).T; Shot '3-held'
Must ($y0 - $up -gt 150) "picked up ($($y0 - $up) px)"
[U]::mouse_event(4, 0, 0, 0, 0); Start-Sleep 2
Must ([Math]::Abs((Rect $h).T - $y0) -lt 60) 'came down again'
Shot '4-dropped'

# the menu
$c = Body $h
[void][U]::SetCursorPos($c[0], $c[1]); [U]::mouse_event(8, 0, 0, 0, 0); [U]::mouse_event(16, 0, 0, 0, 0)
Start-Sleep -Milliseconds 900; Shot '5-menu'
Must ([U]::FindWindow('#32768', $null) -ne [IntPtr]::Zero) 'the menu opens'
Add-Type -AssemblyName System.Windows.Forms
[Windows.Forms.SendKeys]::SendWait('{DOWN}{DOWN}{DOWN}{ENTER}')
for ($i = 1; $i -le 6; $i++) { Start-Sleep 3; Shot "6-ball-$i" }

# nothing hides them: not a maximised window, not one that fills the screen
function Form($full) {
  $f = [Windows.Forms.Form]::new(); $f.Text = 'cover'; $f.BackColor = 'DarkGreen'
  if ($full) { $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.Bounds = [Drawing.Rectangle]::new(0, 0, $ScreenW, $ScreenH) } else { $f.WindowState = 'Maximized' }
  $f.Show(); $f.Activate(); $f
}
function Pump($s) { for ($i = 0; $i -lt $s * 20; $i++) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 } }
$f = Form $false; Pump 5; Shot '61-maximised'; Must ([U]::Pets().Count -ge 2) 'stay over a maximised window'; $f.Close(); Pump 1
$f = Form $true; Pump 5; Shot '62-full'; Must ([U]::Pets().Count -ge 2) 'stay over a full screen'
$q = Start-Process "$app\CatDogPets.exe" -PassThru; Pump 3; Shot '63-called'; Must ((Get-Content $env:TEMP\CatDogPets-log.txt) -match '^called') 'a second start calls them'
$f.Close(); Pump 1

# goes on playing without growing
$p.Refresh(); $g0 = [U]::GetGuiResources($p.Handle, 0); $m0 = $p.PrivateMemorySize64; $cpu0 = $p.TotalProcessorTime.TotalSeconds
for ($i = 1; $i -le 6; $i++) { Start-Sleep 5; Shot "7-play-$i"; Must ([U]::Pets().Count -ge 2 -and !$p.HasExited) "playing $i" }
$p.Refresh(); $g1 = [U]::GetGuiResources($p.Handle, 0)
"memory {0:n1} -> {1:n1} MB, drawing objects $g0 -> $g1, processor {2:n1} % of one core" -f ($m0 / 1MB), ($p.PrivateMemorySize64 / 1MB), (($p.TotalProcessorTime.TotalSeconds - $cpu0) / 30 * 100)
Get-Content $env:TEMP\CatDogPets-log.txt | ForEach-Object { "log: $_" }
Must ($g1 -le $g0 + 5) 'no drawing objects left behind'

# over itself while it runs, then off
Start-Process $setup /S -Wait
Must $p.HasExited 'the installer closes the old one'
$p = Start-Process "$app\CatDogPets.exe" -PassThru; Start-Sleep 2; Must (!$p.HasExited) 'runs after installing again'
Start-Process "$app\Uninstall.exe" /S -Wait
for ($i = 0; $i -lt 20 -and (Test-Path $app); $i++) { Start-Sleep 1 }
Must $p.HasExited 'the uninstaller closes it'
Must (!(Test-Path $app)) 'nothing left behind'
Must (!(Test-Path "$desk\Surprise.lnk") -and !(Test-Path "$menu\Surprise.lnk")) 'no shortcuts left behind'

# AsterDock Desktop: optional WPF companion, no shell replacement or administrator changes.
# Run using Windows PowerShell in STA mode. It shares the native app's portable directory.
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework,PresentationCore,WindowsBase,System.Windows.Forms
Add-Type -Path (Join-Path $PSScriptRoot 'Native.cs')
$root=Split-Path -Parent $PSScriptRoot
$local=Join-Path $env:LOCALAPPDATA 'AsterDock'
$data=Join-Path $root 'data'
New-Item -ItemType Directory -Force -Path $local,$data | Out-Null
$mutex=[Threading.Mutex]::new($false,'Local\AsterDock.Desktop.v2')
try{$owned=$mutex.WaitOne(0)}catch [Threading.AbandonedMutexException]{$owned=$true}
if(!$owned){ $mutex.Dispose(); return }
$script:settingsPath=Join-Path $data 'desktop.json'
$script:permissionFlag=Join-Path $local 'desktop-permissions.enabled'
$defaults=@{TopBar=$true;Pet=$true;Charging=$true;Usage=$false;Hotkey=$false;Motion='Normal';Theme='Midnight';PetPosition='Right';Opacity=94;DriveClientWork='';DriveClientPersonal='';DriveMountWork='';DriveMountPersonal='';DrivePinsWork=@();DrivePinsPersonal=@()}
$script:cfg=@{};foreach($k in $defaults.Keys){$script:cfg[$k]=$defaults[$k]}
try{if(Test-Path $settingsPath){$old=Get-Content -Raw $settingsPath|ConvertFrom-Json;foreach($k in $defaults.Keys){if($null -ne $old.$k){$script:cfg[$k]=$old.$k}}}}catch{}
$themes=@{
 Midnight=@{Base='#172033';Card='#25334B';Accent='#B8A8FF';Text='#F4F6FF';Sub='#B8C5DF'}
 Aurora=@{Base='#102E2E';Card='#214947';Accent='#82E6C3';Text='#F0FAF9';Sub='#ACCFC8'}
 Frost=@{Base='#EDF2FA';Card='#DCE5F3';Accent='#5C49AA';Text='#202D45';Sub='#475874'}
 Ember=@{Base='#312329';Card='#49333D';Accent='#FFC497';Text='#FFF2E9';Sub='#D9B9B0'}
}
if($cfg.Theme -ne 'System' -and !$themes.ContainsKey([string]$cfg.Theme)){$cfg.Theme='Midnight'}
if($cfg.Motion -notin @('Reduced','Normal','Expressive')){$cfg.Motion='Normal'}
$script:main=$null;$script:pet=$null;$script:bar=$null;$script:charge=$null;$script:active=$null
$script:usageJob=$null;$script:lastUsage=[DateTime]::MinValue;$script:usageText='AI usage is off. Enable local metrics in Settings.'
$script:quit=$false;$script:hotkeyId=8131;$script:hotkeyRegistered=$false
function Save-Config { $cfg|ConvertTo-Json|Set-Content -Encoding UTF8 -Path $settingsPath }
function Brush([string]$hex){[Windows.Media.BrushConverter]::new().ConvertFromString($hex)}
function Palette {
 if($cfg.Theme -eq 'System'){
  try{if((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme -ErrorAction Stop).AppsUseLightTheme -eq 1){return $themes.Frost}}catch{}
  return $themes.Midnight
 }
 return $themes[$cfg.Theme]
}
function New-Label([string]$s,[double]$size=14){$t=New-Object Windows.Controls.TextBlock;$t.Text=$s;$t.FontSize=$size;$t.TextWrapping='Wrap';$t.Foreground=Brush (Palette).Text;return $t}
function New-Button([string]$s,[scriptblock]$action){$b=New-Object Windows.Controls.Button;$b.Content=$s;$b.Padding='12,8';$b.Margin='3';$b.Background=Brush (Palette).Card;$b.Foreground=Brush (Palette).Text;$b.BorderThickness=0;$b.Cursor='Hand';$b.Add_Click($action);return $b}
function New-Window([double]$w,[double]$h,[bool]$task=$false){
 $v=New-Object Windows.Window;$v.Width=$w;$v.Height=$h;$v.WindowStyle='None';$v.ResizeMode='NoResize';$v.AllowsTransparency=$true;$v.Background=[Windows.Media.Brushes]::Transparent;$v.ShowInTaskbar=$task;$v.Topmost=$true
 $border=New-Object Windows.Controls.Border;$border.CornerRadius='19';$border.Background=Brush (Palette).Base;$border.Background.Opacity=[Math]::Max(0.65,[Math]::Min(1.0,([double]$cfg.Opacity/100)));$border.BorderBrush=Brush (Palette).Card;$border.BorderThickness=1;$border.Padding='12';$v.Content=$border
 return $v
}
function Animate-In($w){
 if($cfg.Motion -eq 'Reduced'){return}
 $anim=[Windows.Media.Animation.DoubleAnimation]::new(0.0,1.0,[Windows.Duration]([TimeSpan]::FromMilliseconds($(if($cfg.Motion -eq 'Expressive'){420}else{210}))))
 $w.BeginAnimation([Windows.Window]::OpacityProperty,$anim)
}
function Fit-Screen($w,[string]$location){
 $a=[Windows.SystemParameters]::WorkArea
 switch($location){
  'Top' {$w.Left=$a.Left+12;$w.Top=$a.Top+9}
  'Right' {$w.Left=$a.Right-$w.Width-24;$w.Top=$a.Bottom-$w.Height-24}
  'Left' {$w.Left=$a.Left+24;$w.Top=$a.Bottom-$w.Height-24}
  'Center' {$w.Left=$a.Left+($a.Width-$w.Width)/2;$w.Top=$a.Top+($a.Height-$w.Height)/2}
 }
}
function Close-Win($w){if($w){try{$w.Close()}catch{}}}
function Open-SettingsUri([string]$uri){Start-Process $uri}
function Refresh-Usage {
 if(!$cfg.Usage){$script:usageText='AI usage is off.';return}
 if($script:usageJob -or ([DateTime]::UtcNow-$script:lastUsage).TotalSeconds -lt 60){return}
 $script:lastUsage=[DateTime]::UtcNow
 $node=Get-Command node.exe -ErrorAction SilentlyContinue
 if(!$node){$script:usageText='Install Node.js to read local usage metrics.';return}
 $pi=New-Object Diagnostics.ProcessStartInfo;$pi.FileName=$node.Source;$pi.Arguments='"'+(Join-Path $root 'hooks\usage-snapshot.cjs')+'"';$pi.UseShellExecute=$false;$pi.CreateNoWindow=$true;$pi.RedirectStandardOutput=$true;$pi.RedirectStandardError=$true
 try{$script:usageJob=[Diagnostics.Process]::Start($pi);$script:usageOutput=$script:usageJob.StandardOutput.ReadToEndAsync();$script:usageError=$script:usageJob.StandardError.ReadToEndAsync()}catch{$script:usageJob=$null;$script:usageText='Local usage helper could not start.'}
}
function Poll-Usage {
 if(!$script:usageJob){Refresh-Usage;return}
 if(!$usageJob.HasExited){if(([DateTime]::UtcNow-$script:lastUsage).TotalSeconds -gt 15){try{$usageJob.Kill()}catch{}};return}
 try{
  if(!$cfg.Usage){$script:usageText='AI usage is off.';return}
  if($usageJob.ExitCode -ne 0){throw 'Usage helper failed'}
  $u=$usageOutput.GetAwaiter().GetResult()|ConvertFrom-Json
  $lines=@('CODEX')
  if($u.codex){$lines+="Local record: $([DateTimeOffset]::FromUnixTimeMilliseconds([long]$u.codex.at).LocalDateTime.ToString('g'))";foreach($limit in $u.codex.windows){$reset='unknown';if($limit.resetAt){$reset=[DateTimeOffset]::FromUnixTimeMilliseconds([long]$limit.resetAt).LocalDateTime.ToString('g')};$lines+="$($limit.windowMinutes) min window: $($limit.usedPercent)% used | reset $reset"}}
  else{$lines+='No local quota record available.'}
  $lines+='';$lines+='CLAUDE CODE'
  if($u.claude){$lines+="Last entry: $([DateTimeOffset]::FromUnixTimeMilliseconds([long]$u.claude.at).LocalDateTime.ToString('g'))";$lines+="Last reported input: $($u.claude.inputTokens) tokens";$lines+="Recent observed tokens: $($u.claude.recentTokens) (bounded logs, not quota)"}
  $lines+='Subscription limits: unavailable locally. Check /usage in Claude Code.'
  $script:usageText=$lines -join "`n"
 }catch{$script:usageText='Usage unavailable. Check coding tool logs and Node.js.'}
 finally{$usageJob.Dispose();$script:usageJob=$null}
}
. (Join-Path $PSScriptRoot 'Drive.ps1')
function Show-Pet {
 Close-Win $script:pet;$script:pet=$null;if(!$cfg.Pet){return}
 $script:pet=New-Window 116 136;$script:pet.Topmost=$false;$script:pet.ShowActivated=$false
 $pet.Content.Padding='8'
 $stack=New-Object Windows.Controls.StackPanel;$stack.HorizontalAlignment='Center'
 $canvas=New-Object Windows.Controls.Canvas;$canvas.Width=84;$canvas.Height=93
 # Original small companion in the native pet's shapes (src/pet/draw.rs); no copied mascot assets.
 # Fixed colors, not the palette's: it stays visible on every theme.
 $fills=@{}
 foreach($g in @(@('skin','0.37,0.29','#A48BFF','#6A45F0','#3A1CB0'),@('felt','0.5,0.15','#FF5E62','#E3182F','#A00A22'))){
  $fill=New-Object Windows.Media.RadialGradientBrush;$fill.GradientOrigin=$g[1];$fill.RadiusX=0.65;$fill.RadiusY=0.7
  foreach($n in 0..2){$fill.GradientStops.Add([Windows.Media.GradientStop]::new([Windows.Media.ColorConverter]::ConvertFromString($g[$n+2]),$n/2))}
  $fills[$g[0]]=$fill
 }
 $place=New-Object Windows.Media.MatrixTransform 0.78,0,0,0.78,42,87
 $hat=New-Object Windows.Media.TransformGroup
 foreach($step in @((New-Object Windows.Media.ScaleTransform 0.88,0.88),(New-Object Windows.Media.RotateTransform -7),(New-Object Windows.Media.TranslateTransform 1,-56),$place)){$hat.Children.Add($step)}
 # Shape, fill, stroke, stroke width, part of the hat.
 foreach($part in @(
  @('F1 M-22,-2.5 a9,5.6 0 1 0 18,0 a9,5.6 0 1 0 -18,0 Z M4,-2.5 a9,5.6 0 1 0 18,0 a9,5.6 0 1 0 -18,0 Z','#3A1CB0','#1B0E4A',3.6,$false),
  @('M0,-66 C19,-66 33,-53 35,-30 C37,-9 22,0 0,0 C-22,0 -37,-9 -35,-30 C-33,-53 -19,-66 0,-66 Z','skin','#1B0E4A',3.6,$false),
  @('M0,-46 C7,-54 28,-52 28.5,-32 C29,-15 14,-11 0,-11 C-14,-11 -29,-15 -28.5,-32 C-28,-52 -7,-54 0,-46 Z','#FFF6E6',$null,0,$false),
  @('M-17.8,-32 a5.3,7 0 1 0 10.6,0 a5.3,7 0 1 0 -10.6,0 Z M7.2,-32 a5.3,7 0 1 0 10.6,0 a5.3,7 0 1 0 -10.6,0 Z','#1B0E4A',$null,0,$false),
  @('M-16.3,-35 a2.2,2.4 0 1 0 4.4,0 a2.2,2.4 0 1 0 -4.4,0 Z M-11.8,-28.8 a1.1,1.1 0 1 0 2.2,0 a1.1,1.1 0 1 0 -2.2,0 Z M8.7,-35 a2.2,2.4 0 1 0 4.4,0 a2.2,2.4 0 1 0 -4.4,0 Z M13.2,-28.8 a1.1,1.1 0 1 0 2.2,0 a1.1,1.1 0 1 0 -2.2,0 Z','#FFFFFF',$null,0,$false),
  @('M-25.1,-23 a4.6,2.9 0 1 0 9.2,0 a4.6,2.9 0 1 0 -9.2,0 Z M15.9,-23 a4.6,2.9 0 1 0 9.2,0 a4.6,2.9 0 1 0 -9.2,0 Z','#99FF7F9E',$null,0,$false),
  @('M-4,-25 C-2.4,-20.8 2.4,-20.8 4,-25',$null,'#1B0E4A',2.1,$false),
  @('M-25,1 C-26,-10 -24,-18 -20,-24 C-25,-27 -31,-24 -35,-15 C-41,-27 -28,-41 -10,-40 C12,-39 26,-20 26,1 C9,7 -9,7 -25,1 Z','felt','#5A0616',3.6,$true),
  @('M-20,-24 C-15,-29 -9,-30 -4,-28',$null,'#CC8E0A20',1.8,$true),
  @('M2,-33 C10,-29 15,-23 17,-16',$null,'#BFFF9A98',3,$true),
  @('F1 M-31.8,0.1 a6.8,6.8 0 1 0 13.6,0 a6.8,6.8 0 1 0 -13.6,0 Z M-24.6,2.6 a7.6,7.6 0 1 0 15.2,0 a7.6,7.6 0 1 0 -15.2,0 Z M-16.5,4.2 a8,8 0 1 0 16,0 a8,8 0 1 0 -16,0 Z M-8.2,4.6 a8.2,8.2 0 1 0 16.4,0 a8.2,8.2 0 1 0 -16.4,0 Z M0.5,4.2 a8,8 0 1 0 16,0 a8,8 0 1 0 -16,0 Z M9.4,2.6 a7.6,7.6 0 1 0 15.2,0 a7.6,7.6 0 1 0 -15.2,0 Z M18.2,0.1 a6.8,6.8 0 1 0 13.6,0 a6.8,6.8 0 1 0 -13.6,0 Z M-44.4,-11.5 a8.4,8.4 0 1 0 16.8,0 a8.4,8.4 0 1 0 -16.8,0 Z','#8E9BBB',$null,0,$true),
  @('F1 M-30.6,-0.5 a5.6,5.6 0 1 0 11.2,0 a5.6,5.6 0 1 0 -11.2,0 Z M-23.4,2 a6.4,6.4 0 1 0 12.8,0 a6.4,6.4 0 1 0 -12.8,0 Z M-15.3,3.6 a6.8,6.8 0 1 0 13.6,0 a6.8,6.8 0 1 0 -13.6,0 Z M-7,4 a7,7 0 1 0 14,0 a7,7 0 1 0 -14,0 Z M1.7,3.6 a6.8,6.8 0 1 0 13.6,0 a6.8,6.8 0 1 0 -13.6,0 Z M10.6,2 a6.4,6.4 0 1 0 12.8,0 a6.4,6.4 0 1 0 -12.8,0 Z M19.4,-0.5 a5.6,5.6 0 1 0 11.2,0 a5.6,5.6 0 1 0 -11.2,0 Z M-43.2,-12 a7.2,7.2 0 1 0 14.4,0 a7.2,7.2 0 1 0 -14.4,0 Z','#DCE4F3',$null,0,$true),
  @('F1 M-30.09,-1.6 a4.59,4.48 0 1 0 9.18,0 a4.59,4.48 0 1 0 -9.18,0 Z M-22.75,0.9 a5.25,5.12 0 1 0 10.5,0 a5.25,5.12 0 1 0 -10.5,0 Z M-14.58,2.5 a5.58,5.44 0 1 0 11.15,0 a5.58,5.44 0 1 0 -11.15,0 Z M-6.24,2.9 a5.74,5.6 0 1 0 11.48,0 a5.74,5.6 0 1 0 -11.48,0 Z M2.42,2.5 a5.58,5.44 0 1 0 11.15,0 a5.58,5.44 0 1 0 -11.15,0 Z M11.25,0.9 a5.25,5.12 0 1 0 10.5,0 a5.25,5.12 0 1 0 -10.5,0 Z M19.91,-1.6 a4.59,4.48 0 1 0 9.18,0 a4.59,4.48 0 1 0 -9.18,0 Z M-42.4,-13.1 a5.7,5.6 0 1 0 11.4,0 a5.7,5.6 0 1 0 -11.4,0 Z','#FFFFFF',$null,0,$true)
 )){
  $path=New-Object Windows.Shapes.Path;$path.Data=[Windows.Media.Geometry]::Parse($part[0])
  if($part[1]){$path.Fill=$(if($fills.ContainsKey($part[1])){$fills[$part[1]]}else{Brush $part[1]})}
  if($part[2]){$path.Stroke=Brush $part[2];$path.StrokeThickness=$part[3];$path.StrokeStartLineCap='Round';$path.StrokeEndLineCap='Round';$path.StrokeLineJoin='Round'}
  $path.RenderTransform=$(if($part[4]){$hat}else{$place});[void]$canvas.Children.Add($path)
 }
 $star=New-Label '+' 19;$star.Foreground=Brush (Palette).Accent;[Windows.Controls.Canvas]::SetLeft($star,68);[Windows.Controls.Canvas]::SetTop($star,8);[void]$canvas.Children.Add($star)
 $script:petMood=New-Label 'Orbit | idle' 11;$petMood.HorizontalAlignment='Center';[void]$stack.Children.Add($canvas);[void]$stack.Children.Add($petMood);$pet.Content.Child=$stack
 $pet.Add_MouseLeftButtonDown({try{$script:pet.DragMove()}catch{}})
 if($cfg.Motion -ne 'Reduced'){
  $transform=New-Object Windows.Media.TranslateTransform;$canvas.RenderTransform=$transform
  $bob=[Windows.Media.Animation.DoubleAnimation]::new(0.0,-5.0,[Windows.Duration]([TimeSpan]::FromSeconds(1.6)));$bob.AutoReverse=$true;$bob.RepeatBehavior=[Windows.Media.Animation.RepeatBehavior]::Forever
  $transform.BeginAnimation([Windows.Media.TranslateTransform]::YProperty,$bob)
 }
 Fit-Screen $pet $cfg.PetPosition;$pet.Show()
}
function Show-Charge([bool]$plugged,[int]$percent){
 Close-Win $script:charge;$script:charge=New-Window 340 152;$charge.ShowActivated=$false
 $sp=New-Object Windows.Controls.StackPanel
 $title=New-Label $(if($plugged){'Power connected'}else{'On battery'}) 20;[void]$sp.Children.Add($title)
 $label=New-Label "$percent% battery" 14;$label.Margin='0,8';[void]$sp.Children.Add($label)
 $meter=New-Object Windows.Controls.ProgressBar;$meter.Maximum=100;$meter.Height=11;$meter.Foreground=Brush (Palette).Accent;$meter.Background=Brush (Palette).Card;[void]$sp.Children.Add($meter)
 $charge.Content.Child=$sp;Fit-Screen $charge 'Center';$charge.Show();Animate-In $charge
 if($cfg.Motion -eq 'Reduced'){$meter.Value=$percent}else{$anim=[Windows.Media.Animation.DoubleAnimation]::new(0.0,[double]$percent,[Windows.Duration]([TimeSpan]::FromMilliseconds(650)));$meter.BeginAnimation([Windows.Controls.Primitives.RangeBase]::ValueProperty,$anim)}
 $script:chargeUntil=[DateTime]::UtcNow.AddSeconds(3)
}
function Show-Bar {
 Close-Win $script:bar;$script:bar=$null;if(!$cfg.TopBar){return}
 $script:bar=New-Window 380 48;$bar.ShowActivated=$false;$bar.Content.Padding='5'
 $sp=New-Object Windows.Controls.StackPanel;$sp.Orientation='Horizontal'
 [void]$sp.Children.Add((New-Button 'Desktop' {Show-Hub}))
 $script:clock=New-Label '' 13;$clock.VerticalAlignment='Center';$clock.Margin='8,0';[void]$sp.Children.Add($clock)
 [void]$sp.Children.Add((New-Button 'Controls' {Show-Hub 'Controls'}));[void]$sp.Children.Add((New-Button 'Drive' {Show-Hub 'Drive'}))
 $bar.Content.Child=$sp;Fit-Screen $bar 'Top';$bar.Show()
}
function Window-List { [AsterDockDesktop.Native]::Windows([uint32]$PID) }
function Snap-Selected([string]$mode){
 $item=$script:winList.SelectedItem;if(!$item){return}
 # Physical coordinates from Windows Forms match Win32; use the selected window's monitor.
 $screen=[System.Windows.Forms.Screen]::FromHandle($item.Handle);$a=$screen.WorkingArea
 $x=$a.X;$y=$a.Y;$w=$a.Width;$h=$a.Height
 switch($mode){'Left'{$w=[int]($w/2)}'Right'{$half=[int]($w/2);$x+=$half;$w-=$half}'Center'{$x+=[int]($w*0.15);$y+=[int]($h*0.1);$w=[int]($w*0.7);$h=[int]($h*0.8)}}
 if($script:snapTimer){$script:snapTimer.Stop()}
 if($cfg.Motion -eq 'Reduced'){
  if([AsterDockDesktop.Native]::Snap($item.Handle,$x,$y,$w,$h)){[void][AsterDockDesktop.Native]::SetForegroundWindow($item.Handle)};return
 }
 [void][AsterDockDesktop.Native]::ShowWindow($item.Handle,9)
 $rect=New-Object AsterDockDesktop.Native+RECT
 if(![AsterDockDesktop.Native]::GetWindowRect($item.Handle,[ref]$rect)){return}
 $script:snapState=@{Handle=$item.Handle;Start=$rect;X=$x;Y=$y;W=$w;H=$h;At=[DateTime]::UtcNow;Duration=$(if($cfg.Motion -eq 'Expressive'){0.36}else{0.22})}
 $script:snapTimer=New-Object Windows.Threading.DispatcherTimer
 $snapTimer.Interval=[TimeSpan]::FromMilliseconds(25)
 $snapTimer.Add_Tick({
  $a=$script:snapState;$r=$a.Start;$t=[Math]::Min(1,([DateTime]::UtcNow-$a.At).TotalSeconds/$a.Duration);$f=1-[Math]::Pow(1-$t,3)
  $ok=[AsterDockDesktop.Native]::Move($a.Handle,[int]($r.Left+($a.X-$r.Left)*$f),[int]($r.Top+($a.Y-$r.Top)*$f),[int](($r.Right-$r.Left)+($a.W-($r.Right-$r.Left))*$f),[int](($r.Bottom-$r.Top)+($a.H-($r.Bottom-$r.Top))*$f))
  if(!$ok -or $t -ge 1){$script:snapTimer.Stop();if($ok){[void][AsterDockDesktop.Native]::SetForegroundWindow($a.Handle)}}
 })
 $snapTimer.Start()
}
function App-Index {
 $paths=@((Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'),(Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs'))
 foreach($p in $paths){if(Test-Path $p){Get-ChildItem -LiteralPath $p -Filter '*.lnk' -Recurse -File -ErrorAction SilentlyContinue|Select-Object -First 350|ForEach-Object{[pscustomobject]@{Name=$_.BaseName;Path=$_.FullName}}}}
}
function Filter-Apps {
 $q=$script:query.Text;$script:appList.ItemsSource=@($script:apps|Where-Object{$_.Name.IndexOf($q,[StringComparison]::OrdinalIgnoreCase) -ge 0}|Select-Object -First 80)
}
function Add-Tab($tabs,[string]$title){
 $tab=New-Object Windows.Controls.TabItem;$tab.Header=$title
 $scroll=New-Object Windows.Controls.ScrollViewer;$scroll.VerticalScrollBarVisibility='Auto';$scroll.Background=Brush (Palette).Base
 $sp=New-Object Windows.Controls.StackPanel;$sp.Margin='12';$scroll.Content=$sp;$tab.Content=$scroll;[void]$tabs.Items.Add($tab);return $sp
}
function Hint($sp,[string]$s){$l=New-Label $s 13;$l.Margin='0,5,0,12';[void]$sp.Children.Add($l)}
function Toggle($sp,[string]$label,[string]$key){
 $c=New-Object Windows.Controls.CheckBox;$c.Content=$label;$c.Foreground=Brush (Palette).Text;$c.Margin='0,7';$c.IsChecked=[bool]$cfg[$key];$c.Tag=$key
 $c.Add_Click({param($sender,$e) $k=[string]$sender.Tag;$cfg[$k]=[bool]$sender.IsChecked;Save-Config;switch($k){'TopBar'{Show-Bar}'Pet'{Show-Pet}'Hotkey'{Set-Hotkey}'Usage'{if(!$cfg.Usage){$script:usageText='AI usage is off.'}else{$script:lastUsage=[DateTime]::MinValue;Refresh-Usage}}}})
 [void]$sp.Children.Add($c)
}
function Choice($sp,[string]$label,[string]$key,$values){
 Hint $sp $label;$c=New-Object Windows.Controls.ComboBox;$c.ItemsSource=$values;$c.SelectedItem=$cfg[$key];$c.Tag=$key;$c.Margin='0,0,0,8'
 $c.Add_SelectionChanged({param($sender,$e)if(!$sender.SelectedItem){return};$cfg[[string]$sender.Tag]=[string]$sender.SelectedItem;Save-Config;Show-Bar;Show-Pet})
 [void]$sp.Children.Add($c)
}
function Set-Hotkey {
 if(!$script:main){return}
 $h=([Windows.Interop.WindowInteropHelper]::new($main)).Handle
 if(!$h.ToInt64()){return}
 if($hotkeyRegistered){[void][AsterDockDesktop.Native]::UnregisterHotKey($h,$hotkeyId);$script:hotkeyRegistered=$false}
 if($cfg.Hotkey){$script:hotkeyRegistered=[AsterDockDesktop.Native]::RegisterHotKey($h,$hotkeyId,0x4003,0x4A);if(!$hotkeyRegistered){[void][Windows.MessageBox]::Show('Ctrl+Alt+J is already in use. No shortcut was registered.','Desktop controls')}}
}
function Show-Hub([string]$tab='Home'){
 if($script:main){
  $main.Show();[void]$main.Activate()
  if($tab -eq 'Controls'){$script:tabs.SelectedIndex=2}elseif($tab -eq 'Drive'){$script:tabs.SelectedIndex=5};return
 }
 $script:main=New-Window 700 530 $true;$main.Title='Desktop controls';$main.Topmost=$false
 $container=New-Object Windows.Controls.DockPanel;$main.Content.Child=$container
 $header=New-Object Windows.Controls.DockPanel;[Windows.Controls.DockPanel]::SetDock($header,'Top')
 $close=New-Button 'Hide' {$script:main.Hide()};[Windows.Controls.DockPanel]::SetDock($close,'Right');[void]$header.Children.Add($close)
 $title=New-Label 'Desktop controls' 24;$title.Margin='8';[void]$header.Children.Add($title);[void]$container.Children.Add($header)
 $script:tabs=New-Object Windows.Controls.TabControl;$tabs.Background=Brush (Palette).Base;$tabs.BorderThickness=0;[void]$container.Children.Add($tabs)
 $homeTab=Add-Tab $tabs 'Home';Hint $homeTab 'Manage the island, dock and desktop companion from the settings menu.'
 [void]$homeTab.Children.Add((New-Button 'Windows multitasking settings' {Open-SettingsUri 'ms-settings:multitasking'}))
 [void]$homeTab.Children.Add((New-Button 'Windows notification settings' {Start-Process 'ms-settings:notifications'}))
 [void]$homeTab.Children.Add((New-Button 'Open native configuration folder' {Start-Process explorer.exe ('"'+$data+'"')}))
 [void]$homeTab.Children.Add((New-Button 'Quit desktop companion' {$script:quit=$true;$script:main.Close();[Windows.Threading.Dispatcher]::CurrentDispatcher.InvokeShutdown()}))
 $launch=Add-Tab $tabs 'Launcher';Hint $launch 'Search installed Start Menu shortcuts. The native island also supports indexed search (Ctrl+Alt+Space).'
 $script:apps=@(App-Index);$script:query=New-Object Windows.Controls.TextBox;$query.Margin='0,0,0,8';$query.Add_TextChanged({Filter-Apps});[void]$launch.Children.Add($query)
 $script:appList=New-Object Windows.Controls.ListBox;$appList.Height=260;$appList.DisplayMemberPath='Name';[void]$launch.Children.Add($appList);Filter-Apps
 $openApp={if($script:appList.SelectedItem){Start-Process -FilePath $script:appList.SelectedItem.Path}};$appList.Add_MouseDoubleClick($openApp);[void]$launch.Children.Add((New-Button 'Launch selected' $openApp))
 $controls=Add-Tab $tabs 'Controls';Hint $controls 'Windows settings links. Use the native Quick Controls panel for volume, brightness, network and Bluetooth.'
 foreach($entry in @(@('Display','ms-settings:display'),@('Sound','ms-settings:sound'),@('Bluetooth','ms-settings:bluetooth'),@('Wi-Fi','ms-settings:network-wifi'),@('Battery','ms-settings:powersleep'),@('Focus','ms-settings:quiethours'))){$b=New-Button $entry[0] {param($sender,$e) Open-SettingsUri $sender.Tag};$b.Tag=$entry[1];[void]$controls.Children.Add($b)}
 $win=Add-Tab $tabs 'Windows';Hint $win 'Select a normal window to snap or activate. Elevated, maximized or special windows may refuse changes.'
 $script:winList=New-Object Windows.Controls.ListBox;$winList.DisplayMemberPath='Title';$winList.Height=180;$winList.ItemsSource=@(Window-List);[void]$win.Children.Add($winList)
 [void]$win.Children.Add((New-Button 'Refresh windows' {$script:winList.ItemsSource=@(Window-List)}))
 $row=New-Object Windows.Controls.WrapPanel
 foreach($mode in @('Left','Right','Center','Fill')){$b=New-Button $mode {param($s,$e) Snap-Selected ([string]$s.Tag)};$b.Tag=$mode;[void]$row.Children.Add($b)}
 [void]$row.Children.Add((New-Button 'Activate' {if($winList.SelectedItem){[void][AsterDockDesktop.Native]::ShowWindow($winList.SelectedItem.Handle,9);[void][AsterDockDesktop.Native]::SetForegroundWindow($winList.SelectedItem.Handle)}}));[void]$win.Children.Add($row)
 $ai=Add-Tab $tabs 'AI';Hint $ai 'Usage is read only and opt-in. Codex quota records may be stale; Claude token counts are not subscription limits.'
 $script:usageLabel=New-Label $usageText 14;[void]$ai.Children.Add($usageLabel)
 [void]$ai.Children.Add((New-Button 'Refresh local metrics' {$script:lastUsage=[DateTime]::MinValue;Refresh-Usage}))
 Drive-BuildTab $tabs
 $settings=Add-Tab $tabs 'Settings'
 Toggle $settings 'Top status strip' 'TopBar';Toggle $settings 'Orbit desktop pet' 'Pet';Toggle $settings 'Charging transition' 'Charging';Toggle $settings 'Read local Claude and Codex usage logs' 'Usage';Toggle $settings 'Ctrl+Alt+J opens desktop hub' 'Hotkey'
 $perm=New-Object Windows.Controls.CheckBox;$perm.Content='Enable one-time AI permission review (Claude / Codex hooks)';$perm.Foreground=Brush (Palette).Text;$perm.Margin='0,7';$perm.IsChecked=Test-Path $permissionFlag
 $perm.Add_Click({param($s,$e)if($s.IsChecked){if([Windows.MessageBox]::Show('The opted-in hook will display full supported tool requests locally and can return a one-time approval. No approval is automatic. Enable?','AI permissions','YesNo','Warning') -eq 'Yes'){[IO.File]::WriteAllText($permissionFlag,'explicit-opt-in-v1')}else{$s.IsChecked=$false}}else{Remove-Item -LiteralPath $permissionFlag -ErrorAction SilentlyContinue}})
 [void]$settings.Children.Add($perm)
 Choice $settings 'Desktop theme (System follows Windows on restart)' 'Theme' @('Midnight','Aurora','Frost','Ember','System')
 Choice $settings 'Animation intensity' 'Motion' @('Reduced','Normal','Expressive')
 Choice $settings 'Pet placement' 'PetPosition' @('Left','Right')
 Hint $settings 'Quick profiles (companion only; restart hub to refresh checkboxes)'
 $profiles=New-Object Windows.Controls.WrapPanel
 foreach($name in @('Work','Relax','Minimal')){
  $b=New-Button $name {param($s,$e)
   switch([string]$s.Tag){
    'Work'{$cfg.TopBar=$true;$cfg.Pet=$false;$cfg.Charging=$true;$cfg.Motion='Reduced'}
    'Relax'{$cfg.TopBar=$true;$cfg.Pet=$true;$cfg.Charging=$true;$cfg.Motion='Expressive'}
    'Minimal'{$cfg.TopBar=$false;$cfg.Pet=$false;$cfg.Charging=$false;$cfg.Motion='Reduced'}
   }
   Save-Config;Show-Bar;Show-Pet;[void][Windows.MessageBox]::Show('Profile applied. Settings checkboxes refresh when you restart the companion.','Desktop controls')
  };$b.Tag=$name;[void]$profiles.Children.Add($b)
 }
 [void]$settings.Children.Add($profiles)
 Hint $settings 'Companion background opacity'
 $opacity=New-Object Windows.Controls.Slider;$opacity.Minimum=65;$opacity.Maximum=100;$opacity.TickFrequency=5;$opacity.IsSnapToTickEnabled=$true;$opacity.Value=[double]$cfg.Opacity
 $opacity.Add_ValueChanged({param($s,$e)$cfg.Opacity=[int]$s.Value;Save-Config;if($main){$main.Content.Background.Opacity=$s.Value/100};if($bar){$bar.Content.Background.Opacity=$s.Value/100};if($pet){$pet.Content.Background.Opacity=$s.Value/100}})
 [void]$settings.Children.Add($opacity)
 Hint $settings 'Native island appearance, dock size and auto-hide are configured separately through the native tray menu.'
 foreach($entry in @(@('Windows personalization','ms-settings:personalization'),@('Colors and transparency','ms-settings:personalization-colors'),@('Wallpaper','ms-settings:personalization-background'),@('Windows animation effects','ms-settings:easeofaccess-visualeffects'),@('Taskbar settings','ms-settings:taskbar'))){$b=New-Button $entry[0] {param($sender,$e) Open-SettingsUri $sender.Tag};$b.Tag=$entry[1];[void]$settings.Children.Add($b)}
 $main.Add_SourceInitialized({
  $source=[Windows.Interop.HwndSource]::FromHwnd(([Windows.Interop.WindowInteropHelper]::new($main)).Handle)
  $script:hotkeyHook=[Windows.Interop.HwndSourceHook]{param($h,$msg,$wp,$lp,[ref]$handled) if($msg -eq 0x0312 -and $wp.ToInt32() -eq $hotkeyId){Show-Hub;$handled.Value=$true};return [IntPtr]::Zero}
  $source.AddHook($script:hotkeyHook);Set-Hotkey
 })
 $main.Add_Closing({param($s,$e)if(!$script:quit){$e.Cancel=$true;$s.Hide()}})
 Fit-Screen $main 'Center';$main.Show();if($tab -eq 'Controls'){$tabs.SelectedIndex=2}elseif($tab -eq 'Drive'){$tabs.SelectedIndex=5};Animate-In $main
}
$script:lastPower=$null
$timer=New-Object Windows.Threading.DispatcherTimer;$timer.Interval=[TimeSpan]::FromMilliseconds(1000)
$timer.Add_Tick({
 try{
  $power=[System.Windows.Forms.SystemInformation]::PowerStatus
  $hasBattery=([int]$power.BatteryChargeStatus -band 128) -eq 0 -and [int]$power.BatteryChargeStatus -ne 255 -and $power.BatteryLifePercent -ge 0
  $online=$power.PowerLineStatus -eq 'Online';$pct=[int][Math]::Round($power.BatteryLifePercent*100)
  if($hasBattery -and $power.PowerLineStatus -ne 'Unknown'){if($null -ne $script:lastPower -and $script:lastPower -ne $online -and $cfg.Charging){Show-Charge $online $pct};$script:lastPower=$online}else{$script:lastPower=$null}
  if($bar){$clock.Text=(Get-Date -Format 'HH:mm')+$(if($hasBattery){"  |  $pct%"}else{''})}
  if($pet){$petMood.Text=$(if($hasBattery -and $pct -lt 20 -and !$online){'Orbit | sleepy'}elseif($hasBattery -and $online){'Orbit | powered'}else{'Orbit | idle'})}
  if($charge -and [DateTime]::UtcNow -gt $script:chargeUntil){Close-Win $script:charge;$script:charge=$null}
  Drive-Poll;Poll-Usage;if($script:usageLabel){$script:usageLabel.Text=$script:usageText}
 }catch{}
})
$tray=New-Object System.Windows.Forms.NotifyIcon;$tray.Icon=[Drawing.SystemIcons]::Application;$tray.Text='Desktop controls';$tray.Visible=$true
$menu=New-Object System.Windows.Forms.ContextMenuStrip;[void]$menu.Items.Add('Open desktop hub',$null,[EventHandler]{Show-Hub});[void]$menu.Items.Add('Quit companion',$null,[EventHandler]{$script:quit=$true;[Windows.Threading.Dispatcher]::CurrentDispatcher.InvokeShutdown()});$tray.ContextMenuStrip=$menu;$tray.Add_DoubleClick({Show-Hub})
try{
 Show-Bar;Show-Pet;Show-Hub;$timer.Start();[Windows.Threading.Dispatcher]::Run()
}finally{
 $timer.Stop();Drive-Cancel;if($script:snapTimer){$script:snapTimer.Stop()};$script:quit=$true
 if($hotkeyRegistered -and $main){try{[void][AsterDockDesktop.Native]::UnregisterHotKey(([Windows.Interop.WindowInteropHelper]::new($main)).Handle,$hotkeyId)}catch{}}
 if($usageJob){try{if(!$usageJob.HasExited){$usageJob.Kill()};$usageJob.Dispose()}catch{}}
 Close-Win $charge;Close-Win $pet;Close-Win $bar;Close-Win $main;$tray.Visible=$false;$tray.Dispose();$mutex.ReleaseMutex();$mutex.Dispose()
}

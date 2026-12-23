# The pictures of try.ps1 on one small sheet, printed so that it can be seen from the log.
Add-Type -AssemblyName System.Drawing
$f = @(Get-ChildItem shots\*.png | Sort-Object Name); if (!$f) { return }
$w = 512; $h = 190; $o = [Drawing.Bitmap]::new($w * 3, $h * [Math]::Ceiling($f.Count / 3)); $g = [Drawing.Graphics]::FromImage($o)
$g.InterpolationMode = 'HighQualityBicubic'; $k = 0
foreach ($x in $f) {
  $b = [Drawing.Image]::FromFile($x.FullName); $cut = [int]($b.Width * $h / $w)
  $at = [Drawing.Rectangle]::new($w * ($k % 3), $h * [Math]::Floor($k / 3), $w - 2, $h - 2)
  $g.DrawImage($b, $at, 0, $b.Height - $cut, $b.Width, $cut, 'Pixel')
  $g.DrawString($x.BaseName, [Drawing.Font]::new('Arial', 9), [Drawing.Brushes]::Red, $at.X + 4, $at.Y + 2); $b.Dispose(); $k++
}
$m = [IO.MemoryStream]::new(); $c = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$q = [Drawing.Imaging.EncoderParameters]::new(1); $q.Param[0] = [Drawing.Imaging.EncoderParameter]::new([Drawing.Imaging.Encoder]::Quality, [long]72)
$o.Save($m, $c, $q); $t = [Convert]::ToBase64String($m.ToArray())
for ($i = 0; $i -lt $t.Length; $i += 4000) { 'SHEET ' + $t.Substring($i, [Math]::Min(4000, $t.Length - $i)) }

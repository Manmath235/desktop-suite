# Current-user DPAPI protected per-account token records. Input only via stdin.
param([ValidateSet('read','write','delete')][string]$Action,[ValidateSet('work','personal')][string]$Slot)
$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Security
$dir=Join-Path $env:LOCALAPPDATA 'AsterDock\drive-auth'
$file=Join-Path $dir ($Slot+'.bin')
$entropy=[Text.Encoding]::UTF8.GetBytes(('AsterDock Drive v1 '+$Slot))
$scope=[Security.Cryptography.DataProtectionScope]::CurrentUser
switch($Action){
 'read' {
  if(Test-Path -LiteralPath $file){
   $bytes=[IO.File]::ReadAllBytes($file)
   if($bytes.Length -gt 65536){throw 'Invalid encrypted token record.'}
   $plain=[Security.Cryptography.ProtectedData]::Unprotect($bytes,$entropy,$scope)
   try{[Console]::Write([Text.Encoding]::UTF8.GetString($plain))}finally{[Array]::Clear($plain,0,$plain.Length)}
  }
 }
 'write' {
  $inputJson=[Console]::In.ReadToEnd()
  if(!$inputJson -or $inputJson.Length -gt 32768){throw 'Invalid token record.'}
  $plain=[Text.Encoding]::UTF8.GetBytes($inputJson)
  try{
   $cipher=[Security.Cryptography.ProtectedData]::Protect($plain,$entropy,$scope)
   New-Item -ItemType Directory -Path $dir -Force|Out-Null
   $temp=Join-Path $dir ([Guid]::NewGuid().ToString()+'.tmp')
   try{[IO.File]::WriteAllBytes($temp,$cipher);if(Test-Path $file){[IO.File]::Replace($temp,$file,$null)}else{[IO.File]::Move($temp,$file)}}finally{if(Test-Path $temp){Remove-Item -LiteralPath $temp -Force}}
  }finally{[Array]::Clear($plain,0,$plain.Length)}
 }
 'delete' {if(Test-Path -LiteralPath $file){Remove-Item -LiteralPath $file -Force}}
}

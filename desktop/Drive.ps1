# Dot-sourced by Desktop.ps1. All Google access is explicit and asynchronous.
$script:driveJob=$null;$script:driveLine=$null;$script:driveSlot='work';$script:driveParent=''
function Drive-SlotValue([string]$base){return $cfg[$base+$(if($script:driveSlot -eq 'work'){'Work'}else{'Personal'})]}
function Drive-SetSlotValue([string]$base,$value){$cfg[$base+$(if($script:driveSlot -eq 'work'){'Work'}else{'Personal'})]=$value;Save-Config}
function Drive-Status([string]$message){if($script:driveStatus){$script:driveStatus.Text=$message}}
function Drive-SafeUrl([string]$link,[bool]$auth=$false){
 try{
  $uri=[Uri]$link
  if(!$uri.IsAbsoluteUri -or $uri.Scheme -ne 'https' -or $uri.UserInfo -or $uri.Port -ne 443){return $false}
  if($auth){return $uri.Host -eq 'accounts.google.com' -and $uri.AbsolutePath -eq '/o/oauth2/v2/auth'}
  return $uri.Host -in @('drive.google.com','docs.google.com','sheets.google.com','slides.google.com')
 }catch{return $false}
}
function Drive-OpenLink([string]$link){
 if(Drive-SafeUrl $link){Start-Process -FilePath $link}else{Drive-Status 'Link is not a supported Google Drive URL.'}
}
function Drive-Start([string]$action,[hashtable]$request=@{}){
 if($script:driveJob){Drive-Status 'A Drive request is already running. Cancel it or wait.';return}
 $node=Get-Command node.exe -ErrorAction SilentlyContinue
 if(!$node){Drive-Status 'Install Node.js 22+ for direct Google sign-in. Mounted Drive remains available.';return}
 $request.clientPath=Drive-SlotValue 'DriveClient'
 if($action -in @('connect','list') -and (!$request.clientPath -or !(Test-Path -LiteralPath $request.clientPath -PathType Leaf))){Drive-Status 'Choose a Google Desktop OAuth client JSON first.';return}
 $pi=New-Object Diagnostics.ProcessStartInfo;$pi.FileName=$node.Source;$pi.Arguments='"'+(Join-Path $root 'hooks\drive.cjs')+'" '+$action+' '+$script:driveSlot
 $pi.UseShellExecute=$false;$pi.CreateNoWindow=$true;$pi.RedirectStandardInput=$true;$pi.RedirectStandardOutput=$true;$pi.RedirectStandardError=$true;$pi.StandardOutputEncoding=[Text.Encoding]::UTF8;$pi.StandardErrorEncoding=[Text.Encoding]::UTF8
 try{
  $script:driveJob=[Diagnostics.Process]::Start($pi);$script:driveStarted=[DateTime]::UtcNow
  $bytes=[Text.Encoding]::UTF8.GetBytes(($request|ConvertTo-Json -Compress -Depth 5));$script:driveJob.StandardInput.BaseStream.Write($bytes,0,$bytes.Length);$script:driveJob.StandardInput.Close()
  $script:driveLine=$script:driveJob.StandardOutput.ReadLineAsync();$script:driveError=$script:driveJob.StandardError.ReadToEndAsync()
  Drive-Status $(if($action -eq 'connect'){'Opening Google sign-in...'}else{'Loading Drive...'})
 }catch{if($script:driveJob){try{$script:driveJob.Kill();$script:driveJob.Dispose()}catch{}};$script:driveJob=$null;Drive-Status 'Drive helper could not start.'}
}
function Drive-Cancel {
 if($script:driveJob){try{if(!$script:driveJob.HasExited){$script:driveJob.Kill()};$script:driveJob.Dispose()}catch{};$script:driveJob=$null;$script:driveLine=$null;Drive-Status 'Request cancelled.'}
}
function Drive-Poll {
 if(!$script:driveJob){return}
 if(([DateTime]::UtcNow-$script:driveStarted).TotalSeconds -gt 165){Drive-Cancel;Drive-Status 'Drive request timed out.';return}
 try{
  if(!$script:driveLine.IsCompleted){return}
  $line=$script:driveLine.GetAwaiter().GetResult()
  if($null -eq $line){
   if($script:driveJob.HasExited){$script:driveJob.Dispose();$script:driveJob=$null;$script:driveLine=$null}
   return
  }
  $script:driveLine=$script:driveJob.StandardOutput.ReadLineAsync()
  $result=$line|ConvertFrom-Json
  switch($result.kind){
   'auth' {if(Drive-SafeUrl $result.url $true){Start-Process -FilePath $result.url;Drive-Status 'Complete Google sign-in in your browser. Return here when finished.'}else{Drive-Cancel;Drive-Status 'Invalid sign-in URL.'}}
   'connected' {Drive-Status ('Connected'+$(if($result.account){' | '+$result.account}else{''})+'. Select Recent, Starred or Shared.')}
   'status' {Drive-Status $(if($result.connected){'Stored sign-in'+$(if($result.account){' | '+$result.account}else{''})+'. Load files to verify access.'}else{'Not connected. Select a Desktop OAuth client file and connect.'})}
   'disconnected' {$script:driveList.ItemsSource=@();Drive-SetSlotValue 'DriveClient' '';Drive-SetSlotValue 'DrivePins' @();Drive-Status $(if($result.revoked){'Disconnected and local credentials removed.'}else{'Local credentials removed. Revoke access in your Google account settings if needed.'})}
   'files' {
    $script:driveList.ItemsSource=@($result.files|Where-Object{$_ -and (Drive-SafeUrl $_.link)}|ForEach-Object {
     $type=switch($_.mimeType){'application/vnd.google-apps.folder'{'Folder'}'application/vnd.google-apps.document'{'Document'}'application/vnd.google-apps.spreadsheet'{'Spreadsheet'}'application/vnd.google-apps.presentation'{'Slides'}default{'File'}}
     [pscustomobject]@{id=$_.id;name=$_.name;mimeType=$_.mimeType;link=$_.link;display=($type+'  |  '+$_.name)}
    })
    Drive-Status ("$($script:driveList.Items.Count) results"+$(if($result.limited){' (limited to the first 300 or incomplete Google search)'}else{''})+'. Select a file to open or pin.')
   }
   'error' {Drive-Status ([string]$result.message)}
   default {Drive-Status 'Unexpected Drive helper response.'}
  }
 }catch{Drive-Cancel;Drive-Status 'Drive helper could not complete the request.'}
}
function Drive-OpenSelection {
 $item=$script:driveList.SelectedItem;if(!$item){return}
 Drive-OpenLink $item.link
}
function Drive-List([string]$mode){
 $q=$script:driveQuery.Text
 Drive-Start 'list' @{mode=$mode;q=$q;parent=$script:driveParent}
}
function Drive-Pin {
 if($script:driveJob){return};$item=$script:driveList.SelectedItem
 if(!$item -or !(Drive-SafeUrl $item.link)){return}
 $pins=@(Drive-SlotValue 'DrivePins'|Where-Object{$_ -and $_.link -ne $item.link})
 $pins+= [pscustomobject]@{id=$item.id;name=$item.name;mimeType=$item.mimeType;link=$item.link;display=$item.display}
 Drive-SetSlotValue 'DrivePins' @($pins|Select-Object -Last 40)
 Drive-Status 'Saved a local project shortcut. Open Pins to view it.'
}
function Drive-Pins {
 if($script:driveJob){return}
 $script:driveList.ItemsSource=@(Drive-SlotValue 'DrivePins'|Where-Object{$_ -and (Drive-SafeUrl $_.link)})
 Drive-Status 'Pinned links are stored locally for this account slot.'
}
function Drive-RemovePin {
 if($script:driveJob){return};$item=$script:driveList.SelectedItem;if(!$item){return}
 $pins=@(Drive-SlotValue 'DrivePins'|Where-Object{$_ -and $_.link -ne $item.link})
 Drive-SetSlotValue 'DrivePins' $pins;Drive-Pins
}
function Drive-ChooseMount {
 $dialog=New-Object System.Windows.Forms.FolderBrowserDialog;$dialog.Description='Choose your Google Drive for desktop folder';$dialog.ShowNewFolderButton=$false
 try{if($dialog.ShowDialog() -eq 'OK'){Drive-SetSlotValue 'DriveMount' $dialog.SelectedPath;Drive-Status 'Drive folder selected. Open it to work in File Explorer.'}}finally{$dialog.Dispose()}
}
function Drive-OpenMount {
 $p=Drive-SlotValue 'DriveMount'
 if($p -and (Test-Path -LiteralPath $p -PathType Container)){Start-Process -FilePath explorer.exe -ArgumentList ('"'+$p+'"')}
 else{Drive-Status 'Choose an available streamed or mirrored Drive folder first.'}
}
function Drive-BuildTab($tabs){
 $panel=Add-Tab $tabs 'Drive'
 Hint $panel 'Google Drive | Search and open cloud files. A direct account connection lists file metadata only; editing stays in Google Docs, Sheets, Slides or File Explorer.'
 $slotRow=New-Object Windows.Controls.WrapPanel
 $slotBox=New-Object Windows.Controls.ComboBox;$slotBox.ItemsSource=@('Work','Personal');$slotBox.SelectedIndex=0;$slotBox.Width=115;$slotBox.Margin='4';[void]$slotRow.Children.Add($slotBox)
 $slotBox.Add_SelectionChanged({param($s,$e)if($script:driveJob){Drive-Cancel};$script:driveSlot=([string]$s.SelectedItem).ToLowerInvariant();$script:driveList.ItemsSource=@();$script:driveParent='';Drive-Start 'status'})
 [void]$slotRow.Children.Add((New-Button 'Choose OAuth client' {
  if($script:driveJob){return}
  $d=New-Object Microsoft.Win32.OpenFileDialog;$d.Filter='Google Desktop OAuth JSON (*.json)|*.json';$d.CheckFileExists=$true
  if($d.ShowDialog()){$old=Drive-SlotValue 'DriveClient';if($old -and $old -ne $d.FileName){Drive-Status 'Disconnect the current account before changing OAuth clients.';return};Drive-SetSlotValue 'DriveClient' $d.FileName;Drive-Status 'Client file selected. Google sign-in requires explicit consent.'}
 }))
 [void]$slotRow.Children.Add((New-Button 'Connect' {Drive-Start 'connect'}));[void]$slotRow.Children.Add((New-Button 'Status' {Drive-Start 'status'}))
 [void]$slotRow.Children.Add((New-Button 'Disconnect' {if([Windows.MessageBox]::Show('Remove this account authorization, local saved credentials and cloud pins?','Google Drive','YesNo','Question') -eq 'Yes'){Drive-Start 'disconnect'}}))
 [void]$slotRow.Children.Add((New-Button 'Cancel' {Drive-Cancel}))
 [void]$panel.Children.Add($slotRow)
 $script:driveStatus=New-Label 'Choose your account or use a mounted Drive folder.' 12;$driveStatus.Foreground=Brush (Palette).Sub;$driveStatus.Margin='4,6';[void]$panel.Children.Add($driveStatus)
 $script:driveQuery=New-Object Windows.Controls.TextBox;$driveQuery.Margin='4';$driveQuery.FontSize=14;$driveQuery.ToolTip='Search file names';$driveQuery.Add_KeyDown({param($s,$e)if($e.Key -eq 'Enter'){Drive-List 'search'}});[void]$panel.Children.Add($driveQuery)
 $actions=New-Object Windows.Controls.WrapPanel
 foreach($entry in @(@('Search','search'),@('Recent','recent'),@('Starred','starred'),@('Shared','shared'))){$b=New-Button $entry[0] {param($s,$e)Drive-List ([string]$s.Tag)};$b.Tag=$entry[1];[void]$actions.Children.Add($b)}
 [void]$actions.Children.Add((New-Button 'Pins' {Drive-Pins}));[void]$panel.Children.Add($actions)
 $script:driveList=New-Object Windows.Controls.ListBox;$driveList.DisplayMemberPath='display';$driveList.Height=180;$driveList.Margin='4';$driveList.Add_MouseDoubleClick({Drive-OpenSelection});[void]$panel.Children.Add($driveList)
 $fileActions=New-Object Windows.Controls.WrapPanel
 [void]$fileActions.Children.Add((New-Button 'Open' {Drive-OpenSelection}))
 [void]$fileActions.Children.Add((New-Button 'Browse folder' {if($script:driveList.SelectedItem.mimeType -eq 'application/vnd.google-apps.folder'){$script:driveParent=$script:driveList.SelectedItem.id;Drive-List 'folder'}else{Drive-Status 'Select a folder first.'}}))
 [void]$fileActions.Children.Add((New-Button 'Pin link' {Drive-Pin}))
 [void]$fileActions.Children.Add((New-Button 'Remove pin' {Drive-RemovePin}))
 [void]$panel.Children.Add($fileActions)
 Hint $panel 'Quick create opens Google in your browser. Check the active Google account before creating a company document.'
 $links=New-Object Windows.Controls.WrapPanel
 foreach($entry in @(@('Drive web','https://drive.google.com/drive/u/0/my-drive'),@('New Doc','https://docs.google.com/document/u/0/create'),@('New Sheet','https://docs.google.com/spreadsheets/u/0/create'),@('New Slides','https://docs.google.com/presentation/u/0/create'))){$b=New-Button $entry[0] {param($s,$e)Drive-OpenLink ([string]$s.Tag)};$b.Tag=$entry[1];[void]$links.Children.Add($b)}
 [void]$panel.Children.Add($links)
 $mount=New-Object Windows.Controls.WrapPanel
 [void]$mount.Children.Add((New-Button 'Choose synced folder' {Drive-ChooseMount}));[void]$mount.Children.Add((New-Button 'Open synced folder' {Drive-OpenMount}));[void]$panel.Children.Add($mount)
 Hint $panel 'Synced folders require the official Google Drive for desktop application. No sync progress is fabricated. If your company blocks OAuth, use its approved Drive access instead.'
}

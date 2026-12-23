# Invoked only by the opted-in hook. Input is a bounded ASCII JSON rendering, not code.
$ErrorActionPreference='Stop'
try {
 Add-Type -AssemblyName PresentationFramework,PresentationCore,WindowsBase
 $body=[Console]::In.ReadToEnd()
 if (!$body -or $body.Length -gt 12000) { return }
 [xml]$x=@'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Title="AI permission" Width="670" Height="520" MinWidth="450" WindowStartupLocation="CenterScreen" Background="#141C2C" Foreground="#F4F6FF" Topmost="True" ShowInTaskbar="True">
 <Grid Margin="24"><Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="*"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
 <TextBlock FontSize="23" FontWeight="SemiBold" Text="Review this tool request"/>
 <TextBlock Grid.Row="1" Margin="0,10,0,12" TextWrapping="Wrap" Foreground="#B8C5DF" Text="This is a one-time request. Inspect the entire tool input and working directory. Closing or expiry returns control to the coding tool."/>
 <TextBox Grid.Row="2" x:Name="Details" Background="#202B40" Foreground="#F4F6FF" FontFamily="Consolas" FontSize="13" IsReadOnly="True" TextWrapping="Wrap" VerticalScrollBarVisibility="Auto" Padding="12"/>
 <CheckBox Grid.Row="3" x:Name="Reviewed" Margin="0,14,0,8" Foreground="#F4F6FF" Content="I reviewed the full request and authorize this action once"/>
 <StackPanel Grid.Row="4" Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,8,0,0">
 <Button x:Name="Terminal" Content="Use terminal" IsCancel="True" Padding="14,7" Margin="4"/><Button x:Name="Deny" Content="Deny" Padding="14,7" Margin="4"/><Button x:Name="Allow" Content="Allow once" Padding="14,7" Margin="4" IsEnabled="False"/>
 </StackPanel></Grid>
</Window>
'@
 $w=[Windows.Markup.XamlReader]::Load(([System.Xml.XmlNodeReader]::new($x)))
 $w.FindName('Details').Text=$body
 $allow=$w.FindName('Allow');$reviewed=$w.FindName('Reviewed')
 $script:decision='';$script:start=[DateTime]::UtcNow
 $reviewed.Add_Checked({$allow.IsEnabled=$true})
 $reviewed.Add_Unchecked({$allow.IsEnabled=$false})
 $allow.Add_Click({if($reviewed.IsChecked -and ([DateTime]::UtcNow-$script:start).TotalSeconds -lt 22){$script:decision='allow';$w.Close()}})
 $w.FindName('Deny').Add_Click({$script:decision='deny';$w.Close()})
 $w.FindName('Terminal').Add_Click({$w.Close()})
 $timer=New-Object Windows.Threading.DispatcherTimer
 $timer.Interval=[TimeSpan]::FromMilliseconds(250)
 $timer.Add_Tick({$left=22-[int]([DateTime]::UtcNow-$script:start).TotalSeconds;if($left -le 0){$w.Close()}else{$w.Title="AI permission - ${left}s"}})
 $timer.Start()
 try{[void]$w.ShowDialog()}finally{$timer.Stop()}
 if($script:decision){[Console]::Write($script:decision)}
}catch{ # No approval on failure.
}

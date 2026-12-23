[Setup]
AppName={#AppName}
AppVersion={#Version}
AppPublisher=AsterDock contributors
DefaultDirName={localappdata}\Programs\{#Folder}
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DisableWelcomePage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
CloseApplications=no
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
OutputDir=..\dist\installers
UninstallDisplayName={#AppName}

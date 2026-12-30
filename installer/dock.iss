; The complete dock, for one user. Settings already there are kept.
#define AppName "AsterDock"
#define Folder "AsterDock"
#define HostClass "AsterDockOverlay"
#include "common.iss"
#include "close.iss"

[Setup]
AppId={{E5E4A01E-39D4-4452-99A9-030730978A33}
OutputBaseFilename=AsterDock-Complete-Setup
LicenseFile=..\LICENSE
SetupIconFile=..\res\asterdock.ico
UninstallDisplayIcon={app}\AsterDock.exe

[Messages]
WelcomeLabel2=This installs the dock.%n%nWhile it runs, the dock takes the place of the Windows taskbar. Quit it and the taskbar comes back.%n%nIt starts when you sign in; Settings can turn that off.

[Tasks]
Name: desktopicon; Description: "Put a shortcut on the desktop"

[Files]
Source: "..\dist\AsterDock\*"; DestDir: "{app}"; Excludes: "\data"; Flags: recursesubdirs ignoreversion
Source: "dock.toml"; DestDir: "{app}\data"; DestName: "config.toml"; Flags: onlyifdoesntexist uninsneveruninstall

; Earlier versions started from here; now the program itself keeps the Run entry
; (Settings > General > Start with Windows).
[InstallDelete]
Type: files; Name: "{userstartup}\AsterDock.lnk"

[Icons]
Name: "{autoprograms}\AsterDock"; Filename: "{app}\AsterDock.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\AsterDock"; Filename: "{app}\AsterDock.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\AsterDock.exe"; WorkingDir: "{app}"; Description: "Start AsterDock now"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{app}\AsterDock.exe"; Parameters: "--forget-claude"; RunOnceId: "ForgetClaude"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'AsterDock');
end;

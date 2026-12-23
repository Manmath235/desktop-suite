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

[Messages]
WelcomeLabel2=This installs the complete dock, with Santa.%n%nWhile it runs, the dock takes the place of the Windows taskbar. Quit it and the taskbar comes back.

[Tasks]
Name: desktopicon; Description: "Put a shortcut on the desktop"
Name: startup; Description: "Start it when I sign in"; Flags: unchecked

[Files]
Source: "..\dist\AsterDock\*"; DestDir: "{app}"; Excludes: "\data"; Flags: recursesubdirs ignoreversion
Source: "dock.toml"; DestDir: "{app}\data"; DestName: "config.toml"; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{autoprograms}\AsterDock"; Filename: "{app}\AsterDock.exe"; WorkingDir: "{app}"; IconFilename: "{sys}\imageres.dll"; IconIndex: 109
Name: "{autodesktop}\AsterDock"; Filename: "{app}\AsterDock.exe"; WorkingDir: "{app}"; IconFilename: "{sys}\imageres.dll"; IconIndex: 109; Tasks: desktopicon
Name: "{userstartup}\AsterDock"; Filename: "{app}\AsterDock.exe"; Parameters: "--startup"; WorkingDir: "{app}"; Tasks: startup

[Run]
Filename: "{app}\AsterDock.exe"; WorkingDir: "{app}"; Description: "Start AsterDock now"; Flags: postinstall nowait skipifsilent

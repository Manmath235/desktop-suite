; Just Santa, for one user. He runs beside the dock or without it.
#define AppName "Santa Pet"
#define Folder "SantaPet"
#define HostClass "SantaPetHost"
#include "common.iss"
#include "close.iss"

[Setup]
AppId={{C62319B9-86FE-4119-9DFB-B8A4443594FC}
OutputBaseFilename=Santa-Pet-Setup
SetupIconFile=santa.ico
UninstallDisplayIcon={app}\santa.ico

[Messages]
WelcomeLabel2=This puts Santa on your desktop. Nothing else is installed.%n%nRight-click him to quit.

[Tasks]
Name: desktopicon; Description: "Put a shortcut on the desktop"
Name: startup; Description: "Start him when I sign in"; Flags: unchecked

[Files]
Source: "..\dist\AsterDock\AsterDock.exe"; DestDir: "{app}"; DestName: "SantaPet.exe"; Flags: ignoreversion
Source: "santa.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\licenses\*"; DestDir: "{app}\licenses"; Flags: recursesubdirs ignoreversion
Source: "santa.toml"; DestDir: "{app}\data"; DestName: "config.toml"; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{autoprograms}\Santa Pet"; Filename: "{app}\SantaPet.exe"; WorkingDir: "{app}"; IconFilename: "{app}\santa.ico"
Name: "{autodesktop}\Santa Pet"; Filename: "{app}\SantaPet.exe"; WorkingDir: "{app}"; IconFilename: "{app}\santa.ico"; Tasks: desktopicon
Name: "{userstartup}\Santa Pet"; Filename: "{app}\SantaPet.exe"; WorkingDir: "{app}"; IconFilename: "{app}\santa.ico"; Tasks: startup

[Run]
Filename: "{app}\SantaPet.exe"; WorkingDir: "{app}"; Description: "Start Santa now"; Flags: postinstall nowait skipifsilent

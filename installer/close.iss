; Ends a running copy the clean way, so the dock gives Windows' taskbar back.
; HostClass is the window it listens on.
[Code]
const
  WM_APP_QUIT = $800B;

function Ended: Boolean;
var
  W: HWND;
  I: Integer;
begin
  W := FindWindowByClassName('{#HostClass}');
  if W <> 0 then
  begin
    PostMessage(W, WM_APP_QUIT, 0, 0);
    I := 0;
    while (FindWindowByClassName('{#HostClass}') <> 0) and (I < 50) do
    begin
      Sleep(200);
      I := I + 1;
    end;
    Sleep(1000);
  end;
  Result := FindWindowByClassName('{#HostClass}') = 0;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if Ended then
    Result := ''
  else
    Result := '{#AppName} is still running. Quit it, then try again.';
end;

function InitializeUninstall: Boolean;
begin
  Result := Ended;
  if not Result then
    SuppressibleMsgBox('{#AppName} is still running. Quit it, then try again.', mbError, MB_OK, IDOK);
end;

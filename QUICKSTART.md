# AsterDock quick start • 0.5.1

## The quick way

Open `download/AsterDock-Setup.exe` from this repository and press Install. It installs for your account only; README.md says how to check the file. The two options below are for building it yourself.

## Option 1: Build without installing developer tools on your PC

1. Extract the source ZIP on your PC.
2. Create a new private GitHub repository, then upload the contents of the AsterDock directory, including the hidden .github folder. Do not upload the original ZIPs or personal config/agent data.
3. Go to Actions → Windows portable preview → Run workflow (main branch). The workflow needs a Windows runner allowance and Internet access to fetch Rust dependencies.
4. When it finishes successfully, download the **AsterDock-Windows-x64** artifact. If the job fails, keep the build log for debugging rather than trying to run a partial artifact.
5. Extract the artifact to a writable folder and run **Start-AsterDock.ps1** (or AsterDock.exe for native-only mode). Do not bypass Windows security warnings; this preview is unsigned.

## Option 2: Build locally

Required: Windows 10 version 2004 or newer / Windows 11 x64, Rust stable with MSVC, Visual Studio Build Tools (Desktop development with C++ plus Windows SDK). Node.js 22 or later is only needed for AI coding hooks and hook tests.

Open PowerShell in the extracted source folder:
```powershell
rustup target add x86_64-pc-windows-msvc
.\scripts\build-windows.ps1
```
If your PowerShell policy prevents running local scripts, use the manual build below instead of changing the policy:
```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
```
Copy the resulting target\x86_64-pc-windows-msvc\release\asterdock.exe into a new folder alongside hooks, desktop, licenses, Start-AsterDock.ps1, README.md, QUICKSTART.md, and portable\data (rename that folder to data). The script does this automatically in dist\AsterDock; scripts\install-windows.ps1 then installs that folder for your user (Start menu, Settings > Apps, start at sign-in). Never use the original PixelPerch installer or MSIX for this fork.

## First launch

- Exit Islet and PixelPerch first. Only one taskbar replacement should operate at a time.
- Hover over the top-center floating island. Right-click it for Settings and Quit (there is no tray icon unless you turn it on).
- The robot at the bottom of the screen tells you what needs you. Click it for the list, right-click it for Quiet for 1 hour or Hide robot. It shows the messages of every app whose notifications are on in Windows, up to eight lines each; Settings > Robot turns single apps off, and chooses whether it moves about and talks to you.
- Settings > Robot > Allow and Deny puts both on the robot's message when Claude Code asks for something. It adds one entry to Claude Code's `settings.json` (a copy is kept beside it); the same switch takes it out. Allow only shows when the whole question fits on the message, and only a real click counts. Sessions that were already open may have to be started again.
- The selected Midnight Glass preset includes Search, Tools, Coding activity, Calendar, To-do, Notifications, Clipboard, Screenshots, Shelf, Widgets and Controls. Settings > Tabs turns any of them off.
- The setup asks whether the dock takes the place of the Windows taskbar; Settings > Taskbar changes it later. A portable build leaves the taskbar as it is until you turn the dock on there. Restore via the island's right-click menu or quit AsterDock.
- Search: Ctrl+Alt+Space. It starts when you sign in; Settings > General turns that off. The screenshot key, clipboard recording and file preview are off in the bundled preset and can be selected in Settings.
- Settings > Taskbar > Alt+Tab wheel shows your open windows in a circle instead of Windows' own Alt+Tab. It is off until you turn it on.

## Optional: connect your coding agents

Do this in the final, stable portable application directory, not a temporary Downloads folder. Install Node.js 22+ on PATH (including the coding tool’s shell) if missing; neither Electron nor npm dependencies are required.

Open PowerShell in the folder containing hooks:
```powershell
node .\hooks\setup-hooks.cjs install claude
# Or connect Codex:
node .\hooks\setup-hooks.cjs install codex
# Or both:
node .\hooks\setup-hooks.cjs install both
```
Close and restart Claude Code / Codex sessions so they load the modified hook config. Existing unrelated settings are preserved, and each changed original settings file gets a timestamped backup. No hooks install automatically. The default is read-only. To enable one-time reviews, open the companion Settings tab and explicitly enable AI permission review. The hook shows a bounded complete request in a separate dialog, and only returns allow/deny after a user action; otherwise the terminal handles the request. Disable the checkbox to return to read-only. Reinstall hooks from this version to update the permission timeout.

To disconnect:
```powershell
node .\hooks\setup-hooks.cjs remove both
```
Choose only the agents that you installed if appropriate. Removal deletes only AsterDock's handlers and their snapshots, and preserves unrelated settings. Restart coding sessions again. If moving the app, remove hooks first, move it, then reinstall from the new location.

## Recovery and privacy

- Quit from the island's right-click menu. If Windows taskbar does not return, turn off Taskbar in AsterDock and restart it from the same directory, then quit. The inherited watchdog attempts restoration after an unexpected exit. Runtime behavior on your Windows PC still needs testing. If necessary, restart Windows Explorer using Task Manager after resolving the taskbar setting.
- Turn off Start with Windows before deleting the portable directory. Remove hooks before deleting it.
- Agent data: %LOCALAPPDATA%\AsterDock\agent-activity. Snapshots store hashed session IDs, a project folder basename, activity category, state and timestamp. No prompts, raw commands, tool output or access tokens are kept. Completed sessions fade after 10 minutes; working after two hours; waiting after one hour. Old files are pruned on hook activity. Remove hooks and then delete this folder if desired.
- Other settings and user data: data folder beside the portable app. Preserve it when manually updating. Network services inherited from PixelPerch, such as weather, are separate from the offline agent integration.

## Desktop companion
Run Start-AsterDock.ps1 from the portable output folder. Use -NativeOnly or -DesktopOnly to launch just one component. The companion has its own tray icon, settings and saved data/desktop.json, optional Ctrl+Alt+J hotkey, charge overlay, AI usage tab and status strip. Quit both processes using their tray menus. The permission flag is stored in %LOCALAPPDATA%\AsterDock\desktop-permissions.enabled; disable in Settings (or delete that flag) before removing hooks. The flag persists across restarts; closing the companion does not disable it. The native dock and clipboard remain opt-in. Do not bypass PowerShell policies.

## Google Drive workspace
See GOOGLE-DRIVE.md for optional direct sign-in and mounted Drive setup. No credentials are bundled. Work and Personal connection slots, search, recent/starred/shared and local pins are in the desktop hub Drive tab.

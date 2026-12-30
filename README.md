# AsterDock 0.5.1

A dynamic island, a floating dock and a small robot assistant for the Windows desktop. Native Rust, one program of about 3 MB, no Electron and no browser in the background.

![The robot at its desk, and with a question from Claude Code](res/readme/robot.png)

## Install

1. Download **[AsterDock-Setup.exe](download/AsterDock-Setup.exe?raw=true)** (Windows 11, or Windows 10 version 2004 or later, 64-bit).
2. Open it, choose whether the dock takes the place of the Windows taskbar, and press **Install**.

![The setup window](res/readme/setup.png)

- It installs for your account only and needs no administrator. It starts when you sign in; Settings > General turns that off.
- **The file is not signed**, so Windows SmartScreen warns about it. Compare it with [SHA256SUMS.txt](download/SHA256SUMS.txt) first (`Get-FileHash AsterDock-Setup.exe`), and use **More info > Run anyway** only if you trust this repository. You can also build it yourself, see below.
- To update, run a newer setup: your settings stay. To remove it, use Settings > Apps in Windows.
- Quit other docks and taskbar replacements (PixelPerch, Islet) first.

Rest the pointer on the island at the top of the screen to open it; right-click it for Settings and Quit. If you quit, the Windows taskbar comes back. More in [QUICKSTART.md](QUICKSTART.md).

## What it does

**Robot.** Sits at its desk at the bottom of the screen and gets up when something needs you:
- a meeting, 5 minutes before it starts, with Join
- a coding agent that waits for your OK or is done
- new mail and messages, with their full text, from every app whose notifications are on in Windows
- to-dos that are due

Apps you turn off in Settings > Robot are only a number on its desk. Meanwhile it types, has a coffee, stretches, goes for a walk or sleeps, and now and then it asks how you are. Drag it along the bottom edge; right-click it for an hour of quiet.

**Allow and Deny.** Answer Claude Code's questions right on the robot's message. Off until you turn it on in Settings > Robot, as it adds an entry to Claude Code's settings (a copy is kept, and the same switch removes it). Allow only shows when the whole request can be read on the message, and only a real click counts. Without an answer, Claude Code's own question stays.

**Island.** Search (Ctrl+Alt+Space), calendar and reminders, to-dos, clipboard history, file shelf, notifications, screenshots and file converter, quick controls, widgets, and small popups for volume, brightness and devices.

**Tools.** ChatGPT, Claude and Notion a click away, plus any app on your PC or website you add, under the name you give it. Every tile can be removed.

**Dock and top bar.** A floating dock with zoom, pins, previews and jump lists, and a watchdog that brings the Windows taskbar back after a crash. The top bar shows time, connections, load, weather and your next event.

It is made to be light: about 0.3 to 0.5 % of one processor core at rest on the laptop it was measured on. It is an ordinary program and shows in Task Manager under its own name.

## Privacy

What the robot reads stays on your PC: its rules are fixed, no AI service is asked, and message texts are not written down. The app itself goes online for two things: the weather (Open-Meteo, with a rounded position; Settings > Top bar turns it off) and the calendars you add. Google Drive is only contacted if you connect it in the companion.

## Build it yourself

Needs Rust stable (MSVC), the Visual Studio C++ Build Tools and the Windows SDK.

```powershell
.\scripts\build-windows.ps1
```

This makes `dist\AsterDock` (portable, with the optional parts below) and `dist\AsterDock-Setup.exe` (the same program, which sets itself up under that name). `scripts\build-installers.ps1` makes an Inno Setup installer from the portable folder; the GitHub workflow does all of it on every push to `main`.

Tests:

```powershell
cargo test --locked
node --test tests/*.test.cjs
```

## Optional parts, only in the portable folder

- **Desktop companion** (`Start-AsterDock.ps1`): an older WPF hub with charging animations and window snapping. It is to be replaced by native parts.
- **Coding hooks** (`hooks/`, needs Node): the state of Claude Code and Codex sessions in the Coding tab.
- **Google Drive**: metadata only, with your own OAuth client. See [GOOGLE-DRIVE.md](GOOGLE-DRIVE.md).

## State

A preview. The automated tests pass on Windows 11, but a good part has not been confirmed by hand on a real desktop yet, among it a second screen, a real meeting and a click on Allow. [FEATURE-MATRIX.md](FEATURE-MATRIX.md) says for each feature how far it is, [WINDOWS-VALIDATION.md](WINDOWS-VALIDATION.md) lists what to try by hand.

There is no injection into Explorer and no change to system files or security settings.

## Attribution

- PixelPerch 1.4.0: copyright (c) 2026 Rover1218, https://github.com/Rover1218/PixelPerch
- Islet 2.6.20: copyright (c) 2026 goprocker, https://github.com/goprocker/Islet

The original MIT notices are in [LICENSE](LICENSE) and `licenses/`, those of the brand artwork in `res/brands/LICENSE.txt`. AsterDock is an independent fork and not endorsed by either project.

# AsterDock 0.4.1 | Desktop suite source preview

A Windows desktop enhancement suite with the native Rust island and dock from AsterDock 0.1, plus an optional lightweight WPF desktop companion. The design is original Midnight Glass: floating slate or frost surfaces, soft accent colors, an independent celestial pet and restrained animation. It is inspired by modern desktop experiences, not a replica of macOS.

## What is in this source
- Native app: floating island and dock, media, system popups, search, widgets, notes, calendar, reminders, todos, clipboard, file shelf, quick controls, task manager, screen time, wallpaper, settings and tools. Optional dock with inherited taskbar watchdog and recovery.
- Desktop companion: status strip, animated charge transitions, draggable Orbit pet, launcher, window list and opt-in snap animations, system settings links, theme/profile/opacity/motion controls.
- Coding integration: local Claude Code and Codex status, build/test summaries, opt-in local usage metrics, and one-time desktop permission review for supported tool requests. No persistent approvals, credential access or agent telemetry.
- Four matched palettes: Midnight, Aurora, Frost, Ember. The desktop companion also has System theme and Work/Relax/Minimal profiles. The native theme is independently selectable via its existing Settings.
- Unified launcher, portable Windows build and CI workflow. The WPF companion uses Windows PowerShell and .NET/WPF, not Electron or a background web server. Node is optional for coding tools.

Google Drive: optional Work and Personal slots, metadata-only OAuth, mounted folder shortcuts, file search, Recent/Starred/Shared and local pins. See **GOOGLE-DRIVE.md**. Product branding was removed from the visible UI; generic icons remain.

See **FEATURE-MATRIX.md** for all Phase 1–4 requirements, verification status and remaining limitations. See **WINDOWS-VALIDATION.md** for Claude's Windows build and test checklist.

## Build
Run scripts/build-windows.ps1 with Rust stable MSVC, Visual Studio C++ Build Tools and Windows SDK. Launch the portable output through Start-AsterDock.ps1 (or native exe directly). See QUICKSTART.md.

**Status:** source preview, not a compiled or signed release. Node tests were executed in the build workspace; Windows UI, Rust, PowerShell WPF and live provider integrations need Windows validation. No laptop settings or real agent configurations were modified during preparation.

## Design and safety
No Explorer injection, shell replacement beyond the existing optional dock, permanent security policy modification, system file patching, or privileged installer. Global system animations, custom icon packs, full Control Center replacement and universal notification capture remain limited or deferred. Native notification mirroring needs an independently signed package; Windows banners are not suppressed. Claude plan quotas are not fabricated; local observed token consumption is not subscription usage. Codex quota records may be stale.

## Attribution
- PixelPerch 1.4.0: copyright (c) 2026 Rover1218, https://github.com/Rover1218/PixelPerch
- Islet 2.6.20: copyright (c) 2026 goprocker, https://github.com/goprocker/Islet
Original MIT notices are preserved in LICENSE and licenses/; original brand artwork notices in res/brands/LICENSE.txt. AsterDock is an independent fork and not endorsed by either project.

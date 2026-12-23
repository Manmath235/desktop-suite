# AsterDock 0.4.1 • Phase 1–4 feature inventory

Review status terminology: **Native** = inherited working source or earlier custom Rust code, not Windows-tested in this workspace. **New** = new implementation in this archive, not Windows-tested. **Partial** = intentionally limited implementation or missing integration. **Deferred** = not implemented. The phase number is a scope label, not a completion certification.

| Phase | Feature | Status / location |
|---|---|---|
| 1 | Floating Dynamic Island, resize, expand/collapse | Native: src/app.rs, render/, ui/, window/ |
| 1 | App dock with zoom, animation, position, hide/restore, pins | Native: src/taskbar, opt-in, watchdog |
| 1 | Launch bounce | Partial: existing dock animations; no separate new custom bounce |
| 1 | Media art, player controls, volume, brightness, Bluetooth | Native: src/music, controls, popups; provider dependent |
| 1 | AI session activity and build/test summaries | Native: src/agents.rs, hooks; 27 local JS tests across helpers |
| 1 | AI usage limits / reset | New: hooks/usage-snapshot.cjs, desktop AI tab. Codex reported records, Claude last context input and observed tokens only. Claude quota unavailable |
| 1 | One-shot AI permission window | New: opt-in desktop checkbox, hooks/permission.cjs, desktop/PermissionReview.ps1. Supported tools only; no decision on timeout/error/close |
| 1 | Desktop pet | New: original Orbit pet, floating desktop window, draggable, bounce motion, battery-dependent state |
| 1 | Charging animation | New: actual AC transition, battery meter animated, no initial/desktop fake event |
| 2 | Top menu/status bar | New: compact left status strip with time, battery, hub and controls. Not full active-app menu extraction |
| 2 | Control centre | Native Quick Controls + companion settings link shortcuts |
| 2 | Calendar, reminders, clock, weather and desktop widgets | Native island widgets, calendar, todo. Detached configurable widgets beyond Orbit deferred |
| 2 | Status / notifications | Native system/coding popups; general mirroring requires new signed identity, not enabled |
| 3 | Universal search | Native Search panel / hotkey, plus shortcut launcher in companion |
| 3 | Clipboard history | Native, off by default (user opt-in) |
| 3 | File access, shelf, notes | Native file search, shelf, notes and tools |
| 3 | Window manager | New window picker, activate, left/right/center/fill, animated opt-in snap; per-window, not global compositor |
| 3 | Workspace switching / graphical window overview | Partial: Windows multitasking settings link; window title list; existing Windows Task View available via Win+Tab, no custom visual workspace manager |
| 3 | Focus, timer and system stats | Native timer, screen time and task manager; companion Focus settings shortcut |
| 4 | Theme presets / colors / transparency | Native four matching presets; companion four palettes + Windows system choice, opacity, motion |
| 4 | Light/dark/automatic theme | Partial: System choice reads Windows on companion restart; native independent theme chooser |
| 4 | Multiple profiles | New Work/Relax/Minimal quick profiles for companion toggles; native profile integration deferred |
| 4 | Animation speed/intensity | Native dock speed; new companion reduced/normal/expressive transitions |
| 4 | Windows desktop wallpaper / personalization | Native wallpaper module + direct Windows settings entry points |
| 4 | Global keyboard shortcuts | Native search hotkey; optional Ctrl+Alt+J companion hub shortcut |
| 4 | Custom icon packs | Deferred: existing Windows icons and native branding; no external icon pack manager |
| 4 | Global minimise/maximise, window open/close animations / OS theme patching | Deferred: no Explorer injection, registry theme hacks or global compositor replacement; supported Windows settings only |
| 4 | Integrated polished installer, single process, full auto-start | Deferred to phase 5. Portable launcher runs Rust and companion separately; optional native startup settings retained |

## Implementation boundaries
The native app and companion are two local processes. Their themes and permissions are deliberately separate settings; the launcher starts both. The companion uses WPF, not native Rust; it is an additive prototype for Claude to refine or port. Top strip/pet position use primary work area, snap uses target display. Check mixed DPI and fullscreen behavior. No installation or patching of the real system was done.

AI permission: user must opt in to hooks and separately turn on the checkbox. Supported exact JSON tool input and working directory are displayed in a one-time modal, all non-ASCII chars rendered as JSON escapes to avoid spoofed text. Request expires after 22s, hook child timeout 26s. No credentials, input persistence, permanent permission rules, or automatic decisions. Same-user processes are trusted; do not enable on an untrusted shared account. Read-only default and unsupported requests use provider prompt. Verify actual provider versions.

## 0.4.1 additions
| Feature | Status |
|---|---|
| Google OAuth account connection | New source: configurable Desktop OAuth JSON; 2 separate slots; DPAPI protected tokens; restricted scope / admin approval may apply |
| Drive name search, viewed recent, starred, shared, folders | New source: metadata-only bounded API requests; no document content fetched |
| Project shortcuts and quick creation | New: pin URLs in Drive panel; browser launch for Docs/Sheets/Slides; verify active browser account |
| Drive for desktop access | New: choose mounted or mirrored folder per slot; open in File Explorer; no fake sync progress |
| Unbranded interface | New: remove visible wordmarks and custom product icon, use neutral titles and standard functional icons; internal identity remains |
| Global Drive search, actual sync progress, native dock pins | Partial/deferred: Drive panel search / pins implemented, native global integration and provider sync telemetry not implemented |

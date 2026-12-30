# Gap analysis and implementation plan

Update 2026-12-30: the pets, music, Task Manager, Screen time and Wallpapers are out; a robot that tells what needs you is in. What follows is the audit of the version before that.

Audit date: 2026-12-23. Base: imported 0.4.1 source preview.

## What has been checked (2026-12-23)
- Toolchain: Rust 1.100.1 (MSVC), Visual Studio Build Tools 17.14, Windows SDK 10.0.26100.
- `cargo build --locked --release`: succeeds. Executable is 2.7 MB, unsigned.
- `cargo test --locked`: 1147 passed, 0 failed, 92 ignored (live hardware, screen or network tests, not run). Passed three times in a row.
- Intermittent: `tools::convert::tests::several_results_get_a_folder_of_their_own` failed once in five runs. Cause not yet found.
- `node --test tests/*.test.cjs`: 27 of 27 pass.
- Launch from `dist/AsterDock` with the taskbar replacement off: the process runs and its island window appears. Expanding, text rendering and every panel are still unverified visually.
- Idle, one short sample on this PC: 47 ms CPU in 60 s, 82 MB working set, 69 MB private. The first minute after start used 2.7 s CPU and 138 MB.
- The WPF companion has not been run. `Start-AsterDock.ps1` is a script, and this PC has no execution policy set, so Windows would block it by default.
- Source not yet read line by line: most native Rust modules.

## Status against the requirements
"Present" means code exists, not that it works.

| Area | Present | Missing or weak |
|---|---|---|
| Island | Expand/collapse, media, popups (volume, mic, brightness, Bluetooth, caps lock), coding activity, timer, calendar reminders | Usage and charging live only in the WPF companion; notification mirroring is stubbed (`src/setup/identity.rs`) |
| Dock | Zoom, pins, drag, previews, jump lists, auto-hide, watchdog restore | Separate launch animation; custom icon packs |
| Top bar | Small WPF strip (time, battery, buttons) | Wi-Fi, Bluetooth, CPU, RAM, media; configurable content; should be native |
| AI | Hooks, session states, build/test summaries, one-time review dialog, Codex quota records | Claude Code hands its 5-hour and weekly limits to its status line command, not used yet; usage not in the island; Codex hook events unverified |
| Pet | WPF shape with bob animation | Reactions to AI activity and completion, customisation, size |
| System animations | Volume, brightness, Bluetooth popups; charging card; window snap tween | Low-battery alert, device indicators. Global open/close/minimise animation needs invasive hooks: not planned |
| Control centre | Native quick controls | Verify on hardware |
| Productivity | Search, clipboard, shelf, notes, calendar, todo, weather, timer, task manager | Verify; graphical window overview |
| Drive | OAuth with PKCE, DPAPI token storage, two slots, search/recent/starred/shared, pins, synced folder | In WPF only; frequent folders; sync status; live sign-in never tested |
| Settings | Native settings window; separate companion settings | Unify; profiles in native; automatic light/dark theme |
| Installer and signing | Per-user self-installer, update and uninstall (`src/setup`) | Certificate generation, signing, MSIX, repair, rollback tests |

## Problems found
1. Partly fixed: upstream links and names are gone from Settings and hook messages. The name still appears in the installer's Windows Apps entry, shortcut and file names. MIT notices stay in `LICENSE` and `licenses/`.
2. The companion polls every second and runs a permanent pet animation, against the performance requirement.
3. The companion has its own themes and settings, so it looks and behaves like a second app.
4. The companion uses headings and section labels the brief rules out.
5. Fixed: upstream links and sponsor URL removed.
6. CI runs only three test groups.

## Plan
1. **Toolchain**: done.
2. **Baseline**: done, except a visual check of each panel.
3. **Design system**: one token set (colour, type, spacing, radius, motion) with light, dark and automatic themes, used by every native surface.
4. **Cleanup**: mostly done; installer names remain.
5. **Consolidate into Rust**: top bar, then charging and low-battery, usage in the island, pet, Drive. Retire each WPF part only once its native replacement is tested.
6. **Gaps**: profiles, unified settings, icon packs, window overview, launch animation.
7. **Signing and installer**: per-user code-signing certificate with non-exportable key, trust added only after approval, never a root CA. Extend `src/setup` rather than add a new installer.
8. **Test and report**: functional, DPI, multi-monitor, recovery, performance.

## Limits to expect
- Claude 5-hour and weekly limits come from Claude Code's status line (https://code.claude.com/docs/en/statusline): Pro, Max and Ultra plans only, and only after the first reply in a session. Reading them needs an opt-in entry in the Claude Code settings that keeps any status line already there. Otherwise they are shown as unavailable.
- A self-signed certificate does not remove SmartScreen reputation warnings for other people.
- Google Drive needs your own OAuth client, and a Workspace admin may block it.
- Some tests need you: plugging in power, a second monitor, Google sign-in.
